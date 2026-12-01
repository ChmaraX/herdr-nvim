//! The session log of an agent running in a Herdr app terminal. The TUI is
//! told the session file by herdr; herdr-core is not, so it is found on disk
//! the way the agents lay it out, from what herdr-core knows about the
//! terminal: which agent it is (its status report or its program), the folder
//! it runs in, and when its program started.
//!
//! - pi: `$PI_CODING_AGENT_DIR` (default `~/.pi/agent`) `/sessions/--<cwd
//!   without its leading /, with / \ : as ->--/<start>_<id>.jsonl`.
//! - Claude Code: `$CLAUDE_CONFIG_DIR` (default `~/.claude`) `/projects/<cwd
//!   with / as -, or every non-alphanumeric as - in newer versions>/<id>.jsonl`.
//!
//! Claude Code also records each running process's session in
//! `sessions/<pid>.json` (`{"pid", "sessionId", "startedAt"}`, rewritten when
//! the process switches session), so its log is found by the terminal's
//! foreground pid first, or a process under it (a launcher may run Claude Code
//! as its child). A record left by a process that has ended may name a pid the
//! system has since given to another process, so a record counts only if that
//! process started no later than the record says Claude Code did. The starts
//! and children come from the OS process table (`daemon::process`: `ps`, or
//! CIM on Windows), read only for a Claude terminal.
//!
//! Without a record that counts, and for pi, the session is the newest log in
//! the folder written since the program started; two agents of the same kind
//! in the same folder can't be told apart that way, and the one written last
//! wins.

use std::{
    env,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde_json::Value;

use crate::{daemon::process::ProcessTable, herdr::AgentSession};

/// The agents whose session logs herdr-nvim reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AgentKind {
    Pi,
    Claude,
}

impl AgentKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pi => "pi",
            Self::Claude => "claude",
        }
    }
}

/// Which session layout the terminal's agent uses.
pub(crate) fn agent_kind(facts: &Value) -> Option<AgentKind> {
    let reported = facts.pointer("/status/app").and_then(Value::as_str);
    let program = facts.pointer("/foreground/name").and_then(Value::as_str);
    [reported, program].into_iter().flatten().find_map(|name| {
        let name = name.to_ascii_lowercase();
        if name.contains("claude") {
            Some(AgentKind::Claude)
        } else if name == "pi" || name.starts_with("pi-") || name.starts_with("pi ") {
            Some(AgentKind::Pi)
        } else {
            None
        }
    })
}

/// Pure: pi's folder name for `cwd`.
pub(crate) fn pi_slug(cwd: &str) -> String {
    let trimmed = cwd.strip_prefix('/').unwrap_or(cwd);
    format!("--{}--", trimmed.replace(['/', '\\', ':'], "-"))
}

/// Pure: Claude Code's folder names for `cwd`, older encoding first.
pub(crate) fn claude_slugs(cwd: &str) -> [String; 2] {
    [
        cwd.replace('/', "-"),
        cwd.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect(),
    ]
}

/// Pure: of `(file, last written)` pairs, the newest written at or after
/// `since` (a little earlier, for clock and file-time granularity).
pub(crate) fn newest_since(
    files: Vec<(PathBuf, SystemTime)>,
    since: SystemTime,
) -> Option<PathBuf> {
    let since = since.checked_sub(Duration::from_secs(2)).unwrap_or(since);
    files
        .into_iter()
        .filter(|(_, written)| *written >= since)
        .max_by_key(|(_, written)| *written)
        .map(|(path, _)| path)
}

/// What `find` learns about processes: when one started, and the processes
/// under one, nearest first. In `find` they come from the OS process table
/// (`daemon::process`, which keeps the platform code); tests make them up.
/// `age` is the newest-log rule's start: no full table read for it (one `ps
/// -p` on Unix, nothing on Windows), unless the table is read already.
pub(crate) struct Processes<'a> {
    pub(crate) start: &'a dyn Fn(u64) -> Option<SystemTime>,
    pub(crate) descendants: &'a dyn Fn(u64) -> Vec<u64>,
    pub(crate) age: &'a dyn Fn(u64) -> Option<SystemTime>,
}

