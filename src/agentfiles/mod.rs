//! The files an agent and its sub-agents worked on, from the log the agent
//! itself keeps.
//!
//! Both hosts describe the agent the same way ([`Agent`]: which agent, its
//! folder, its process, the session it reported). Each kind of agent has one
//! row in [`SPECS`]: how its log is found from those facts (`locate`) and how
//! the log is read (`read`). An agent whose log can't be found has none: the
//! picker then falls back to git and the screen, and never to another
//! agent's log. [`rows`] merges what was read with git into the picker's list.

mod agy;
mod claude;
mod codex;
mod pi;
pub(crate) mod rows;
mod scan;

use std::{
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::{daemon::process::ProcessTable, pathkey};

/// What a host knows about an agent terminal or pane.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Agent {
    /// How rows from this agent are marked when it is a sub-agent (`↳name`).
    pub name: String,
    /// Which agent, as the host reports it (`pi`, `claude-code`, `codex`…).
    pub app: Option<String>,
    pub cwd: PathBuf,
    /// Its program's process (the app), for agents that record their session
    /// by process.
    pub pid: Option<u32>,
    /// The session the agent reported itself: herdr's `agent_session` (the
    /// TUI), or its resume command (the app).
    pub reported: Option<Reported>,
    /// Agents it started (`hc run`), each with its own facts.
    pub children: Vec<Agent>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reported {
    Path(PathBuf),
    Id(String),
    /// The command the program told its terminal brings its session back
    /// (OSC 7577): pi's `pi --session <id>`.
    Resume(Vec<String>),
}

/// One file the log says the agent read or changed, with success.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Touch {
    /// As the agent wrote it, until [`mine`] resolves it.
    pub path: String,
    pub op: Op,
    pub at: Option<u64>,
    /// The sub-agent that did it; `None` for the agent itself.
    pub by: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Read,
    Edit,
    Write,
}

/// Where the agent's log is, and how sure that is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Log {
    pub file: PathBuf,
    /// Sub-agents' logs in the same format (Claude Code's sidechains).
    pub subs: Vec<(String, PathBuf)>,
    /// Set when the log is a guess; said in the picker's status line.
    pub note: Option<String>,
}

/// The outcome of looking for a log: found, or not with why when that is
/// worth telling the person.
pub(crate) type Located = Result<Log, Option<String>>;

/// The roots each agent keeps its logs under, and the process table, read
/// once and only for agents that need it.
pub(crate) struct Env {
    pub pi: PathBuf,
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub gemini: PathBuf,
    processes: std::cell::OnceCell<Option<ProcessTable>>,
}

impl Env {
    pub(crate) fn from_os() -> Self {
        let home = crate::home::home_dir().unwrap_or_default();
        let root = |var: &str, default: &str| {
            std::env::var_os(var)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(default))
        };
        Self {
            pi: root("PI_CODING_AGENT_DIR", ".pi/agent"),
            claude: root("CLAUDE_CONFIG_DIR", ".claude"),
            codex: root("CODEX_HOME", ".codex"),
            gemini: home.join(".gemini"),
            processes: std::cell::OnceCell::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn at(home: &Path) -> Self {
        Self {
            pi: home.join(".pi/agent"),
            claude: home.join(".claude"),
            codex: home.join(".codex"),
            gemini: home.join(".gemini"),
            processes: std::cell::OnceCell::new(),
        }
    }

    fn processes(&self) -> Option<&ProcessTable> {
        self.processes
            .get_or_init(|| ProcessTable::load().ok())
            .as_ref()
    }

    /// When `pid` started (the OS's process table, to the second).
    fn started(&self, pid: u32) -> Option<SystemTime> {
        let up = self.processes()?.uptime(pid)?;
        SystemTime::now().checked_sub(Duration::from_secs(up))
    }

    /// `pid` and the processes under it, nearest first.
    fn process_tree(&self, pid: u32) -> Vec<u32> {
        self.processes()
            .map(|table| table.tree(pid))
            .unwrap_or_else(|| vec![pid])
    }
}

/// One kind of agent: the names hosts give it, and its log.
struct Spec {
    names: &'static [&'static str],
    locate: fn(&Agent, &Env) -> Located,
    read: fn(&[u8]) -> Vec<Touch>,
}

const SPECS: &[Spec] = &[
    Spec {
        names: &["pi"],
        locate: pi::locate,
        read: pi::read,
    },
    Spec {
        names: &["claude", "claude-code"],
        locate: claude::locate,
        read: claude::read,
    },
    Spec {
        names: &["codex"],
        locate: codex::locate,
        read: codex::read,
    },
    Spec {
        names: &["agy", "antigravity", "antigravity_cli", "antigravity-cli"],
        locate: agy::locate,
        read: agy::read,
    },
];

