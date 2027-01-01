//! PATH augmentation for spawned children (`nvim`, `herdr`).
//!
//! herdr may launch the plugin binary with a minimal PATH — most notably when
//! herdr itself was started from a macOS GUI (Finder/launchd), which hands
//! processes only `/usr/bin:/bin:/usr/sbin:/sbin`. In that case bare-name
//! spawns like `Command::new("nvim")` (`config::default_nvim_bin`) and
//! `Command::new("herdr")` (`herdr::CliHerdr`) fail with "No such file or
//! directory" because Homebrew (`/opt/homebrew/bin`), `~/.local/bin`, etc. are
//! not on PATH.
//!
//! The inherited PATH keeps its order; only folders it lacks are added. The
//! sidebar's nvim, and every LSP server, formatter and `:!` command it starts,
//! inherit this PATH: prepending `/usr/bin` would put the system's `ruby`,
//! `python3` or `git` ahead of a version manager's (mise, asdf, rbenv, pyenv)
//! that the person's shell put first (#115). Homebrew's and `/usr/local`'s
//! folders go just before the first system folder, so that under a minimal PATH
//! their tools still win over the system's; the others go last.
//!
//! On Windows the Herdr app's core gives its terminals the PATH stored in the
//! registry (the machine's and the person's), while a mod's `exec` runs with
//! the app's own PATH, from when the app started. A Neovim installed since
//! (winget, scoop, an installer) is on the one and not the other, so the
//! process that checks for nvim and the pane that runs it disagree. Each
//! process adds the registry's PATH, read now, after its own.
//!
//! This used to be handled by a `herdr/run.sh` wrapper that exported a wider
//! PATH before exec'ing the binary. The manifest now invokes the binary
//! directly (so the same command works on Windows, which has no `sh`), so the
//! binary augments its own PATH instead — once, at the very start of `main`.

#[cfg(any(unix, windows))]
use std::env;
use std::path::{Path, PathBuf};

/// Build the PATH search list: whatever PATH we inherited, in its own order,
/// plus the folders it lacks. `/opt/homebrew/bin` and `/usr/local/bin` go just
/// before the first inherited system folder (at the end if there is none); the
/// directory of herdr's own binary (if known) and the other common install
/// locations go last. Duplicates are removed, keeping the first one.
///
/// Pure and platform-independent so it can be unit-tested anywhere; only
/// [`augment_path`] applies it, and only on Unix (hence unused in non-Unix
/// non-test builds).
#[cfg_attr(not(any(unix, test)), allow(dead_code))]
pub(crate) fn augmented_path_dirs(
    existing: &[PathBuf],
    home: Option<&Path>,
    herdr_bin: Option<&Path>,
) -> Vec<PathBuf> {
    let mut fallback: Vec<PathBuf> = Vec::new();

    // herdr injects HERDR_BIN_PATH pointing at its own executable; ensuring its
    // directory is on PATH makes `Command::new("herdr")` resolve regardless of
    // where the user installed herdr.
    if let Some(parent) = herdr_bin.and_then(Path::parent) {
        if !parent.as_os_str().is_empty() {
            fallback.push(parent.to_path_buf());
        }
    }

    for dir in ["/usr/bin", "/bin"] {
        fallback.push(PathBuf::from(dir));
    }

    // Homebrew on Linux. Its prefix depends on how it was installed: the
    // tarball install (the default on Linux) uses `~/.linuxbrew`, the
    // system-wide "linuxbrew" one uses `/home/linuxbrew/.linuxbrew`. Neither is
    // on the minimal PATH that a herdr server inherits when it is started
    // from a systemd unit or over SSH, so a bare `nvim` spawn fails there.
    // `$HOME/.linuxbrew/bin` is added below, with the other home dirs.
    fallback.push(PathBuf::from("/home/linuxbrew/.linuxbrew/bin"));

    if let Some(home) = home {
        fallback.push(home.join(".local/bin"));
        fallback.push(home.join(".cargo/bin"));
        fallback.push(home.join(".linuxbrew/bin"));
    }

    let before_system = ["/opt/homebrew/bin", "/usr/local/bin"]
        .into_iter()
        .map(PathBuf::from)
        .filter(|dir| !existing.contains(dir));
    let first_system = existing
        .iter()
        .position(|dir| {
            ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
                .iter()
                .any(|system| dir == Path::new(system))
        })
        .unwrap_or(existing.len());
    let (ahead, system) = existing.split_at(first_system);

    let mut combined: Vec<PathBuf> = Vec::new();
    for dir in ahead
        .iter()
        .cloned()
        .chain(before_system)
        .chain(system.iter().cloned())
        .chain(fallback)
    {
        if !combined.contains(&dir) {
            combined.push(dir);
        }
    }
    combined
}

