//! `app-install` inside a WSL distro, for the Herdr app on Windows. Any Linux
//! stands in for the distro: a script named `herdr-app.exe` is the Windows app.
#![cfg(target_os = "linux")]

mod support;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output},
};

use support::{nvim_available, Sandbox};

fn script(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_distro_gets_a_herdr_nvim_on_path_and_the_windows_install_stays_as_it_was() {
    if !nvim_available() {
        eprintln!("skipping: nvim not found on PATH");
        return;
    }
    let sandbox = Sandbox::new("wsl-install");
    let home = sandbox.dir.join("home");
    let windows = sandbox.dir.join("c/herdr-app");
    let app = sandbox.dir.join("c/bin/herdr-app.exe");
    let hc = sandbox.dir.join("bin/hc");
    script(&app, "echo '{}'");
    script(
        &hc,
        r#"case $1 in --version) exit 0 ;; get) echo not_found; exit 3 ;; esac; exit 1"#,
    );
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&windows).unwrap();

    let run = |exe: &Path, args: &[&str]| {
        Command::new(exe)
            .args(args)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("HERDR_NVIM_RUNTIME_DIR", home.join("run"))
            .env("HERDR_NVIM_STATE_DIR", home.join("state"))
            .env("HERDR_NVIM_HC", &hc)
            .env_remove("HERDR_NVIM_HOST")
            .output()
            .unwrap()
    };
    let install = |more: &[&str]| {
        let args = [
            "app-install",
            "--home",
            windows.to_str().unwrap(),
            "--app-bin",
            app.to_str().unwrap(),
        ];
        run(
            Path::new(env!("CARGO_BIN_EXE_herdr-nvim")),
            &[&args[..], more].concat(),
        )
    };
    let source = ["--source", env!("CARGO_MANIFEST_DIR")];
    let command = home.join(".local/bin/herdr-nvim");

    // Nothing to serve before the Windows install put the mods in the app.
    let early = install(&source);
    assert!(!early.status.success());
    assert!(String::from_utf8_lossy(&early.stderr).contains("install it from Windows first"));
    assert!(!command.exists());

    let mods = windows.join("mods/herdr-nvim");
    fs::create_dir_all(mods.join("bin")).unwrap();
    fs::write(mods.join("main.js"), "the Windows install's").unwrap();
    fs::write(mods.join("bin/herdr-nvim.exe"), "the Windows launcher").unwrap();

    // Someone's own program of that name is not replaced.
    script(&command, "echo mine");
    assert!(!install(&source).status.success());
    assert_eq!(stdout(&run(&command, &[])), "mine\n");
    fs::remove_file(&command).unwrap();

    // Twice: an upgrade is the same command.
    for _ in 0..2 {
        stdout(&install(&source));
        // `open` is the app's alone: the launcher passed the app on.
        let open = run(&command, &["open"]);
        let why = String::from_utf8_lossy(&open.stderr).into_owned();
        assert!(!why.contains("is for the Herdr app"), "{why}");
        assert!(stdout(&run(&command, &["app-config"])).contains("\"tree\":\"native\""));
    }

    stdout(&install(&["--uninstall"]));
    assert!(fs::symlink_metadata(&command).is_err());
    assert!(!home.join("data/herdr-nvim/wsl").exists());
    assert!(!home.join("data/herdr-nvim/app").exists());
    assert_eq!(
        fs::read_to_string(mods.join("main.js")).unwrap(),
        "the Windows install's"
    );
    assert!(mods.join("bin/herdr-nvim.exe").is_file());
    assert!(!windows.join("keys.json").exists());
}
