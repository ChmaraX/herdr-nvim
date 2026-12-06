//! Claude Code: `<config dir>/projects/<cwd with non-alphanumerics as ->/<id>.jsonl`,
//! its sub-agents (Task/Agent tool) beside it in `<id>/subagents/agent-*.jsonl`.
//!
//! Its session: the TUI's `agent_session` (herdr's hook gives the path), or
//! in the app the record Claude Code keeps for each running process,
//! `sessions/<pid>.json` (`sessionId`, `startedAt` ms, `procStart`: the
//! process's start as `ps -o lstart` prints it, in UTC). The terminal's
//! program or a process under it (a launcher) is looked up; a record counts
//! only if that process started when the record says, since the pid may
//! belong to a new process now. A session with no log yet lists nothing,
//! never another session's log.
//!
//! Reading: `Read`, `Edit`, `MultiEdit`, `NotebookEdit` and `Write` calls,
//! each once its `tool_result` is not an error.

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use serde::Deserialize;

use super::scan::{has, lines, Calls, PathArgs};
use super::{parse_iso8601_unix, unix_from_civil, Agent, Env, Located, Log, Op, Reported, Touch};

pub(super) fn locate(agent: &Agent, env: &Env) -> Located {
    let projects = env.claude.join("projects");
    let file = match &agent.reported {
        Some(Reported::Path(path)) => Some(path.clone()),
        Some(Reported::Id(id)) => find_by_id(&projects, &agent.cwd, id),
        _ => {
            let id = agent
                .pid
                .and_then(|pid| session_of_process(pid, env))
                .ok_or(None)?;
            find_by_id(&projects, &agent.cwd, &id)
        }
    };
    let file = file.filter(|file| file.is_file()).ok_or(None)?;
    Ok(Log {
        subs: subagents(&file),
        file,
        note: None,
    })
}

/// The session id Claude Code recorded for `pid` or a process under it.
fn session_of_process(pid: u32, env: &Env) -> Option<String> {
    env.process_tree(pid).into_iter().find_map(|pid| {
        let text = std::fs::read_to_string(env.claude.join(format!("sessions/{pid}.json"))).ok()?;
        let record = Record::parse(&text, pid)?;
        record.is_process(env.started(pid)?).then_some(record.id)
    })
}

/// A `sessions/<pid>.json` record.
#[derive(Debug, PartialEq)]
struct Record {
    id: String,
    started_ms: Option<u64>,
    proc_start: Option<u64>,
}

impl Record {
    /// The record for `pid`, if it names that pid and a session id that is a
    /// plain file name.
    fn parse(text: &str, pid: u32) -> Option<Self> {
        #[derive(Deserialize)]
        struct Raw {
            pid: u32,
            #[serde(rename = "sessionId")]
            session_id: String,
            #[serde(default, rename = "startedAt")]
            started_at: Option<u64>,
            #[serde(default, rename = "procStart")]
            proc_start: Option<String>,
        }
        let raw: Raw = serde_json::from_str(text).ok()?;
        let plain = !raw.session_id.is_empty()
            && raw
                .session_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        (raw.pid == pid && plain).then(|| Self {
            id: raw.session_id,
            started_ms: raw.started_at,
            proc_start: raw.proc_start.as_deref().and_then(parse_lstart_utc),
        })
    }

    /// Whether a process that started at `process` is the one this record was
    /// written for. `procStart` is that process's start; without it, the
    /// process must have started before Claude Code wrote `startedAt`. Both
    /// allow 2 s for the process table's whole seconds.
    fn is_process(&self, process: SystemTime) -> bool {
        let process = process
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        match (self.proc_start, self.started_ms) {
            (Some(start), _) => process.abs_diff(start) <= 2,
            (None, Some(ms)) => process <= ms / 1000 + 2,
            (None, None) => false,
        }
    }
}

/// Pure: `ps -o lstart` text in UTC (`Sat Dec  5 22:34:05 2026`) as unix
/// seconds.
fn parse_lstart_utc(text: &str) -> Option<u64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut words = text.split_whitespace().skip(1);
    let month = words.next()?;
    let month = MONTHS.iter().position(|m| *m == month)? as u32 + 1;
    let day: u32 = words.next()?.parse().ok()?;
    let mut clock = words.next()?.split(':').map(|n| n.parse::<u64>().ok());
    let (h, m, s) = (clock.next()??, clock.next()??, clock.next()??);
    let year: i64 = words.next()?.parse().ok()?;
    unix_from_civil(year, month, day, h * 3600 + m * 60 + s)
}