/// `existing`, then each of `extra` it doesn't have yet (Windows: compared
/// without case or a trailing `\`).
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub(crate) fn appended_path_dirs(existing: &[PathBuf], extra: &[PathBuf]) -> Vec<PathBuf> {
    let key = |dir: &PathBuf| {
        dir.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    let mut combined: Vec<PathBuf> = Vec::new();
    for dir in existing.iter().chain(extra) {
        if dir.as_os_str().is_empty() || combined.iter().any(|seen| key(seen) == key(dir)) {
            continue;
        }
        combined.push(dir.clone());
    }
    combined
}

/// Unix: add the common install locations this process's PATH lacks (see
/// [`augmented_path_dirs`] for where they go) so bare-name child spawns
/// (`nvim`, `herdr`) resolve even under a minimal inherited PATH. Windows:
/// append the registry's PATH, as it is now.
///
/// Must run before any threads are spawned (call it first in `main`).
pub(crate) fn augment_path() {
    #[cfg(windows)]
    {
        let existing: Vec<PathBuf> = env::var_os("PATH")
            .map(|path| env::split_paths(&path).collect())
            .unwrap_or_default();
        let dirs = appended_path_dirs(&existing, &registry::path_dirs());
        if let Ok(joined) = env::join_paths(dirs) {
            // Safe: before any thread (see above).
            env::set_var("PATH", joined);
        }
    }
    #[cfg(unix)]
    {
        let existing: Vec<PathBuf> = env::var_os("PATH")
            .map(|path| env::split_paths(&path).collect())
            .unwrap_or_default();
        let home = crate::home::home_dir();
        let herdr_bin = env::var_os("HERDR_BIN_PATH").map(PathBuf::from);

        let dirs = augmented_path_dirs(&existing, home.as_deref(), herdr_bin.as_deref());
        if let Ok(joined) = env::join_paths(dirs) {
            // Safe: `main` calls this before spawning any threads, so there is
            // no concurrent access to the process environment.
            env::set_var("PATH", joined);
        }
    }
}

/// The PATH Windows stores for new processes: the machine's, then the
/// person's, `%VARIABLES%` expanded.
#[cfg(windows)]
mod registry {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr};

    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ,
        RRF_RT_REG_SZ,
    };

    pub(super) fn path_dirs() -> Vec<PathBuf> {
        [
            (
                HKEY_LOCAL_MACHINE,
                r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
            ),
            (HKEY_CURRENT_USER, "Environment"),
        ]
        .into_iter()
        .filter_map(|(root, key)| read(root, key, "Path"))
        .flat_map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
        .collect()
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// A string value, `REG_EXPAND_SZ` expanded (RegGetValueW does that).
    fn read(root: HKEY, key: &str, name: &str) -> Option<OsString> {
        let (key, name) = (wide(key), wide(name));
        let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
        let mut bytes: u32 = 0;
        // SAFETY: a size query with no buffer; both strings end in NUL.
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                flags,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut bytes,
            )
        };
        if status != 0 || bytes == 0 {
            return None;
        }
        let mut buffer = vec![0u16; (bytes as usize).div_ceil(2)];
        // SAFETY: `buffer` holds `bytes` bytes, as the call is told.
        let status = unsafe {
            RegGetValueW(
                root,
                key.as_ptr(),
                name.as_ptr(),
                flags,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status != 0 {
            return None;
        }
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Some(OsString::from_wide(&buffer[..len]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn appends_common_dirs_after_existing() {
        let existing = [p("/custom/bin")];
        let dirs = augmented_path_dirs(&existing, None, None);
        assert_eq!(dirs.first(), Some(&p("/custom/bin")));
        assert!(dirs.contains(&p("/opt/homebrew/bin")));
        assert!(dirs.contains(&p("/usr/local/bin")));
    }

    #[test]
    fn keeps_a_version_manager_ahead_of_usr_bin() {
        // #115: mise's shims put its ruby ahead of the system one. Nothing
        // may go in front of them.
        let existing = [
            p("/home/u/.local/share/mise/shims"),
            p("/usr/bin"),
            p("/bin"),
        ];
        let dirs = augmented_path_dirs(&existing, Some(Path::new("/home/u")), None);
        assert_eq!(
            dirs[..5],
            [
                p("/home/u/.local/share/mise/shims"),
                p("/opt/homebrew/bin"),
                p("/usr/local/bin"),
                p("/usr/bin"),
                p("/bin"),
            ]
        );
    }

    #[test]
    fn keeps_an_inherited_homebrew_where_it_is() {
        // The person's own order wins, also when Homebrew comes last in it.
        let existing = [p("/usr/local/bin"), p("/usr/bin"), p("/opt/homebrew/bin")];
        let dirs = augmented_path_dirs(&existing, None, None);
        assert_eq!(dirs[..3], existing);
    }

    #[test]
    fn a_minimal_path_gains_the_common_dirs() {
        // A GUI-started herdr on macOS hands down only the system dirs:
        // Homebrew's python3 and git must still win over the system's.
        let existing = [p("/usr/bin"), p("/bin"), p("/usr/sbin"), p("/sbin")];
        let dirs = augmented_path_dirs(&existing, Some(Path::new("/Users/u")), None);
        assert_eq!(dirs[..2], [p("/opt/homebrew/bin"), p("/usr/local/bin")]);
        assert_eq!(dirs[2..6], existing);
        assert!(dirs.contains(&p("/Users/u/.local/bin")));
    }

    #[test]
    fn includes_home_dirs_when_home_is_set() {
        let dirs = augmented_path_dirs(&[], Some(Path::new("/home/u")), None);
        assert!(dirs.contains(&p("/home/u/.local/bin")));
        assert!(dirs.contains(&p("/home/u/.cargo/bin")));
    }

    #[test]
    fn includes_linuxbrew_dirs() {
        // Homebrew on Linux installs into a prefix that is not on the minimal
        // PATH a herdr server inherits when started from a systemd unit or
        // over SSH. Without these, a bare `nvim` spawn fails with "No such
        // file or directory".
        let dirs = augmented_path_dirs(&[], Some(Path::new("/home/u")), None);
        assert!(dirs.contains(&p("/home/linuxbrew/.linuxbrew/bin")));
        assert!(dirs.contains(&p("/home/u/.linuxbrew/bin")));
    }

    #[test]
    fn adds_herdr_bin_dir_after_the_inherited_path() {
        let existing = [p("/usr/local/bin"), p("/opt/homebrew/bin"), p("/usr/bin")];
        let dirs = augmented_path_dirs(&existing, None, Some(Path::new("/opt/herdr/bin/herdr")));
        assert_eq!(dirs[..3], existing);
        assert_eq!(dirs[3], p("/opt/herdr/bin"));
    }

    #[test]
    fn the_registry_path_comes_after_and_only_once() {
        let existing = [p(r"C:\Tools\bin"), p(r"C:\Windows\system32")];
        let extra = [
            p(r"c:\windows\System32\"),
            p(r"C:\Program Files\Neovim\bin"),
            p(""),
        ];
        assert_eq!(
            appended_path_dirs(&existing, &extra),
            [
                p(r"C:\Tools\bin"),
                p(r"C:\Windows\system32"),
                p(r"C:\Program Files\Neovim\bin")
            ]
        );
    }

    #[test]
    fn dedupes_without_losing_order() {
        // A common dir already inherited must not appear twice.
        let existing = [p("/usr/bin"), p("/custom/bin")];
        let dirs = augmented_path_dirs(&existing, None, None);
        let usr_bin_count = dirs.iter().filter(|d| **d == p("/usr/bin")).count();
        assert_eq!(usr_bin_count, 1, "dirs: {dirs:?}");
        assert!(dirs.contains(&p("/custom/bin")));
    }
}
