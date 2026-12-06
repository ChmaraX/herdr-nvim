//! Antigravity CLI: `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl`.
//!
//! Its session: only the TUI's `agent_session` (herdr's hook). Reading: the
//! `tool_calls` of each record. The transcript has no results, so every
//! call counts.

use serde::Deserialize;

use super::scan::{has, lines};
use super::{parse_iso8601_unix, Agent, Env, Located, Log, Op, Reported, Touch};

pub(super) fn locate(agent: &Agent, env: &Env) -> Located {
    let file = match &agent.reported {
        Some(Reported::Path(path)) => path.clone(),
        Some(Reported::Id(id)) => env
            .gemini
            .join("antigravity-cli/brain")
            .join(id)
            .join(".system_generated/logs/transcript.jsonl"),
        _ => return Err(None),
    };
    if !file.is_file() {
        return Err(None);
    }
    Ok(Log {
        file,
        subs: Vec::new(),
        note: None,
    })
}

#[derive(Deserialize)]
struct Record<'a> {
    #[serde(borrow, default)]
    created_at: Option<&'a str>,
    #[serde(borrow, default)]
    tool_calls: Vec<Call<'a>>,
}

#[derive(Deserialize)]
struct Call<'a> {
    #[serde(borrow)]
    name: &'a str,
    #[serde(borrow, default)]
    args: Option<Args<'a>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Args<'a> {
    #[serde(borrow, default)]
    target_file: Option<&'a str>,
    #[serde(borrow, default)]
    absolute_path: Option<&'a str>,
    #[serde(borrow, default)]
    target_file_path: Option<&'a str>,
}

fn op(tool: &str) -> Option<Op> {
    match tool {
        "write_to_file" => Some(Op::Write),
        "replace_file_content" => Some(Op::Edit),
        "view_file" | "read_file" => Some(Op::Read),
        _ => None,
    }
}

pub(super) fn read(bytes: &[u8]) -> Vec<Touch> {
    let mut out = Vec::new();
    for line in lines(bytes) {
        if !has(line, "\"tool_calls\"") {
            continue;
        }
        let Ok(record) = serde_json::from_slice::<Record>(line) else {
            continue;
        };
        let at = record.created_at.and_then(parse_iso8601_unix);
        for call in record.tool_calls {
            let path = call
                .args
                .and_then(|a| a.target_file.or(a.absolute_path).or(a.target_file_path));
            if let (Some(op), Some(path)) = (op(call.name), path) {
                out.push(Touch {
                    path: path.to_owned(),
                    op,
                    at,
                    by: None,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_tool_calls() {
        let text = r#"{"created_at":"2026-08-30T10:00:00Z","tool_calls":[{"name":"write_to_file","args":{"TargetFile":"/repo/main.rs"}},{"name":"view_file","args":{"AbsolutePath":"/repo/lib.rs"}},{"name":"run_command","args":{"CommandLine":"ls"}}]}"#;
        let got: Vec<(String, Op)> = read(text.as_bytes())
            .into_iter()
            .map(|t| (t.path, t.op))
            .collect();
        assert_eq!(
            got,
            [
                ("/repo/main.rs".to_owned(), Op::Write),
                ("/repo/lib.rs".to_owned(), Op::Read)
            ]
        );
    }
}
