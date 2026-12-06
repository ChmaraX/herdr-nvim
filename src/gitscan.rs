//! Read-only git helpers shared by the picker (`bridge::gather`) and `open-link`'s path resolution (`openlink.rs`).
//! Every function here only ever shells out to `git status`/`git log`/
//! `git rev-parse` — never a mutating git command.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

fn absolute_git_path(toplevel: &Path, path: &str) -> String {
    let joined = toplevel.join(path);
    #[cfg(windows)]
    {
        joined.to_string_lossy().replace('/', "\\")
    }
    #[cfg(not(windows))]
    {
        joined.to_string_lossy().into_owned()
    }
}

/// Shell out to `git -C <cwd> rev-parse --show-toplevel`. `None` if `git`
/// fails or isn't on PATH (e.g. `cwd` isn't inside a repo).
pub(crate) fn toplevel(cwd: &Path) -> Option<PathBuf> {
    let output = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .arg("rev-parse")
        .arg("--show-toplevel")
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| PathBuf::from(trimmed))
}

/// Absolute paths (relative to `toplevel`) with uncommitted changes.
pub(crate) fn dirty_paths(toplevel: &Path) -> Result<HashSet<String>> {
    // `--no-optional-locks`: a status that refreshes `.git/index` wakes every
    // folder watch on the repo (the app's file tree reloads for it).
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(toplevel)
        .arg("status")
        .arg("--porcelain")
        .output()
        .context("failed to run git status --porcelain")?;
    if !output.status.success() {
        anyhow::bail!("git status --porcelain failed");
    }
    Ok(parse_status_porcelain(
        &String::from_utf8_lossy(&output.stdout),
        toplevel,
    ))
}

/// Every tracked-or-untracked (but not git-ignored) file in the worktree, as
/// absolute paths. Used as the picker's repo-wide search pool: the default
/// (empty-query) view shows only session-touched files, but once the user
/// types, matching widens to the whole repo. Shells out to `git ls-files`
/// with `--cached --others --exclude-standard` so it honours `.gitignore`
/// exactly like git does, and `-z` so paths with newlines/spaces survive.
pub(crate) fn list_repo_files(toplevel: &Path) -> Result<Vec<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(toplevel)
        .arg("ls-files")
        .arg("--cached")
        .arg("--others")
        .arg("--exclude-standard")
        .arg("-z")
        .output()
        .context("failed to run git ls-files")?;
    if !output.status.success() {
        anyhow::bail!("git ls-files failed");
    }
    Ok(parse_ls_files_z(
        &String::from_utf8_lossy(&output.stdout),
        toplevel,
    ))
}

/// Pure: parses NUL-separated `git ls-files -z` stdout into absolute paths,
/// preserving git's output order (roughly alphabetical) and skipping the
/// trailing empty field after the final NUL.
pub(crate) fn parse_ls_files_z(output: &str, toplevel: &Path) -> Vec<String> {
    output
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(|entry| absolute_git_path(toplevel, entry))
        .collect()
}

/// Pure: parses `git status --porcelain` stdout into absolute paths.
/// Each line is `XY PATH` or, for renames, `XY OLD -> NEW` (keeps NEW only).
pub(crate) fn parse_status_porcelain(output: &str, toplevel: &Path) -> HashSet<String> {
    output
        .lines()
        .filter(|line| line.len() > 3)
        .map(|line| {
            let rest = &line[3..];
            let path = rest.rsplit(" -> ").next().unwrap_or(rest);
            absolute_git_path(toplevel, path)
        })
        .collect()
}

/// Absolute paths touched by any commit in `toplevel` since `since_unix`.
pub(crate) fn committed_since(toplevel: &Path, since_unix: u64) -> Result<HashSet<String>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(toplevel)
        .arg("log")
        .arg("--name-only")
        .arg("--pretty=format:commit")
        .arg(format!("--since=@{since_unix}"))
        .output()
        .context("failed to run git log --name-only")?;
    if !output.status.success() {
        anyhow::bail!("git log --name-only failed");
    }
    Ok(parse_log_name_only(
        &String::from_utf8_lossy(&output.stdout),
        toplevel,
    ))
}