fn spec(app: &str) -> Option<&'static Spec> {
    let app = app.to_ascii_lowercase();
    SPECS.iter().find(|spec| spec.names.contains(&app.as_str()))
}

/// What the logs of an agent and its sub-agents say.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Mined {
    /// Paths resolved to the one spelling the picker uses.
    pub touches: Vec<Touch>,
    /// Whether the agent's own log was found. Without it the picker lists the
    /// paths on the agent's screen.
    pub has_log: bool,
    pub note: Option<String>,
    /// The agent's own log, for `pick-file --list`.
    pub log: Option<PathBuf>,
}

/// Find and read the logs of `agent` and its sub-agents. Never fails: a log
/// that can't be read lists nothing.
pub(crate) fn mine(agent: &Agent, env: &Env) -> Mined {
    let mut mined = Mined::default();
    let own = agent.app.as_deref().and_then(spec);
    match own.map(|spec| (spec.locate)(agent, env)) {
        Some(Ok(log)) => {
            mined.has_log = true;
            mined.note = log.note.clone();
            mined.log = Some(log.file.clone());
            mined.touches = read_logs(own.unwrap(), &log, None, &agent.cwd);
        }
        Some(Err(note)) => mined.note = note,
        None => {}
    }
    for child in &agent.children {
        mine_child(child, &child.name, env, &mut mined.touches);
    }
    mined
}

/// A sub-agent's touches, all marked with the name of the agent the person
/// sees (`hc run`'s child), its own sub-agents included.
fn mine_child(agent: &Agent, by: &str, env: &Env, out: &mut Vec<Touch>) {
    if let Some(spec) = agent.app.as_deref().and_then(spec) {
        if let Ok(log) = (spec.locate)(agent, env) {
            out.extend(read_logs(spec, &log, Some(by), &agent.cwd));
        }
    }
    for child in &agent.children {
        mine_child(child, by, env, out);
    }
}

fn read_logs(spec: &Spec, log: &Log, by: Option<&str>, cwd: &Path) -> Vec<Touch> {
    let mut out = Vec::new();
    let own = std::iter::once((by.map(str::to_owned), &log.file));
    let subs = log
        .subs
        .iter()
        .map(|(name, file)| (Some(by.unwrap_or(name).to_owned()), file));
    for (by, file) in own.chain(subs) {
        let Ok(bytes) = std::fs::read(file) else {
            continue;
        };
        out.extend((spec.read)(&bytes).into_iter().map(|touch| Touch {
            path: pathkey::resolve(&touch.path, cwd),
            by: by.clone(),
            ..touch
        }));
    }
    out
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fff]Z` (UTC only) into unix seconds.
pub(crate) fn parse_iso8601_unix(s: &str) -> Option<u64> {
    if s.len() < 20 || !s.ends_with('Z') || s.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let num = |range: std::ops::Range<usize>| s.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hour, minute, second) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 {
        return None;
    }
    unix_from_civil(
        year as i64,
        month as u32,
        day as u32,
        hour * 3600 + minute * 60 + second,
    )
}

/// Seconds since the epoch of a UTC date and time of day.
fn unix_from_civil(y: i64, m: u32, d: u32, seconds: u64) -> Option<u64> {
    // Howard Hinnant's public-domain `days_from_civil`.
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + seconds as i64).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_parse_as_utc() {
        assert_eq!(parse_iso8601_unix("1970-01-01T00:00:00Z"), Some(0));
        // `date -u -r 1784718469` => Wed Jul 22 11:07:49 UTC 2026.
        assert_eq!(
            parse_iso8601_unix("2026-07-22T11:07:49.944Z"),
            Some(1784718469)
        );
        assert_eq!(parse_iso8601_unix("2024-02-29T00:00:00Z"), Some(1709164800));
        assert_eq!(parse_iso8601_unix("2026-07-22 11:07:49Z"), None);
        assert_eq!(parse_iso8601_unix("2026-07-22T11:07:49"), None);
    }

    #[test]
    fn every_name_a_host_gives_an_agent_finds_its_spec() {
        for name in [
            "pi",
            "claude",
            "claude-code",
            "Codex",
            "agy",
            "antigravity_cli",
        ] {
            assert!(spec(name).is_some(), "{name}");
        }
        assert!(spec("opencode").is_none());
    }
}
