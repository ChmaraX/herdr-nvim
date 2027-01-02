//! `app-install` inside a WSL distro, for the Herdr app on Windows, run as the
//! README says: with no options, so it finds the app itself. Any Linux stands
//! in for the distro; scripts stand in for the Windows programs it reaches
//! (`cmd.exe`, `herdr-app.exe`), `wslpath` and the distro's `hc`.
#![cfg(target_os = "linux")]

mod support;

use std::{
    env, fs,
    os::unix::fs::{symlink, PermissionsExt},
    path::Path,
    process::{Command, Output},
};

use support::{nvim_available, Daemon, Sandbox};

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
    let sandbox = Sandbox::new("wsl");
    let home = sandbox.dir.join("home");
    let bin = sandbox.dir.join("bin");
    let calls = sandbox.dir.join("calls");
    // A profile name that only survives cmd.exe's output as UTF-16.
    let profile = sandbox.dir.join("c/Users/Jo é");
    let windows = profile.join(".config/herdr-app");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&windows).unwrap();

    let echoed: Vec<u8> = "C:\\Users\\Jo é\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(sandbox.dir.join("profile"), echoed).unwrap();
    script(
        &bin.join("cmd.exe"),
        &format!(
            "[ \"$*\" = '/d /u /c echo %USERPROFILE%' ] && cat '{}'",
            sandbox.dir.join("profile").display()
        ),
    );
    script(
        &bin.join("wslpath"),
        &format!(
            "[ \"$1\" = -u ] && [ \"$2\" = 'C:\\Users\\Jo é' ] && echo '{}'",
            profile.display()
        ),
    );
    // The Windows app gets HERDR_APP_HOME only if WSLENV names it.
    script(
        &bin.join("herdr-app.exe"),
        &format!(
            "case \":$WSLENV:\" in *:HERDR_APP_HOME/p:*) ;; *) exit 1 ;; esac\n\
             [ \"$HERDR_APP_HOME\" = '{}' ] || exit 1\n\
             echo \"app $*\" >>'{}'\necho '{{}}'",
            windows.display(),
            calls.display()
        ),
    );
    // A core with one nvim screen, t7, that no pane shows: a parked one.
    script(
        &bin.join("hc"),
        &format!(
            r#"case $1 in --version) exit 0 ;; get) echo not_found; exit 3 ;; connect) ;; *) exit 1 ;; esac
while read -r line; do
  id=$(printf %s "$line" | sed 's/.*"id":\([0-9]*\).*/\1/')
  case $line in
    *terminal.list*) r='{{"terminals":[{{"address":"t7","state":"live","labels":{{"herdr-nvim.sidebar":"t1"}}}}]}}' ;;
    *terminal.kill*) echo "core $line" >>'{}'; r='{{}}' ;;
    *) r='{{"version":0,"value":null}}' ;;
  esac
  printf '{{"jsonrpc":"2.0","id":%s,"result":%s}}\n' "$id" "$r"
done"#,
            calls.display()
        ),
    );
    // The app's nvims are registered in `<runtime>/app`.
    symlink(sandbox.runtime(), home.join("app")).unwrap();

    let path = env::join_paths(
        std::iter::once(bin.clone())
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .unwrap();
    let run = |exe: &Path, args: &[&str]| {
        Command::new(exe)
            .args(args)
            .env("PATH", &path)
            .env("HOME", &home)
            .env("WSL_DISTRO_NAME", "Ubuntu")
            .env("WSLENV", "WT_SESSION")
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("HERDR_NVIM_RUNTIME_DIR", &home)
            .env("HERDR_NVIM_STATE_DIR", home.join("state"))
            .env_remove("HERDR_NVIM_HC")
            .env_remove("HERDR_NVIM_HOST")
            .env_remove("HERDR_NVIM_PLUGIN_ROOT")
            .env_remove("HERDR_APP_HOME")
            .env_remove("HERDR_APP_BIN")
            .output()
            .unwrap()
    };
    let install = |more: &[&str]| {
        run(
            Path::new(env!("CARGO_BIN_EXE_herdr-nvim")),
            &[&["app-install"], more].concat(),
        )
    };
    let source = ["--source", env!("CARGO_MANIFEST_DIR")];
    let command = home.join(".local/bin/herdr-nvim");

    // Nothing to serve before the Windows install put the mods in the app.
    let early = install(&source);
    assert!(!early.status.success());
    let why = String::from_utf8_lossy(&early.stderr).into_owned();
    assert!(why.contains("install it from Windows first"), "{why}");
    assert!(!command.exists());

    let mods = windows.join("mods/herdr-nvim");
    let main_js = "export * from \"./gen/abc/main.js\";\n";
    let record = mods.join("gen/abc/install.json");
    fs::create_dir_all(mods.join("bin")).unwrap();
    fs::create_dir_all(mods.join("gen/abc")).unwrap();
    fs::write(mods.join("main.js"), main_js).unwrap();
    fs::write(mods.join("bin/herdr-nvim.exe"), "the Windows launcher").unwrap();

    // Mods from before WSL mode would go on running the .exe: 1.4.0's record.
    let old = r#"{"schema":1,"home":"C:\\h","app_bin":"C:\\a.exe","runtime":"C:\\r","by":"herdr-nvim 1.4.0"}"#;
    fs::write(&record, old).unwrap();
    let refused = install(&source);
    assert!(!refused.status.success());
    let why = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(why.contains("upgrade it on Windows first"), "{why}");
    assert!(!command.exists());
    fs::write(&record, old.replace("1.4.0\"", "1.5.0\",\"wsl\":true")).unwrap();

    // Someone's own program of that name is not replaced.
    script(&command, "echo mine");
    assert!(!install(&source).status.success());
    assert_eq!(stdout(&run(&command, &[])), "mine\n");
    fs::remove_file(&command).unwrap();

    stdout(&install(&source));
    // `open` is the app's alone: the launcher passed the app on.
    let open = run(&command, &["open"]);
    let why = String::from_utf8_lossy(&open.stderr).into_owned();
    assert!(!why.contains("is for the Herdr app"), "{why}");
    assert!(stdout(&run(&command, &["app-config"])).contains("\"tree\":\"native\""));

    // An upgrade is the same command. A running nvim is reported, with the
    // key the Windows app binds; no old screen is shown again. The distro has
    // the home of a Linux Herdr app by now, which isn't open: the Windows app
    // is still the one found.
    fs::create_dir_all(home.join(".config/herdr-app")).unwrap();
    let daemon = Daemon::spawn(&sandbox, "s:t1");
    let _ = fs::remove_file(&calls);
    let said = stdout(&install(&source));
    assert!(
        said.contains("1 of 1 running tab nvim(s) are stale"),
        "{said}"
    );
    assert!(said.contains("(alt-e or Files, twice)"), "{said}");
    let called = fs::read_to_string(&calls).unwrap();
    assert!(called.contains("app do herdr-nvim.installed"), "{called}");
    assert!(
        called.contains("terminal.kill") && called.contains("t7"),
        "{called}"
    );
    drop(daemon);

    stdout(&install(&["--uninstall"]));
    assert!(fs::symlink_metadata(&command).is_err());
    assert!(!home.join("data/herdr-nvim/wsl").exists());
    assert!(!home.join("data/herdr-nvim/app").exists());
    assert_eq!(fs::read_to_string(mods.join("main.js")).unwrap(), main_js);
    assert!(mods.join("bin/herdr-nvim.exe").is_file());
    assert!(!windows.join("keys.json").exists());
}