/// Pure: parses `git log --name-only` stdout into absolute paths. The real
/// shell-out pins `--pretty=format:commit` (a bare `commit` marker line per
/// commit, then a blank line, then one filename per line) so filenames can
/// never collide with commit-message content; this parser also tolerates
/// the default multi-line `commit <hash>` / `Author:` / `Date:` / indented
/// message-body header shape defensively, in case the format ever changes.
pub(crate) fn parse_log_name_only(output: &str, toplevel: &Path) -> HashSet<String> {
    output
        .lines()
        .filter(|line| {
            !line.is_empty()
                && *line != "commit"
                && !line.starts_with("commit ")
                && !line.starts_with("Author:")
                && !line.starts_with("Date:")
                && !line.starts_with("    ")
        })
        .map(|line| absolute_git_path(toplevel, line))
        .collect()
}

/// Combined (added, removed) line counts for every path with a diff versus
/// `HEAD` in `toplevel`, keyed by absolute path -- one `git diff HEAD
/// --numstat` invocation covers both staged and unstaged changes across the
/// whole worktree, replacing what used to be two `git diff`/`git diff
/// --cached` subprocess spawns *per dirty file* (profiled as the largest
/// remaining per-invocation git cost in the picker's action phase).
///
/// A brand-new repo with zero commits has no `HEAD`, so `git diff HEAD`
/// fails in that case -- treated as "no diff stats available" (an empty
/// map), not an error, so a fresh repo just shows no diff stats rather than
/// breaking the picker.
pub(crate) fn diff_numstat_by_path(toplevel: &Path) -> Result<HashMap<String, (u32, u32)>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(toplevel)
        .arg("diff")
        .arg("HEAD")
        .arg("--numstat")
        .output()
        .context("failed to run git diff HEAD --numstat")?;
    if !output.status.success() {
        return Ok(HashMap::new());
    }
    Ok(parse_diff_numstat_map(
        &String::from_utf8_lossy(&output.stdout),
        toplevel,
    ))
}

/// The first line each of `paths` changes at against `HEAD` (`git diff
/// -U0`), so a changed file opens where its change is. Only the paths given:
/// a whole-repo diff can be slow.
pub(crate) fn first_changed_lines(toplevel: &Path, paths: &[&str]) -> Result<HashMap<String, u32>> {
    let output = Command::new("git")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(toplevel)
        .args(["diff", "HEAD", "-U0", "--no-color", "--no-ext-diff", "--"])
        .args(paths)
        .output()
        .context("failed to run git diff -U0")?;
    Ok(parse_first_changed_lines(
        &String::from_utf8_lossy(&output.stdout),
        toplevel,
    ))
}

/// Pure: the first hunk's new-side start for each file of a `git diff -U0`
/// (`+++ b/<path>` then `@@ -a,b +c,d @@`). A deleted-lines-only hunk starts
/// after line `c`, which is where the change is.
pub(crate) fn parse_first_changed_lines(output: &str, toplevel: &Path) -> HashMap<String, u32> {
    let mut lines = HashMap::new();
    let mut file: Option<String> = None;
    for line in output.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            file = Some(absolute_git_path(toplevel, path));
        } else if line.starts_with("+++ ") {
            file = None;
        } else if let (Some(path), Some(hunk)) = (&file, line.strip_prefix("@@ ")) {
            let start = hunk
                .split_whitespace()
                .find_map(|part| part.strip_prefix('+'))
                .and_then(|new| new.split(',').next()?.parse::<u32>().ok());
            if let Some(start) = start {
                lines.entry(path.clone()).or_insert(start.max(1));
            }
        }
    }
    lines
}

