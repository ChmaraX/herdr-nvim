//! pi: `<agent dir>/sessions/--<cwd, / \ : as ->--/<time>_<id>.jsonl`
//! (pi's `docs/session-format.md`).
//!
//! Its session: the TUI's `agent_session` (path or id), or in the app the
//! resume command pi reports to its terminal (OSC 7577, `pi --session <id>`).
//! herdr-core keeps that command only in its own state file until it
//! exposes it in `terminal.get` (`resume_argv`).
//!
//! Reading: tool calls (`read`, `edit`, `write`) and calls a codemode script
//! made (`toolResult.nestedCalls`), each counted once its result says it
//! worked. A long session starts at its last compaction, whose
//! `details.readFiles` / `modifiedFiles` already list every file before it.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::scan::{has, lines, Calls, PathArgs};
use super::{parse_iso8601_unix, Agent, Env, Located, Log, Op, Reported, Touch};

pub(super) fn locate(agent: &Agent, env: &Env) -> Located {
    let file = match &agent.reported {
        Some(Reported::Path(path)) => Some(path.clone()),
        Some(Reported::Id(id)) => find_by_id(&sessions_dirs(&env.pi, &agent.cwd), id),
        Some(Reported::Resume(argv)) => from_resume_argv(argv, &agent.cwd, env),
        None => None,
    };
    file.filter(|file| file.is_file())
        .map(|file| Log {
            file,
            subs: Vec::new(),
            note: None,
        })
        .ok_or(None)
}

/// The session file pi's resume command names (`pi [--agent-dir D]
/// [--session-dir S] --session <id>`).
fn from_resume_argv(argv: &[String], cwd: &Path, env: &Env) -> Option<PathBuf> {
    let flag = |name: &str| {
        let at = argv.iter().position(|arg| arg == name)?;
        argv.get(at + 1).map(String::as_str)
    };
    let id = flag("--session")?;
    let dirs = match (flag("--session-dir"), flag("--agent-dir")) {
        (Some(dir), _) => vec![PathBuf::from(dir)],
        (None, Some(agent_dir)) => sessions_dirs(Path::new(agent_dir), cwd),
        (None, None) => sessions_dirs(&env.pi, cwd),
    };
    find_by_id(&dirs, id)
}

/// The folders pi keeps `cwd`'s sessions in: as given, and as resolved.
fn sessions_dirs(agent_dir: &Path, cwd: &Path) -> Vec<PathBuf> {
    let mut cwds = vec![cwd.to_path_buf()];
    let real = crate::pathkey::canonical(cwd);
    if real != cwd {
        cwds.push(real);
    }
    cwds.iter()
        .map(|cwd| {
            agent_dir
                .join("sessions")
                .join(slug(&cwd.to_string_lossy()))
        })
        .collect()
}

/// Pure: pi's folder name for `cwd`.
fn slug(cwd: &str) -> String {
    let trimmed = cwd.strip_prefix(['/', '\\']).unwrap_or(cwd);
    format!("--{}--", trimmed.replace(['/', '\\', ':'], "-"))
}

fn find_by_id(dirs: &[PathBuf], id: &str) -> Option<PathBuf> {
    let suffix = format!("_{id}.jsonl");
    dirs.iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(&suffix))
        })
}

#[derive(Deserialize)]
struct Entry<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    #[serde(borrow, default)]
    timestamp: Option<&'a str>,
    #[serde(borrow, default)]
    message: Option<Message<'a>>,
    #[serde(default)]
    details: Option<Value>,
    #[serde(default, rename = "fromHook")]
    from_hook: bool,
}

#[derive(Deserialize)]
struct Message<'a> {
    #[serde(borrow)]
    role: &'a str,
    #[serde(borrow, default)]
    content: Option<Vec<Item<'a>>>,
    #[serde(borrow, default, rename = "toolCallId")]
    tool_call_id: Option<&'a str>,
    #[serde(default, rename = "isError")]
    is_error: bool,
    #[serde(borrow, default, rename = "nestedCalls")]
    nested_calls: Option<Nested<'a>>,
}

#[derive(Deserialize)]
struct Item<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    #[serde(borrow, default)]
    id: Option<&'a str>,
    #[serde(borrow, default)]
    name: Option<&'a str>,
    #[serde(borrow, default)]
    arguments: Option<PathArgs<'a>>,
}

#[derive(Deserialize)]
struct Nested<'a> {
    #[serde(borrow, default)]
    calls: Vec<NestedCall<'a>>,
}

#[derive(Deserialize)]
struct NestedCall<'a> {
    #[serde(borrow)]
    name: &'a str,
    #[serde(borrow)]
    status: &'a str,
    #[serde(borrow, default)]
    arguments: Option<PathArgs<'a>>,
}