/// When the terminal's program started: its foreground process's age, else
/// the terminal's creation.
fn started(facts: &Value, processes: &Processes) -> Option<SystemTime> {
    let from_pid = facts
        .pointer("/foreground/pid")
        .and_then(Value::as_u64)
        .and_then(|pid| (processes.age)(pid));
    from_pid.or_else(|| {
        let ms = facts.get("created_ms").and_then(Value::as_u64)?;
        Some(SystemTime::UNIX_EPOCH + Duration::from_millis(ms))
    })
}

fn root(var: &str, default: &str) -> Option<PathBuf> {
    env::var_os(var)
        .map(PathBuf::from)
        .or_else(|| crate::home::home_dir().map(|home| home.join(default)))
}

fn logs_in(dir: &Path) -> Vec<(PathBuf, SystemTime)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("jsonl"))
        .filter_map(|path| {
            let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
            Some((path, written))
        })
        .collect()
}

/// Pure: the session id and start (`startedAt`, ms) in a Claude Code
/// `sessions/<pid>.json` for `pid`, if the record names that pid and the id is
/// a plain file name (letters, digits, `-`, `_`).
pub(crate) fn registry_entry(text: &str, pid: u64) -> Option<(String, SystemTime)> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("pid")?.as_u64()? != pid {
        return None;
    }
    let id = value.get("sessionId")?.as_str()?;
    let plain = !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let started = SystemTime::UNIX_EPOCH + Duration::from_millis(value.get("startedAt")?.as_u64()?);
    plain.then(|| (id.to_owned(), started))
}

/// Pure: whether a process that started at `process` can be the one whose
/// record says it started at `recorded`. A pid given to a new process after
/// the recorded one ended started later than the record; allow 2 s for the
/// 1 s granularity of `etime` and the clock.
pub(crate) fn same_process(process: SystemTime, recorded: SystemTime) -> bool {
    process <= recorded + Duration::from_secs(2)
}