/// `<id>.jsonl` in the cwd's project folder (both of Claude Code's
/// spellings of it), else in any project folder.
fn find_by_id(projects: &Path, cwd: &Path, id: &str) -> Option<PathBuf> {
    let file = format!("{id}.jsonl");
    let cwd = cwd.to_string_lossy();
    let own = [
        cwd.replace('/', "-"),
        cwd.chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect(),
    ]
    .map(|slug| projects.join(slug));
    let others = std::fs::read_dir(projects)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path());
    own.into_iter()
        .chain(others)
        .map(|dir| dir.join(&file))
        .find(|path| path.is_file())
}

/// The session's sub-agent logs, each named by its agent type
/// (`agent-<id>.meta.json`).
fn subagents(file: &Path) -> Vec<(String, PathBuf)> {
    let dir = file.with_extension("").join("subagents");
    let mut subs: Vec<(String, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
        .map(|path| {
            #[derive(Deserialize)]
            struct Meta {
                #[serde(rename = "agentType")]
                agent_type: String,
            }
            let name = std::fs::read_to_string(path.with_extension("meta.json"))
                .ok()
                .and_then(|text| serde_json::from_str::<Meta>(&text).ok())
                .map_or_else(|| "agent".to_owned(), |meta| meta.agent_type);
            (name, path)
        })
        .collect();
    subs.sort();
    subs
}

#[derive(Deserialize)]
struct Entry<'a> {
    #[serde(borrow, default)]
    timestamp: Option<&'a str>,
    #[serde(borrow)]
    message: Message<'a>,
}

#[derive(Deserialize)]
struct Message<'a> {
    #[serde(borrow, default)]
    content: Content<'a>,
}

/// A message's content: blocks, or a user's plain text (no blocks).
#[derive(Deserialize, Default)]
#[serde(untagged)]
enum Content<'a> {
    #[serde(borrow)]
    Blocks(Vec<Block<'a>>),
    #[default]
    Text,
    Other(serde::de::IgnoredAny),
}

#[derive(Deserialize)]
struct Block<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    #[serde(borrow, default)]
    id: Option<&'a str>,
    #[serde(borrow, default)]
    name: Option<&'a str>,
    #[serde(borrow, default)]
    input: Option<Input<'a>>,
    #[serde(borrow, default)]
    tool_use_id: Option<&'a str>,
    #[serde(default)]
    is_error: bool,
}

#[derive(Deserialize)]
struct Input<'a> {
    #[serde(borrow, flatten)]
    file: PathArgs<'a>,
    #[serde(borrow, default)]
    notebook_path: Option<std::borrow::Cow<'a, str>>,
}

fn op(tool: &str) -> Option<Op> {
    match tool {
        "Read" => Some(Op::Read),
        "Edit" | "MultiEdit" | "NotebookEdit" => Some(Op::Edit),
        "Write" => Some(Op::Write),
        _ => None,
    }
}