fn op(tool: &str) -> Option<Op> {
    match tool {
        "read" => Some(Op::Read),
        "edit" => Some(Op::Edit),
        "write" => Some(Op::Write),
        _ => None,
    }
}

/// pi resolves a path after dropping one leading `@` (models copy `@file`
/// mentions from the prompt).
fn path_of(args: &PathArgs) -> Option<String> {
    let path = args.get()?;
    Some(path.strip_prefix('@').unwrap_or(path).to_owned())
}

pub(super) fn read(bytes: &[u8]) -> Vec<Touch> {
    let (start, mut out) = last_compaction(bytes);
    let mut calls = Calls::default();
    for line in lines(&bytes[start..]) {
        // Only an assistant's tool calls and their results can name a file.
        if !(has(line, "\"toolCall\"") || has(line, "\"toolResult\"")) {
            continue;
        }
        let Ok(entry) = serde_json::from_slice::<Entry>(line) else {
            continue;
        };
        let (Some(message), "message") = (entry.message, entry.kind) else {
            continue;
        };
        let at = entry.timestamp.and_then(parse_iso8601_unix);
        match message.role {
            "assistant" => {
                for item in message.content.into_iter().flatten() {
                    let (Some(id), Some(op), Some(path)) = (
                        item.id,
                        item.name.and_then(op),
                        item.arguments.as_ref().and_then(path_of),
                    ) else {
                        continue;
                    };
                    if item.kind == "toolCall" {
                        calls.call(id, &path, op, at);
                    }
                }
            }
            "toolResult" => {
                if let Some(id) = message.tool_call_id {
                    calls.result(id, !message.is_error);
                }
                for call in message.nested_calls.into_iter().flat_map(|n| n.calls) {
                    let (Some(op), Some(path), "ok") = (
                        op(call.name),
                        call.arguments.as_ref().and_then(path_of),
                        call.status,
                    ) else {
                        continue;
                    };
                    out.push(Touch {
                        path,
                        op,
                        at,
                        by: None,
                    });
                }
            }
            _ => {}
        }
    }
    out.extend(calls.done);
    out
}

/// The byte after the last compaction pi wrote itself, and the files its
/// details list (every file touched before it, with its time). `(0, [])`
/// without one.
fn last_compaction(bytes: &[u8]) -> (usize, Vec<Touch>) {
    let mut end = bytes.len();
    while end > 0 {
        // This line, without the newline that ends it.
        let start = memchr::memrchr(b'\n', &bytes[..end - 1]).map_or(0, |i| i + 1);
        let line = &bytes[start..end];
        if line.starts_with(b"{\"type\":\"compaction\"") {
            if let Some(touches) = compaction_files(line) {
                return (end, touches);
            }
        }
        end = start;
    }
    (0, Vec::new())
}