/// Pure: parses `git diff HEAD --numstat` stdout into a map of absolute
/// path -> (added, removed). Each line is `<added>\t<removed>\t<path>`
/// (toplevel-relative, joined the same way `parse_status_porcelain` does);
/// binary files use `-` for both counts, which contribute 0 (not an error).
/// A malformed line (fewer than 3 tab-separated fields) is skipped, never
/// fatal.
pub(crate) fn parse_diff_numstat_map(output: &str, toplevel: &Path) -> HashMap<String, (u32, u32)> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let added_str = parts.next()?;
            let removed_str = parts.next()?;
            let path = parts.next()?;
            let added: u32 = added_str.parse().unwrap_or(0);
            let removed: u32 = removed_str.parse().unwrap_or(0);
            Some((absolute_git_path(toplevel, path), (added, removed)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn rooted(path: &str) -> String {
        #[cfg(windows)]
        let path = path.replace('/', "\\");
        #[cfg(not(windows))]
        let path = path.to_owned();
        Path::new(&path).to_string_lossy().into_owned()
    }

    #[test]
    fn parses_modified_added_and_renamed_entries() {
        let output = " M src/main.rs\n\
                       A  src/new.rs\n\
                       ?? untracked.txt\n\
                       R  old.rs -> src/renamed.rs\n";
        let paths = parse_status_porcelain(output, Path::new("/repo"));
        assert_eq!(
            paths,
            std::collections::HashSet::from([
                rooted("/repo/src/main.rs"),
                rooted("/repo/src/new.rs"),
                rooted("/repo/untracked.txt"),
                rooted("/repo/src/renamed.rs"),
            ])
        );
    }

    #[test]
    fn parses_ls_files_z_into_ordered_absolute_paths() {
        // -z output is NUL-separated with a trailing NUL after the last entry.
        let output = "src/main.rs\0lua/foo.lua\0a file with spaces.txt\0";
        let paths = parse_ls_files_z(output, Path::new("/repo"));
        assert_eq!(
            paths,
            vec![
                rooted("/repo/src/main.rs"),
                rooted("/repo/lua/foo.lua"),
                rooted("/repo/a file with spaces.txt"),
            ]
        );
    }

    #[test]
    fn parses_name_only_log_across_multiple_commits() {
        // git log --name-only separates commits with a blank line; each commit
        // is a header line (starts with "commit ") followed by metadata lines,
        // a blank line, then one filename per line.
        // Note: Rust's `\<newline>` line-continuation strips all leading
        // whitespace on the following line, so a plain concatenated literal
        // can't preserve the message body's 4-space indent -- use a raw
        // string instead so the indentation this parser depends on survives.
        let output = r#"commit abc123
Author: a
Date:   d


src/a.rs
src/b.rs

commit def456
Author: a
Date:   d

    fix

src/b.rs
src/c.rs
"#;
        let paths = parse_log_name_only(output, Path::new("/repo"));
        assert_eq!(
            paths,
            HashSet::from([
                rooted("/repo/src/a.rs"),
                rooted("/repo/src/b.rs"),
                rooted("/repo/src/c.rs"),
            ])
        );
    }

    #[test]
    fn diff_numstat_map_keys_by_absolute_path_and_handles_binary() {
        let output = "3\t1\tsrc/a.rs\n0\t5\tsrc/b.rs\n-\t-\tassets/image.png\n";
        let map = parse_diff_numstat_map(output, Path::new("/repo"));
        assert_eq!(map.len(), 3);
        assert_eq!(map.get(&rooted("/repo/src/a.rs")), Some(&(3, 1)));
        assert_eq!(map.get(&rooted("/repo/src/b.rs")), Some(&(0, 5)));
        assert_eq!(map.get(&rooted("/repo/assets/image.png")), Some(&(0, 0)));
    }

    #[test]
    fn the_first_hunk_of_each_file_is_where_it_opens() {
        let diff = "diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n\
                    @@ -12,0 +13,2 @@ fn x()\n+a\n+b\n@@ -40 +42 @@\n-c\n+d\n\
                    diff --git a/gone.rs b/gone.rs\n--- a/gone.rs\n+++ /dev/null\n@@ -1,3 +0,0 @@\n\
                    diff --git a/top.rs b/top.rs\n--- a/top.rs\n+++ b/top.rs\n@@ -1 +0,0 @@\n-x\n";
        let lines = parse_first_changed_lines(diff, Path::new("/repo"));
        assert_eq!(lines.get(&rooted("/repo/src/a.rs")), Some(&13));
        assert_eq!(lines.get(&rooted("/repo/top.rs")), Some(&1));
        assert_eq!(lines.len(), 2);
    }

    #[test]
    fn diff_numstat_map_empty_output_yields_empty_map() {
        assert!(parse_diff_numstat_map("", Path::new("/repo")).is_empty());
    }
}