pub(super) fn read(bytes: &[u8]) -> Vec<Touch> {
    let mut calls = Calls::default();
    for line in lines(bytes) {
        if !(has(line, "\"tool_use\"") || has(line, "\"tool_result\"")) {
            continue;
        }
        let Ok(entry) = serde_json::from_slice::<Entry>(line) else {
            continue;
        };
        let Content::Blocks(blocks) = entry.message.content else {
            continue;
        };
        let at = entry.timestamp.and_then(parse_iso8601_unix);
        for block in blocks {
            match block.kind {
                "tool_use" => {
                    let path = block
                        .input
                        .as_ref()
                        .and_then(|input| input.file.get().or(input.notebook_path.as_deref()));
                    if let (Some(id), Some(op), Some(path)) =
                        (block.id, block.name.and_then(op), path)
                    {
                        calls.call(id, path, op, at);
                    }
                }
                "tool_result" => {
                    if let Some(id) = block.tool_use_id {
                        calls.result(id, !block.is_error);
                    }
                }
                _ => {}
            }
        }
    }
    calls.done
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn proc_start_is_utc_text() {
        // Written by Claude Code 2.1.336 for a process `ps -o lstart` (local
        // time, CET) showed as `Sat Dec  5 23:34:05 2026`.
        // `date -u -r 1796510045` => Sat Dec  5 22:34:05 UTC 2026.
        assert_eq!(
            parse_lstart_utc("Sat Dec  5 22:34:05 2026"),
            Some(1796510045)
        );
        assert_eq!(
            parse_lstart_utc("Thu Dec 31 23:59:59 2026"),
            Some(1798761599)
        );
        assert_eq!(parse_lstart_utc("Sat Dez  5 22:34:05 2026"), None);
        assert_eq!(parse_lstart_utc(""), None);
    }

    #[test]
    fn a_record_counts_only_for_the_process_it_was_written_for() {
        let text = r#"{"pid":95821,"sessionId":"01e0b548-39aa","cwd":"/r","startedAt":1796510045394,
            "procStart":"Sat Dec  5 22:34:05 2026","version":"2.1.336","kind":"interactive"}"#;
        let record = Record::parse(text, 95821).unwrap();
        assert_eq!(record.id, "01e0b548-39aa");
        let at = |secs: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(secs);
        assert!(record.is_process(at(1796510045)));
        assert!(record.is_process(at(1796510046)), "whole seconds");
        // An hour off: the local-time reading of `procStart` in CET.
        assert!(!record.is_process(at(1796510045 - 3600)));
        assert!(!record.is_process(at(1796513000)), "pid reused later");
        assert_eq!(Record::parse(text, 1), None, "another pid's record");
        // Claude Code's older records have no `procStart`: the process must
        // have started before the record.
        let old =
            Record::parse(r#"{"pid":7,"sessionId":"s","startedAt":1796510045394}"#, 7).unwrap();
        assert!(old.is_process(at(1796510040)));
        assert!(!old.is_process(at(1796510100)));
        // A record with no session (seen from Claude Code 2.1.336's peers).
        assert_eq!(
            Record::parse(
                r#"{"peerToken":"x","procStart":"Sat Dec  5 00:42:41 2026"}"#,
                7
            ),
            None
        );
    }

    /// The record of the process that runs this test, in a scratch config
    /// dir: its log once it has one, and never a reused pid's.
    #[test]
    fn finds_the_log_by_this_processs_record_and_none_without_a_log() {
        let home = std::env::temp_dir().join(format!("hn-claude-{}", std::process::id()));
        let env = Env::at(&home);
        let pid = std::process::id();
        let record = |started: SystemTime| {
            let ms = started
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_millis();
            std::fs::write(
                env.claude.join(format!("sessions/{pid}.json")),
                format!(r#"{{"pid":{pid},"sessionId":"sid-1","startedAt":{ms}}}"#),
            )
            .unwrap();
        };
        std::fs::create_dir_all(env.claude.join("sessions")).unwrap();
        record(SystemTime::now());
        let agent = Agent {
            pid: Some(pid),
            cwd: PathBuf::from("/work/repo"),
            ..Agent::default()
        };
        assert_eq!(
            locate(&agent, &env),
            Err(None),
            "a fresh session: no log yet"
        );
        let dir = env.claude.join("projects/-work-repo");
        std::fs::create_dir_all(dir.join("sid-1/subagents")).unwrap();
        std::fs::write(dir.join("sid-1.jsonl"), "").unwrap();
        std::fs::write(dir.join("sid-1/subagents/agent-a1.jsonl"), "").unwrap();
        std::fs::write(
            dir.join("sid-1/subagents/agent-a1.meta.json"),
            r#"{"agentType":"Explore","description":"look"}"#,
        )
        .unwrap();
        let log = locate(&agent, &env).unwrap();
        assert_eq!(log.file, dir.join("sid-1.jsonl"));
        assert_eq!(
            log.subs,
            [(
                "Explore".to_owned(),
                dir.join("sid-1/subagents/agent-a1.jsonl")
            )]
        );
        // Written before this process started: another process had the pid.
        record(SystemTime::now() - Duration::from_secs(3 * 86_400 * 365));
        assert_eq!(locate(&agent, &env), Err(None));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn reads_the_calls_that_worked() {
        let text = [
            r#"{"type":"user","message":{"role":"user","content":"Fix it"},"timestamp":"2026-07-19T10:00:00.000Z"}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"u1","name":"Read","input":{"file_path":"/r/a.rs"}},{"type":"tool_use","id":"u2","name":"Edit","input":{"file_path":"/r/b.rs","old_string":"x","new_string":"y"}}]},"timestamp":"2026-07-19T10:01:00.000Z"}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"u1","content":"…"},{"type":"tool_result","tool_use_id":"u2","content":"String to replace not found","is_error":true}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"u3","name":"NotebookEdit","input":{"notebook_path":"/r/n.ipynb"}},{"type":"tool_use","id":"u4","name":"Bash","input":{"command":"ls"}}]},"timestamp":"2026-07-19T10:02:00.000Z"}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"u3","content":"ok"},{"type":"tool_result","tool_use_id":"u4","content":"ok"}]}}"#,
        ]
        .join("\n");
        let touches = read(text.as_bytes());
        let got: Vec<(&str, Op)> = touches.iter().map(|t| (t.path.as_str(), t.op)).collect();
        assert_eq!(got, [("/r/a.rs", Op::Read), ("/r/n.ipynb", Op::Edit)]);
        // 2026-07-19T10:01:00Z: `date -u -r 1784455260`.
        assert_eq!(touches[0].at, Some(1784455260));
    }
}