fn compaction_files(line: &[u8]) -> Option<Vec<Touch>> {
    let entry: Entry = serde_json::from_slice(line).ok()?;
    if entry.from_hook {
        return None;
    }
    let details = entry.details?;
    let at = entry.timestamp.and_then(parse_iso8601_unix);
    let list = |key: &str, op: Op| {
        details
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(move |path| Touch {
                path: path.to_owned(),
                op,
                at,
                by: None,
            })
    };
    // A list missing from the details means some other compaction made it.
    details.get("readFiles")?;
    details.get("modifiedFiles")?;
    Some(
        list("readFiles", Op::Read)
            .chain(list("modifiedFiles", Op::Edit))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn jsonl(entries: &[Value]) -> Vec<u8> {
        entries
            .iter()
            .map(|e| format!("{e}\n"))
            .collect::<String>()
            .into_bytes()
    }

    fn call(id: &str, tool: &str, path: &str, ts: &str) -> Value {
        json!({"type": "message", "timestamp": ts, "message": {"role": "assistant",
            "content": [{"type": "toolCall", "id": id, "name": tool, "arguments": {"path": path}}]}})
    }

    fn result(id: &str, ok: bool) -> Value {
        json!({"type": "message", "message": {"role": "toolResult", "toolCallId": id,
            "toolName": "edit", "content": [], "isError": !ok}})
    }

    fn paths(touches: &[Touch]) -> Vec<(&str, Op)> {
        touches.iter().map(|t| (t.path.as_str(), t.op)).collect()
    }

    /// A pi session as pi 1.8 writes it: an edit whose text wasn't there, a
    /// codemode script's calls (one failed), a bash call, and a compaction
    /// that lists what came before it.
    #[test]
    fn reads_what_worked_from_the_last_compaction_on() {
        let bytes = jsonl(&[
            json!({"type": "session", "version": 3, "id": "s", "cwd": "/repo"}),
            call("t0", "edit", "old.rs", "2026-07-22T11:00:00.000Z"),
            result("t0", true),
            json!({"type": "compaction", "timestamp": "2026-07-22T11:05:00.000Z", "summary": "…",
                "firstKeptEntryId": "x", "tokensBefore": 1,
                "details": {"readFiles": ["/repo/read.rs"], "modifiedFiles": ["/repo/old.rs"]}}),
            call("t1", "edit", "@src/a.rs", "2026-07-22T11:08:00.000Z"),
            result("t1", true),
            call(
                "t2",
                "edit",
                "src/missing-text.rs",
                "2026-07-22T11:08:01.000Z",
            ),
            result("t2", false),
            call("t3", "bash", "ignored", "2026-07-22T11:08:02.000Z"),
            result("t3", true),
            json!({"type": "message", "timestamp": "2026-07-22T11:09:00.000Z", "message": {
                "role": "toolResult", "toolCallId": "t4", "toolName": "code", "content": [],
                "isError": false, "nestedCalls": {"complete": true, "calls": [
                    {"id": "t4/1", "name": "write", "status": "ok", "arguments": {"path": "d.md", "content": "x"}},
                    {"id": "t4/2", "name": "edit", "status": "error", "arguments": {"path": "e.md"}},
                    {"id": "t4/3", "name": "bash", "status": "ok", "arguments": {"command": "ls"}}]}}}),
            call("t5", "read", "src/b.rs", "2026-07-22T11:10:00.000Z"),
        ]);
        let touches = read(&bytes);
        assert_eq!(
            paths(&touches),
            [
                ("/repo/read.rs", Op::Read),
                ("/repo/old.rs", Op::Edit),
                ("d.md", Op::Write),
                ("src/a.rs", Op::Edit),
            ],
            "the failed edit, the failed nested edit, bash and the read still \
             waiting for its result are not touches"
        );
        // 2026-07-22T11:05:00Z: `date -u -r 1784718300`.
        assert_eq!(touches[0].at, Some(1784718300));
    }

    #[test]
    fn a_compaction_without_pis_lists_reads_the_whole_log() {
        let bytes = jsonl(&[
            call("t0", "write", "a.rs", "2026-07-22T11:00:00.000Z"),
            result("t0", true),
            json!({"type": "compaction", "fromHook": true, "details": {"readFiles": [], "modifiedFiles": []}}),
        ]);
        assert_eq!(paths(&read(&bytes)), [("a.rs", Op::Write)]);
    }

    #[test]
    fn the_resume_command_names_the_session_file() {
        let home = std::env::temp_dir().join(format!("hn-pi-resume-{}", std::process::id()));
        let env = Env::at(&home);
        let dir = env.pi.join("sessions/--repo--");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("2026-12-05T22-15-01-411Z_01a24846.jsonl");
        std::fs::write(&file, "").unwrap();
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            from_resume_argv(
                &argv(&["pi", "--session", "01a24846"]),
                Path::new("/repo"),
                &env
            ),
            Some(file.clone())
        );
        assert_eq!(
            from_resume_argv(
                &argv(&[
                    "pi",
                    "--session-dir",
                    &dir.to_string_lossy(),
                    "--session",
                    "01a24846"
                ]),
                Path::new("/elsewhere"),
                &env
            ),
            Some(file)
        );
        assert_eq!(
            from_resume_argv(
                &argv(&["pi", "--session", "gone"]),
                Path::new("/repo"),
                &env
            ),
            None
        );
        assert_eq!(
            from_resume_argv(&argv(&["pi"]), Path::new("/repo"), &env),
            None
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn slugs_match_pis_folders() {
        assert_eq!(slug("/Users/adamchmara"), "--Users-adamchmara--");
        assert_eq!(slug("C:\\work\\x"), "--C--work-x--");
    }

    /// `HN_PI_LOG=<session> cargo test --release -- --ignored pi_read_speed --nocapture`:
    /// how long reading a real pi session takes (best of 5).
    #[test]
    #[ignore]
    fn pi_read_speed() {
        let file = std::env::var("HN_PI_LOG").expect("HN_PI_LOG=<a pi session file>");
        let mut best = std::time::Duration::MAX;
        let mut touches = Vec::new();
        for _ in 0..5 {
            let started = std::time::Instant::now();
            let bytes = std::fs::read(&file).unwrap();
            touches = read(&bytes);
            best = best.min(started.elapsed());
        }
        let unique: std::collections::HashSet<_> = touches.iter().map(|t| &t.path).collect();
        println!(
            "pi read: {:.1} ms, {} touches, {} files ({:.1} MB)",
            best.as_secs_f64() * 1e3,
            touches.len(),
            unique.len(),
            std::fs::metadata(&file).unwrap().len() as f64 / 1e6
        );
    }
}
