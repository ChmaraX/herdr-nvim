//! Codex: `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`, whose
//! first line (`session_meta`) has the session's folder and start.
//!
//! Its session: the TUI's `agent_session` (herdr's hook). In the app nothing
//! names it: Codex keeps no record per process (its thread id is only in the
//! environment of the commands it runs). So the session is the one rollout
//! started in the agent's folder since its process started, if exactly one
//! was; the picker says it guessed. Two or more: no log, git only.
//!
//! Reading: `item_completed` `FileChange` events, whatever tool made the
//! change (`apply_patch`, a code-mode script); Codex reads through shell
//! commands, so it has no read rows.

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use serde::Deserialize;

use super::scan::{has, lines};
use super::{parse_iso8601_unix, Agent, Env, Located, Log, Op, Reported, Touch};

pub(super) fn locate(agent: &Agent, env: &Env) -> Located {
    let sessions = env.codex.join("sessions");
    let found = |file: Option<PathBuf>| {
        file.filter(|file| file.is_file())
            .map(|file| Log {
                file,
                subs: Vec::new(),
                note: None,
            })
            .ok_or(None)
    };
    match &agent.reported {
        Some(Reported::Path(path)) => found(Some(path.clone())),
        Some(Reported::Id(id)) => found(
            rollouts(&sessions, SystemTime::UNIX_EPOCH)
                .find(|file| file.to_string_lossy().ends_with(&format!("-{id}.jsonl"))),
        ),
        _ => {
            let started = agent.pid.and_then(|pid| env.started(pid)).ok_or(None)?;
            guess(&sessions, &agent.cwd, started)
        }
    }
}

/// The one rollout started in `cwd` since `started`.
fn guess(sessions: &Path, cwd: &Path, started: SystemTime) -> Located {
    // The process table counts whole seconds.
    let since = started - Duration::from_secs(2);
    let cwds = [cwd.to_path_buf(), crate::pathkey::canonical(cwd)];
    let mut matches: Vec<PathBuf> = rollouts(sessions, since)
        .filter(|file| {
            meta(file).is_some_and(|(folder, at)| {
                cwds.iter().any(|cwd| *cwd == folder) && at >= unix(since)
            })
        })
        .collect();
    match matches.len() {
        1 => Ok(Log {
            file: matches.remove(0),
            subs: Vec::new(),
            note: Some("codex: its session is the only one started here".to_owned()),
        }),
        0 => Err(Some("codex: no session log found".to_owned())),
        n => Err(Some(format!(
            "codex: {n} sessions started here, showing git only"
        ))),
    }
}

fn unix(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Rollouts written since `since`, from the day folders that can hold them
/// (the folders are in local time, so one day earlier too).
fn rollouts(sessions: &Path, since: SystemTime) -> impl Iterator<Item = PathBuf> {
    let from = unix(since).saturating_sub(86_400);
    let children = |dir: &Path| -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        paths.sort();
        paths
    };
    let days: Vec<PathBuf> = children(sessions)
        .into_iter()
        .flat_map(|year| children(&year))
        .flat_map(|month| children(&month))
        .filter(|day| day_start(day).is_some_and(|start| start + 86_400 >= from))
        .collect();
    days.into_iter()
        .flat_map(move |day| children(&day))
        .filter(move |file| {
            file.extension().is_some_and(|ext| ext == "jsonl")
                && std::fs::metadata(file)
                    .and_then(|m| m.modified())
                    .is_ok_and(|written| written >= since)
        })
}

/// The start of a `YYYY/MM/DD` folder's day, in UTC.
fn day_start(day: &Path) -> Option<u64> {
    let mut parts = day
        .iter()
        .rev()
        .take(3)
        .map(|p| p.to_str()?.parse::<u32>().ok());
    let (d, m, y) = (parts.next()??, parts.next()??, parts.next()??);
    super::unix_from_civil(i64::from(y), m, d, 0)
}

/// A rollout's folder and start, from its first line.
fn meta(file: &Path) -> Option<(PathBuf, u64)> {
    use std::io::BufRead;
    #[derive(Deserialize)]
    struct Line {
        payload: Meta,
    }
    #[derive(Deserialize)]
    struct Meta {
        cwd: PathBuf,
        timestamp: String,
    }
    let mut first = String::new();
    std::io::BufReader::new(std::fs::File::open(file).ok()?)
        .read_line(&mut first)
        .ok()?;
    let line: Line = serde_json::from_str(&first).ok()?;
    Some((
        line.payload.cwd,
        parse_iso8601_unix(&line.payload.timestamp)?,
    ))
}

#[derive(Deserialize)]
struct Event<'a> {
    #[serde(borrow, default)]
    timestamp: Option<&'a str>,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    item: Option<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    changes: std::collections::BTreeMap<String, Change>,
}

