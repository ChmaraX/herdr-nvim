//! The command a terminal's program reported to bring its session back
//! (OSC 7577: pi's `pi --session <id>`).
//!
//! herdr-core keeps it but doesn't serve it yet: `terminal.get` has no
//! `resume`. Until it does, it is read from the core's own state file
//! (`<state>/herdr-core/<session>/terminals.json`, `terminals[].resume
//! .words[<pid>].record`), a private format: any surprise there means no
//! command, so the agent's log is not found (git and the screen are listed),
//! never someone else's.

use std::path::PathBuf;

use serde_json::Value;

/// The resume command the process `pid` reported in terminal `address`, if
/// it still runs as that terminal's foreground program.
pub(crate) fn argv(address: &str, pid: u32) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(state_file()?).ok()?;
    argv_in(&serde_json::from_str(&text).ok()?, address, pid)
}

/// The core's state folder holds the socket its terminals talk to
/// (`HC_TERMINAL_SOCKET`, set in each of them), else it is
/// `$XDG_STATE_HOME/herdr-core/$HC_SESSION`.
fn state_file() -> Option<PathBuf> {
    if let Some(socket) = std::env::var_os("HC_TERMINAL_SOCKET").filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(socket).parent()?.join("terminals.json"));
    }
    let state = std::env::var_os("XDG_STATE_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| crate::home::home_dir().map(|home| home.join(".local/state")))?;
    let session = std::env::var("HC_SESSION")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_owned());
    Some(
        state
            .join("herdr-core")
            .join(session)
            .join("terminals.json"),
    )
}

/// Pure: the command in herdr-core's state for `address`, reported by `pid`.
fn argv_in(state: &Value, address: &str, pid: u32) -> Option<Vec<String>> {
    let terminal = state
        .get("terminals")?
        .as_object()?
        .values()
        .find(|t| t.get("address").and_then(Value::as_str) == Some(address))?;
    let record = terminal.pointer(&format!("/resume/words/{pid}/record"))?;
    let owner = record.pointer("/owner/pid").and_then(Value::as_u64);
    if owner != Some(u64::from(pid)) || !record.get("gone_since").is_none_or(Value::is_null) {
        return None;
    }
    record
        .get("argv")?
        .as_array()?
        .iter()
        .map(|word| word.as_str().map(str::to_owned))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The shape herdr-core 0.1.23 writes (trimmed from a live state file).
    #[test]
    fn reads_the_foreground_programs_command() {
        let state = json!({"next_id": 9, "terminals": {"962": {
            "address": "t37r",
            "resume": {"token": "fbf8", "root": {"pid": 87757, "start": 1},
                "words": {"87799": {"time": 1796509360, "offset": 5713, "record": {
                    "owner": {"pid": 87799, "start": 52952299244812_u64},
                    "ancestors": [{"pid": 87757, "start": 1}],
                    "argv": ["pi", "--session", "01a2484d-5959"],
                    "reported_cwd": "/r", "owner_cwd": "/r", "gone_since": null}}}},
            "foreground": {"pid": 87799, "name": "node"}}}});
        assert_eq!(
            argv_in(&state, "t37r", 87799),
            Some(vec![
                "pi".into(),
                "--session".into(),
                "01a2484d-5959".into()
            ])
        );
        assert_eq!(argv_in(&state, "t37r", 1), None, "another process");
        assert_eq!(argv_in(&state, "t1", 87799), None, "another terminal");
        let mut gone = state.clone();
        gone["terminals"]["962"]["resume"]["words"]["87799"]["record"]["gone_since"] = json!(5);
        assert_eq!(argv_in(&gone, "t37r", 87799), None);
        assert_eq!(argv_in(&json!({"terminals": []}), "t37r", 87799), None);
    }
}
