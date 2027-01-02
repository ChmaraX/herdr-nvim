//! The Herdr app's WSL mode (Windows, Settings › Machines › This computer = a
//! distro): the app and its home stay on Windows, while its terminals, its
//! core and the mods' `exec` run in the distro. herdr-nvim then runs in the
//! distro as a Linux program, and reaches the app through its Windows
//! `herdr-app.exe` (WSL starts Windows programs). Everything here is nothing
//! outside WSL.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// Whether this is a WSL distro: WSL names it in the environment, and its
/// kernel is Microsoft's (a `sudo` or a service drops the variable).
pub fn active() -> bool {
    cfg!(target_os = "linux")
        && (env::var_os("WSL_DISTRO_NAME").is_some()
            || fs::read_to_string("/proc/sys/kernel/osrelease")
                .is_ok_and(|release| release.to_lowercase().contains("microsoft")))
}

/// Where the distro's side of an install is (`install::guest`).
pub fn guest_dir() -> Option<PathBuf> {
    crate::home::data_dir().map(|data| data.join("herdr-nvim").join("wsl"))
}

/// Whether `app_bin` is the Windows app's, seen from a distro.
pub fn is_windows_app(app_bin: &Path) -> bool {
    cfg!(target_os = "linux")
        && app_bin
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
}

/// Has WSL hand `HERDR_APP_HOME` to the Windows programs this process and its
/// children start, as a Windows path (`/p`): a variable crosses only when
/// `WSLENV` names it. Before any thread starts (`main`).
pub fn share_app_home() {
    const SHARED: &str = "HERDR_APP_HOME/p";
    if !active() {
        return;
    }
    let names = env::var("WSLENV").unwrap_or_default();
    if names.split(':').any(|name| name == SHARED) {
        return;
    }
    env::set_var(
        "WSLENV",
        format!("{names}:{SHARED}").trim_start_matches(':'),
    );
}

/// The Windows app's default home, as the distro names it:
/// `/mnt/c/Users/<name>/.config/herdr-app`.
pub fn app_home() -> Option<PathBuf> {
    if !active() {
        return None;
    }
    // /u: UTF-16, whatever code page the console has.
    let profile =
        stdout(Command::new("cmd.exe").args(["/d", "/u", "/c", "echo", "%USERPROFILE%"]))?;
    let units: Vec<u16> = profile
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect();
    let profile = String::from_utf16(&units).ok()?;
    let path = stdout(Command::new("wslpath").args(["-u", profile.trim()]))?;
    let path = String::from_utf8(path).ok()?;
    Some(Path::new(path.trim()).join(".config/herdr-app"))
}

fn stdout(command: &mut Command) -> Option<Vec<u8>> {
    let output = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}