#[derive(Deserialize)]
struct Change {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    move_path: Option<String>,
}

pub(super) fn read(bytes: &[u8]) -> Vec<Touch> {
    let mut out = Vec::new();
    for line in lines(bytes) {
        if !has(line, "\"FileChange\"") {
            continue;
        }
        let Ok(event) = serde_json::from_slice::<Event>(line) else {
            continue;
        };
        let Some(item) = event.payload.item else {
            continue;
        };
        if event.payload.kind != "item_completed"
            || item.kind != "FileChange"
            || item.status.as_deref() != Some("completed")
        {
            continue;
        }
        let at = event.timestamp.and_then(parse_iso8601_unix);
        for (path, change) in item.changes {
            let (path, op) = match (change.kind.as_str(), change.move_path) {
                ("add", _) => (path, Op::Write),
                ("update", Some(to)) => (to, Op::Write),
                ("update", None) => (path, Op::Edit),
                _ => continue,
            };
            out.push(Touch {
                path,
                op,
                at,
                by: None,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines from a Codex 0.163 rollout (the gate's scratch session): a
    /// code-mode script's `apply_patch` adding `new.md` and updating `a.md`.
    #[test]
    fn reads_completed_file_changes() {
        let text = [
            r#"{"timestamp":"2026-12-05T22:25:37.655Z","type":"session_meta","payload":{"id":"01a2484f","timestamp":"2026-12-05T22:25:31.562Z","cwd":"/private/tmp/hn-gate-codex"}}"#,
            r#"{"timestamp":"2026-12-05T22:28:36.113Z","type":"response_item","payload":{"type":"custom_tool_call","status":"completed","call_id":"c1","name":"exec","input":"text(await tools.apply_patch(patch)); // FileChange"}}"#,
            r#"{"timestamp":"2026-12-05T22:28:36.210Z","type":"event_msg","payload":{"type":"item_completed","thread_id":"01a2484f","item":{"type":"FileChange","id":"exec-4d2e","changes":{"/private/tmp/hn-gate-codex/new.md":{"type":"add","content":"hello\n"},"/private/tmp/hn-gate-codex/a.md":{"type":"update","unified_diff":"@@ -1 +1 @@\n-hi\n+bye\n","move_path":null}},"status":"completed"}}}"#,
            r#"{"timestamp":"2026-12-05T22:29:00.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","changes":{"/r/failed.md":{"type":"update"}},"status":"failed"}}}"#,
            r#"{"timestamp":"2026-12-05T22:30:00.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","changes":{"/r/old.md":{"type":"update","move_path":"/r/moved.md"},"/r/gone.md":{"type":"delete"}},"status":"completed"}}}"#,
        ]
        .join("\n");
        let got: Vec<(String, Op)> = read(text.as_bytes())
            .into_iter()
            .map(|t| (t.path, t.op))
            .collect();
        assert_eq!(
            got,
            [
                ("/private/tmp/hn-gate-codex/a.md".to_owned(), Op::Edit),
                ("/private/tmp/hn-gate-codex/new.md".to_owned(), Op::Write),
                ("/r/moved.md".to_owned(), Op::Write),
            ]
        );
    }

    /// Exactly one rollout started in the folder since the process started:
    /// that one, with a note. Two: none.
    #[test]
    fn guesses_only_a_unique_session() {
        let root = std::env::temp_dir().join(format!("hn-codex-{}", std::process::id()));
        let sessions = root.join("sessions");
        let day = sessions.join("2026/12/05");
        std::fs::create_dir_all(&day).unwrap();
        let rollout = |name: &str, cwd: &str, ts: &str| {
            let file = day.join(format!("rollout-{name}.jsonl"));
            std::fs::write(
                &file,
                format!(
                    r#"{{"type":"session_meta","payload":{{"cwd":"{cwd}","timestamp":"{ts}"}}}}"#
                ) + "\n",
            )
            .unwrap();
            file
        };
        // 2026-12-05T22:25:25Z: `date -u -r 1796509525`.
        let started = SystemTime::UNIX_EPOCH + Duration::from_secs(1796509525);
        let _before = rollout("a", "/w/repo", "2026-12-05T20:00:00.000Z");
        let _elsewhere = rollout("b", "/w/other", "2026-12-05T22:25:30.000Z");
        let mine = rollout("c", "/w/repo", "2026-12-05T22:25:31.562Z");
        let log = guess(&sessions, Path::new("/w/repo"), started).unwrap();
        assert_eq!(log.file, mine);
        assert!(log.note.is_some());
        rollout("d", "/w/repo", "2026-12-05T22:26:00.000Z");
        assert_eq!(
            guess(&sessions, Path::new("/w/repo"), started),
            Err(Some(
                "codex: 2 sessions started here, showing git only".into()
            ))
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
