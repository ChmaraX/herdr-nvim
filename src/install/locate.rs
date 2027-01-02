//! Finding the Herdr app to install into: its home folder and its
//! `herdr-app` binary, which must answer `status` for that home (the app is
//! open).

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{bail, Result};
use serde_json::Value;

use crate::app::env::AppEnv;

/// The first home (`homes`) and `herdr-app` that answer `status` together.
/// `app_bin`: `--app-bin`, else `$HERDR_APP_BIN`, else each candidate
/// (`discover`).
pub fn locate(home: Option<&Path>, app_bin: Option<&Path>) -> Result<AppEnv> {
    let wanted = homes(home);
    let homes: Vec<PathBuf> = wanted
        .iter()
        .filter(|home| home.is_dir())
        .map(|home| crate::pathkey::canonical(home))
        .collect();
    if homes.is_empty() {
        bail!("no Herdr app home at {}", list(&wanted));
    }
    let given = app_bin
        .map(Path::to_path_buf)
        .or_else(crate::app::env::app_bin_from_env);
    let bins = match &given {
        Some(bin) => vec![bin.clone()],
        None => crate::app::discover::app_bins(),
    };
    for home in &homes {
        if let Some(bin) = bins.iter().find(|bin| answers(bin, home)) {
            return Ok(AppEnv {
                home: home.clone(),
                app_bin: bin.clone(),
            });
        }
    }
    if let Some(bin) = given {
        bail!(
            "{} does not answer for {}: open the Herdr app first",
            bin.display(),
            list(&homes)
        );
    }
    if bins.is_empty() {
        bail!("cannot find the Herdr app; pass --app-bin <path to herdr-app>");
    }
    bail!(
        "open the Herdr app first (home: {}; tried {})",
        list(&homes),
        list(&bins)
    )
}

/// The app homes to look in: `--home` or `$HERDR_APP_HOME` alone, else
/// `~/.config/herdr-app` and, in a WSL distro, the Windows app's
/// (`wsl::app_home`). The distro may have a home of its own, left by a Linux
/// Herdr app, so the one whose app is open counts.
fn homes(given: Option<&Path>) -> Vec<PathBuf> {
    if let Some(home) = given {
        return vec![home.to_path_buf()];
    }
    let mut homes = vec![crate::app::env::home_from_env()];
    if std::env::var_os("HERDR_APP_HOME").is_none_or(|home| home.is_empty()) {
        homes.extend(crate::wsl::app_home());
    }
    homes
}

fn list(paths: &[PathBuf]) -> String {
    let paths: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
    paths.join(", ")
}

/// `herdr-app status` for `home` printed a JSON object: this is the app,
/// open on that home. (A program that merely has the name, or the herdr
/// TUI, prints no JSON.)
fn answers(bin: &Path, home: &Path) -> bool {
    Command::new(bin)
        .arg("status")
        .env("HERDR_APP_HOME", home)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| serde_json::from_slice::<Value>(&output.stdout).ok())
        .is_some_and(|status| status.is_object())
}