/// The log of the Claude Code session running as `pid`: its `<id>.jsonl` in
/// one of `dirs` (the cwd's project folders), else in any project folder;
/// `Some(None)` if the session has no log yet (a fresh one). None if `pid` has
/// no record, or the process now running as `pid` isn't the one the record was
/// written for.
fn claude_log_by_pid(
    claude: &Path,
    pid: u64,
    dirs: &[PathBuf],
    processes: &Processes,
) -> Option<Option<PathBuf>> {
    let text = std::fs::read_to_string(claude.join("sessions").join(format!("{pid}.json"))).ok()?;
    let (id, recorded) = registry_entry(&text, pid)?;
    if !same_process((processes.start)(pid)?, recorded) {
        return None;
    }
    let file = format!("{id}.jsonl");
    let others = std::fs::read_dir(claude.join("projects"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    Some(
        dirs.iter()
            .cloned()
            .chain(others)
            .map(|dir| dir.join(&file))
            .find(|path| path.is_file()),
    )
}

/// The session log of the agent in the terminal described by `facts`
/// (`terminal.get`), if one can be found.
pub(crate) fn find(facts: &Value) -> Option<AgentSession> {
    // One process-table read per lookup, and only if a pid needs it.
    let table = std::cell::OnceCell::new();
    let load = || table.get_or_init(|| ProcessTable::load().ok());
    let start = |pid: u64| {
        let up = load().as_ref()?.uptime(u32::try_from(pid).ok()?)?;
        SystemTime::now().checked_sub(Duration::from_secs(up))
    };
    let descendants = |pid: u64| -> Vec<u64> {
        let (Some(table), Ok(pid)) = (load().as_ref(), u32::try_from(pid)) else {
            return Vec::new();
        };
        table.tree(pid).into_iter().skip(1).map(u64::from).collect()
    };
    let age = |pid: u64| match table.get() {
        Some(loaded) => {
            let up = loaded.as_ref()?.uptime(u32::try_from(pid).ok()?)?;
            SystemTime::now().checked_sub(Duration::from_secs(up))
        }
        None => crate::daemon::process::age(u32::try_from(pid).ok()?)
            .and_then(|up| SystemTime::now().checked_sub(Duration::from_secs(up))),
    };
    let processes = Processes {
        start: &start,
        descendants: &descendants,
        age: &age,
    };
    find_with(
        facts,
        root("CLAUDE_CONFIG_DIR", ".claude"),
        root("PI_CODING_AGENT_DIR", ".pi/agent"),
        &processes,
    )
}

/// `find`, with the agents' folders and the processes given.
pub(crate) fn find_with(
    facts: &Value,
    claude: Option<PathBuf>,
    pi: Option<PathBuf>,
    processes: &Processes,
) -> Option<AgentSession> {
    let kind = agent_kind(facts)?;
    let mut cwds: Vec<String> = ["/foreground/cwd", "/cwd"]
        .iter()
        .filter_map(|p| facts.pointer(p).and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    if let Some(real) = cwds
        .first()
        .and_then(|c| std::fs::canonicalize(c).ok())
        .map(|p| p.to_string_lossy().into_owned())
    {
        cwds.push(real);
    }
    cwds.dedup();
    let mut by_pid = None;
    let dirs: Vec<PathBuf> = match kind {
        AgentKind::Pi => {
            let sessions = pi?.join("sessions");
            cwds.iter().map(|c| sessions.join(pi_slug(c))).collect()
        }
        AgentKind::Claude => {
            let claude = claude?;
            let projects = claude.join("projects");
            let dirs: Vec<PathBuf> = cwds
                .iter()
                .flat_map(|c| claude_slugs(c))
                .map(|slug| projects.join(slug))
                .collect();
            // The foreground process may be a launcher (a wrapper script,
            // `npx`) with Claude Code as its child: try it, then its
            // descendants.
            by_pid = facts
                .pointer("/foreground/pid")
                .and_then(Value::as_u64)
                .and_then(|pid| {
                    claude_log_by_pid(&claude, pid, &dirs, processes).or_else(|| {
                        (processes.descendants)(pid)
                            .into_iter()
                            .find_map(|child| claude_log_by_pid(&claude, child, &dirs, processes))
                    })
                });
            dirs
        }
    };
    let path = match by_pid {
        // This terminal's own session, with no log yet: nothing it touched,
        // never the newest log (another agent's).
        Some(None) => return None,
        Some(Some(path)) => path,
        None => {
            let since = started(facts, processes)?;
            let logs = dirs.iter().flat_map(|dir| logs_in(dir)).collect();
            newest_since(logs, since)?
        }
    };
    Some(AgentSession {
        agent: kind.as_str().to_owned(),
        kind: "path".to_owned(),
        value: path.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn slugs_match_what_the_agents_write() {
        // Folders as found in ~/.pi/agent/sessions and ~/.claude/projects.
        assert_eq!(pi_slug("/Users/adamchmara"), "--Users-adamchmara--");
        assert_eq!(pi_slug("/private/tmp/af-live"), "--private-tmp-af-live--");
        assert_eq!(
            claude_slugs("/private/tmp/nv9076-e2e.apps/agent"),
            [
                "-private-tmp-nv9076-e2e.apps-agent".to_owned(),
                "-private-tmp-nv9076-e2e-apps-agent".to_owned()
            ]
        );
    }

    #[test]
    fn the_agent_is_known_by_its_report_or_its_program() {
        assert_eq!(
            agent_kind(&json!({"status": {"app": "pi"}})),
            Some(AgentKind::Pi)
        );
        assert_eq!(
            agent_kind(&json!({"status": {"app": "claude-code"}})),
            Some(AgentKind::Claude)
        );
        assert_eq!(
            agent_kind(&json!({"foreground": {"name": "claude"}})),
            Some(AgentKind::Claude)
        );
        assert_eq!(agent_kind(&json!({"foreground": {"name": "pip"}})), None);
        assert_eq!(agent_kind(&json!({"status": {"app": "codex"}})), None);
    }

    #[test]
    fn the_newest_log_written_since_the_agent_started_wins() {
        let t = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        let files = vec![
            (PathBuf::from("old.jsonl"), t(100)),
            (PathBuf::from("mine.jsonl"), t(500)),
            (PathBuf::from("resumed.jsonl"), t(700)),
        ];
        assert_eq!(
            newest_since(files.clone(), t(400)),
            Some(PathBuf::from("resumed.jsonl"))
        );
        assert_eq!(
            newest_since(files, t(800)),
            None,
            "nothing written since it started"
        );
    }

    #[test]
    fn a_registry_entry_needs_its_pid_a_plain_id_and_a_start() {
        let at = |ms: u64| SystemTime::UNIX_EPOCH + Duration::from_millis(ms);
        assert_eq!(
            registry_entry(
                r#"{"pid":7,"sessionId":"ab85a81d-b63d","startedAt":5000}"#,
                7
            ),
            Some(("ab85a81d-b63d".to_owned(), at(5000)))
        );
        assert_eq!(
            registry_entry(r#"{"pid":8,"sessionId":"a","startedAt":5000}"#, 7),
            None,
            "a record for another pid"
        );
        assert_eq!(
            registry_entry(r#"{"pid":7,"sessionId":"../../etc/x","startedAt":5000}"#, 7),
            None
        );
        assert_eq!(
            registry_entry(r#"{"pid":7,"sessionId":"","startedAt":5000}"#, 7),
            None
        );
        assert_eq!(
            registry_entry(r#"{"pid":7,"sessionId":"a"}"#, 7),
            None,
            "no start: the process can't be checked"
        );
        assert_eq!(registry_entry("not json", 7), None);
    }

    #[test]
    fn a_pid_given_to_a_later_process_is_not_the_recorded_one() {
        let at = |s: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(s);
        assert!(
            same_process(at(100), at(111)),
            "Claude records its start after it starts"
        );
        assert!(
            same_process(at(102), at(100)),
            "etime and clock granularity"
        );
        assert!(
            !same_process(at(500), at(100)),
            "started after the record: a reused pid"
        );
    }

    /// A Claude config folder in the temp dir, with one project for `/work`.
    struct Claude {
        root: PathBuf,
        project: PathBuf,
    }

    impl Claude {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("herdr-nvim-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let project = root.join("projects").join("-work");
            std::fs::create_dir_all(&project).unwrap();
            std::fs::create_dir_all(root.join("sessions")).unwrap();
            Self { root, project }
        }

        fn log(&self, dir: &Path, id: &str) -> PathBuf {
            std::fs::create_dir_all(dir).unwrap();
            let path = dir.join(format!("{id}.jsonl"));
            std::fs::write(&path, "").unwrap();
            path
        }

        fn record(&self, pid: u64, id: &str, started_s: u64) {
            std::fs::write(
                self.root.join("sessions").join(format!("{pid}.json")),
                format!(
                    r#"{{"pid":{pid},"sessionId":"{id}","startedAt":{}}}"#,
                    started_s * 1000
                ),
            )
            .unwrap();
        }

        /// What `find` answers for a Claude terminal in `/work` whose
        /// foreground process is `pid`, with processes as `starts` (pid, start
        /// in s) and `table` say.
        fn find(&self, pid: u64, starts: &[(u64, u64)], table: &[(u64, u64)]) -> Option<PathBuf> {
            let start = |p: u64| {
                starts
                    .iter()
                    .find(|(q, _)| *q == p)
                    .map(|(_, s)| SystemTime::UNIX_EPOCH + Duration::from_secs(*s))
            };
            // The processes under `p` in `table` (child, parent), nearest first.
            let descendants = |p: u64| {
                let mut found = vec![p];
                let mut i = 0;
                while i < found.len() {
                    let parent = found[i];
                    found.extend(
                        table
                            .iter()
                            .filter(|(_, pp)| *pp == parent)
                            .map(|(c, _)| *c),
                    );
                    i += 1;
                }
                found.split_off(1)
            };
            let processes = Processes {
                start: &start,
                descendants: &descendants,
                age: &start,
            };
            let facts = serde_json::json!({
                "status": {"app": "claude-code"},
                "foreground": {"pid": pid, "cwd": "/work"},
            });
            find_with(&facts, Some(self.root.clone()), None, &processes)
                .map(|s| PathBuf::from(s.value))
        }
    }

    impl Claude {
        /// `find` with no process facts at all, only the terminal's creation.
        fn find_created(&self, pid: u64, created_s: u64) -> Option<PathBuf> {
            let start = |_: u64| None;
            let descendants = |_: u64| Vec::new();
            let processes = Processes {
                start: &start,
                descendants: &descendants,
                age: &start,
            };
            let facts = serde_json::json!({
                "status": {"app": "claude-code"},
                "foreground": {"pid": pid, "cwd": "/work"},
                "created_ms": created_s * 1000,
            });
            find_with(&facts, Some(self.root.clone()), None, &processes)
                .map(|s| PathBuf::from(s.value))
        }
    }

    impl Drop for Claude {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn two_claudes_in_one_folder_each_get_their_own_log() {
        // The newest-written guess gives both terminals the busier session's
        // log; the pid records tell them apart.
        let c = Claude::new("two");
        let quiet = c.log(&c.project, "quiet");
        let busy = c.log(&c.project, "busy");
        c.record(1, "quiet", 1000);
        c.record(2, "busy", 1000);
        let starts = [(1, 990), (2, 995)];
        assert_eq!(c.find(1, &starts, &[]), Some(quiet));
        assert_eq!(c.find(2, &starts, &[]), Some(busy));
    }

    #[test]
    fn a_log_under_another_project_folder_is_found_by_its_id() {
        let c = Claude::new("moved");
        let moved = c.log(&c.root.join("projects").join("-elsewhere"), "moved");
        c.record(3, "moved", 1000);
        assert_eq!(c.find(3, &[(3, 990)], &[]), Some(moved));
    }

    #[test]
    fn a_fresh_claude_with_no_log_yet_is_not_given_its_neighbours() {
        // Its record names a session with no log yet; the newest log in the
        // folder is the other Claude's, and a child (a tool) has no record.
        let c = Claude::new("fresh");
        let _other = c.log(&c.project, "other");
        c.record(6, "fresh", 1000);
        assert_eq!(c.find(6, &[(6, 999), (7, 1001)], &[(7, 6)]), None);
    }

    #[test]
    fn a_reused_pid_falls_back_to_the_newest_log() {
        // The record is from a Claude that ended; pid 4 now belongs to a
        // process that started later. Its old log is not this terminal's.
        let c = Claude::new("reused");
        let _old = c.log(&c.root.join("projects").join("-old"), "old");
        let fresh = c.log(&c.project, "fresh");
        c.record(4, "old", 1000);
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(c.find(4, &[(4, now - 60)], &[]), Some(fresh));
    }

    #[test]
    fn a_stale_launcher_record_still_finds_the_claude_under_it() {
        // The child's log is elsewhere and older than a busier log in the
        // terminal's folder, so only the child's record can name it: the
        // newest-log fallback would answer `busy`.
        let c = Claude::new("launcher");
        let child = c.log(&c.root.join("projects").join("-elsewhere"), "child");
        let busy = c.log(&c.project, "busy");
        let old = std::time::SystemTime::now() - Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&child)
            .unwrap()
            .set_modified(old)
            .unwrap();
        c.record(10, "busy", 1000); // left by an ended Claude; 10 is now a wrapper
        c.record(11, "child", 5010);
        let starts = [(10, 5000), (11, 5001)];
        assert_eq!(c.find(10, &starts, &[(11, 10)]), Some(child));
        assert_eq!(
            c.find(10, &starts, &[]),
            Some(busy),
            "without the child: the fallback"
        );
    }

    #[test]
    fn an_unverifiable_record_falls_back_to_the_newest_log() {
        // A record whose process start can't be read (the process table
        // failed) is not trusted; the newest-log rule answers instead.
        let c = Claude::new("unverified");
        let _recorded = c.log(&c.root.join("projects").join("-old"), "recorded");
        let newest = c.log(&c.project, "newest");
        c.record(5, "recorded", 1000);
        assert_eq!(
            c.find(5, &[], &[]),
            None,
            "no start at all: nothing to compare logs to"
        );
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        assert_eq!(c.find_created(5, now - 60), Some(newest));
    }
}
