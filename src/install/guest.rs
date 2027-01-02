//! The install inside a WSL distro, for the Herdr app's WSL mode (`wsl`). The
//! mods, keys and layout are the Windows install's, and stay as they are:
//! here go only the Linux runtime and a launcher the mods find by name
//! (`path.js` `bin`):
//!
//! ```text
//! ~/.local/bin/herdr-nvim           a link to the launcher
//! <data>/herdr-nvim/wsl/            what the launcher reads, as in a mod folder
//!   main.js, gen/wsl/install.json   the record (launch_record)
//!   bin/herdr-nvim                  the launcher
//! ```

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use super::source::Source;
use crate::{
    app::launch_record::{exe_name, mod_dir, pointer, InstallRecord, GEN},
    osfs,
};

/// The one generation: nothing but the launcher reads it.
const ID: &str = "wsl";

pub struct Guest {
    dir: PathBuf,
    link: PathBuf,
}

impl Guest {
    /// Refuses a `~/.local/bin/herdr-nvim` that isn't this install's link.
    pub fn open() -> Result<Self> {
        let home = crate::home::home_dir().context("no home folder (HOME)")?;
        let guest = Self {
            dir: crate::wsl::guest_dir().context("no home folder (HOME)")?,
            link: home.join(".local/bin").join(exe_name()),
        };
        if fs::symlink_metadata(&guest.link).is_ok() && !guest.linked() {
            bail!(
                "{} is not this install's: move it away first; nothing changed",
                guest.link.display()
            );
        }
        Ok(guest)
    }

    pub fn launcher(&self) -> PathBuf {
        self.dir.join("bin").join(exe_name())
    }

    fn linked(&self) -> bool {
        fs::read_link(&self.link).is_ok_and(|to| to == self.launcher())
    }

    /// Points the launcher at `record`'s runtime.
    pub fn place(&self, source: &Source, record: &InstallRecord) -> Result<()> {
        let generation = self.dir.join(GEN).join(ID);
        fs::create_dir_all(&generation)?;
        record.write(&generation)?;
        fs::create_dir_all(self.dir.join("bin"))?;
        // Beside it, then renamed: the old one may be running.
        let next = self.dir.join("bin").join(osfs::unique(".next-"));
        fs::copy(&source.launcher, &next)?;
        osfs::rename_retrying(&next, &self.launcher())?;
        osfs::replace_file(&self.dir.join("main.js"), pointer(ID).as_bytes())?;
        if !self.linked() {
            fs::create_dir_all(self.link.parent().unwrap_or(Path::new("/")))?;
            link(&self.launcher(), &self.link)
                .with_context(|| format!("cannot link {}", self.link.display()))?;
        }
        Ok(())
    }

    pub fn remove(&self) -> Result<()> {
        if self.linked() {
            fs::remove_file(&self.link)?;
        }
        Ok(osfs::remove_tree(&self.dir)?)
    }
}

/// The mods come from the Windows install: without them, or with ones from
/// before WSL mode, nothing would run this.
pub fn require_mods(home: &Path) -> Result<()> {
    let mods = mod_dir(home);
    if !mods.join("main.js").is_file() {
        bail!(
            "herdr-nvim is not in the Windows app at {}: install it from Windows first \
             (install.ps1 -App), then run this again; nothing changed",
            home.display()
        );
    }
    if !InstallRecord::read_live(&mods).is_ok_and(|record| record.wsl) {
        bail!(
            "the herdr-nvim in the Windows app at {} is from before WSL mode: upgrade it on \
             Windows first (install.ps1 -App), then run this again; nothing changed",
            home.display()
        );
    }
    Ok(())
}

#[cfg(unix)]
fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

/// Never reached: a distro is Linux (`wsl::is_windows_app`).
#[cfg(not(unix))]
fn link(_to: &Path, _at: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}
