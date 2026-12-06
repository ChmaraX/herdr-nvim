//! `Herdr` for the desktop app: panes are herdr-core terminal addresses
//! (`t7`), tabs are `<space>:<tab>` (see `app::tab_id`), and everything is
//! answered by herdr-core (`hc`), so it works whether or not the window is
//! open. The TUI's layout surgery (`herdr::Layout`) has no counterpart: the
//! app splits a whole tab in one command (`app::sidebar`).

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::{
    agentfiles::{Agent, Reported},
    config::Sidebar,
    daemon,
    herdr::{AgentInfo, Herdr, PaneSnapshot, TabInfo},
    host::{HostOps, Opened, Pick},
    maneuver::Ctx,
};

use super::{doc, rpc, tab_id};

#[derive(Default)]
pub struct AppHost;

/// Pure: the facts of terminal `address` from `terminal.list`, with the
/// agents it started (`parent`), theirs too. `resume` gives the command a
/// terminal's program reported (`resume::argv`).
pub(crate) fn agent_in(
    list: &Value,
    address: &str,
    resume: &dyn Fn(&str, u32) -> Option<Vec<String>>,
) -> Option<Agent> {
    let terminals = list.get("terminals")?.as_array()?;
    let facts = terminals
        .iter()
        .find(|t| t.get("address").and_then(Value::as_str) == Some(address))?;
    let pid = facts
        .pointer("/foreground/pid")
        .and_then(Value::as_u64)
        .and_then(|pid| u32::try_from(pid).ok());
    let children = terminals
        .iter()
        .filter(|t| t.get("parent").and_then(Value::as_str) == Some(address))
        .filter(|t| t.get("state").and_then(Value::as_str) == Some("live"))
        .filter_map(|t| agent_in(list, t.get("address")?.as_str()?, resume))
        .collect();
    Some(Agent {
        name: facts
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(address)
            .to_owned(),
        app: facts
            .pointer("/status/app")
            .and_then(Value::as_str)
            .map(str::to_owned),
        cwd: cwd_of(facts)?,
        pid,
        reported: pid
            .and_then(|pid| resume(address, pid))
            .map(Reported::Resume),
        children,
    })
}

/// The Herdr app's side of `host::HostOps`.
pub struct App;

impl HostOps for App {
    fn herdr(&self) -> Box<dyn Herdr> {
        Box::new(AppHost)
    }

    /// The mod passes the focused tab as `--ctx JSON`.
    fn ctx(&self) -> Result<Ctx> {
        let args: Vec<String> = crate::argv::args().skip(2).collect();
        super::sidebar::ctx(&super::cli::read_ctx(&args)?)
    }

    fn show_pick(&self, pick: Pick) -> Result<()> {
        super::commands::show_pick(pick)
    }

    fn ensure_sidebar(&self, ctx: &Ctx) -> Result<Opened> {
        super::sidebar::ensure_open(ctx)
    }

    fn shown_sidebar(&self, ctx: &Ctx) -> Option<String> {
        super::sidebar::find(&ctx.tab).ok().flatten()
    }

    /// An image (or SVG) goes to the controller's swap (sync.js
    /// `startSwap`): rendered in nvim's place, nvim kept running.
    fn preview(&self, ctx: &Ctx, path: &str) -> Result<bool> {
        if !super::sidebar::is_image(path) {
            return Ok(false);
        }
        let command = format!(
            "herdr-nvim.swap:{}:{}",
            super::raw_tab(ctx.tab.as_str()),
            super::sidebar::uri_component(path)
        );
        super::cli::app_do(&command, &json!({}))?;
        Ok(true)
    }

    fn focus(&self, pane: &str) {
        if let Err(error) = super::sidebar::focus(pane) {
            eprintln!("herdr-nvim: could not focus sidebar {pane}: {error:#}");
        }
    }

    fn daemon_env(&self, command: &mut Command, tab: &str, plugin_root: &Path) {
        daemon::app_daemon(command, tab, daemon::runtime_stamp(plugin_root));
    }

    /// The repo the tab works in, as for its pane (`sidebar::nvim_folder`).
    fn nvim_folder(&self, ctx: &Ctx) -> PathBuf {
        super::sidebar::nvim_folder(ctx)
    }

    fn socket_subdir(&self) -> Option<&'static str> {
        Some("app")
    }

    fn sidebar_identity(&self) -> Result<(String, String, PathBuf)> {
        let (tab, pane, cwd) = super::sidebar::identity()?;
        Ok((tab.as_str().to_owned(), pane, cwd))
    }

    fn sidebar_ready(&self, socket: &Path, sidebar: &Sidebar) {
        super::watch::ensure_running();
        if crate::config::load().app.tree == crate::config::TreeMode::Nvim {
            // nvim's own explorer, once this window is attached (UIEnter).
            let _ = daemon::remote_expr_within(
                socket,
                "luaeval(\"require('herdr-nvim.app').explore_on_ui()\")",
                sidebar,
                std::time::Duration::from_secs(2),
            );
        }
        // This process becomes nvim's screen next (exec): its `hc connect`
        // would be left a zombie.
        rpc::disconnect();
    }
}

/// A live terminal's facts (`terminal.get`).
pub(crate) fn terminal(address: &str) -> Result<Value> {
    rpc::call("terminal.get", json!({"terminal": address}))
}

/// Its tab as `<space>:<tab>`, from the labels the app puts on its terminals.
pub(crate) fn tab_of(facts: &Value) -> Option<String> {
    let space = facts.pointer("/labels/herdr.space")?.as_str()?;
    let tab = facts.pointer("/labels/herdr.tab")?.as_str()?;
    Some(tab_id(space, tab))
}

/// Where the program runs now, else where the terminal started.
pub(crate) fn cwd_of(facts: &Value) -> Option<PathBuf> {
    facts
        .pointer("/foreground/cwd")
        .or_else(|| facts.get("cwd"))
        .and_then(Value::as_str)
        .filter(|cwd| !cwd.is_empty())
        .map(PathBuf::from)
}

/// Pure: the agents among `terminal.list`'s terminals. An agent is a terminal
/// whose program reports a status (OSC 7501), as in the app's agents list;
/// only terminals the app shows (labelled with a space and tab) count.
pub(crate) fn agents_in(list: &Value) -> Vec<AgentInfo> {
    list.get("terminals")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|t| t.get("state").and_then(Value::as_str) == Some("live"))
        .filter(|t| t.get("status").is_some_and(Value::is_object))
        .filter_map(|t| {
            Some(AgentInfo {
                pane_id: t.get("address")?.as_str()?.to_owned(),
                tab_id: tab_of(t)?,
                focused: false,
            })
        })
        .collect()
}

pub(crate) fn list_terminals() -> Result<Value> {
    rpc::call("terminal.list", json!({}))
}

impl Herdr for AppHost {
    fn tab_infos(&mut self) -> Result<Vec<TabInfo>> {
        let doc = doc::read()?.context("herdr-core has no Herdr app layout document")?;
        Ok(doc::tab_infos(&doc))
    }

    /// The screen only, whatever `lines` asks: for history herdr-core scrolls
    /// a full-screen program (pi's chat) back and forth while it is idle,
    /// which took 5-6 s per `cmd-o` and moved the agent's view. The agent's
    /// session log is where the older files come from.
    fn read_pane(&mut self, pane: &str, _lines: u32) -> Result<String> {
        let read = rpc::call("terminal.read", json!({"terminal": pane, "lines": 0}))?;
        Ok(read
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }

    fn agents(&mut self, workspace: &str) -> Result<Vec<AgentInfo>> {
        let prefix = format!("{workspace}:");
        Ok(agents_in(&list_terminals()?)
            .into_iter()
            .filter(|agent| agent.tab_id.starts_with(&prefix))
            .collect())
    }

    /// herdr-core serves `hc read` from its own scrollback, so there is no
    /// scroll depth to clamp.
    fn pane_snapshot(&mut self, pane: &str) -> Result<PaneSnapshot> {
        let (list, state) = (list_terminals()?, super::resume::state());
        let agent = agent_in(&list, pane, &|address, pid| {
            super::resume::argv(&state, address, pid)
        })
        .with_context(|| format!("terminal {pane} has no folder"))?;
        Ok(PaneSnapshot {
            agent,
            scroll: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_are_live_reporting_terminals_the_app_shows() {
        // Shapes from herdr-core 0.1.16's terminal.list.
        let list = json!({"terminals": [
            {"address": "t1", "state": "live", "status": null,
             "labels": {"herdr.space": "spA", "herdr.tab": "tbA"}},
            {"address": "t5", "state": "live", "status": {"app": "pi", "state": "idle"},
             "labels": {"herdr.space": "spA", "herdr.tab": "tbB"}},
            {"address": "t6", "state": "live", "status": {"app": "pi", "state": "working"},
             "labels": {}},
            {"address": "t7", "state": "finished", "status": {"app": "pi", "state": "idle"},
             "labels": {"herdr.space": "spA", "herdr.tab": "tbB"}}
        ]});
        assert_eq!(
            agents_in(&list),
            [AgentInfo {
                pane_id: "t5".to_owned(),
                tab_id: "spA:tbB".to_owned(),
                focused: false,
            }]
        );
    }

    /// `terminal.list` as herdr-core 0.1.23 lists an agent, the helper it
    /// started with `hc run` (and the helper's own helper), a finished
    /// helper and another tab's agent.
    #[test]
    fn an_agents_facts_hold_the_agents_it_started() {
        let list = json!({"terminals": [
            {"address": "t1", "state": "live", "name": null, "parent": null, "cwd": "/r",
             "status": {"app": "pi"}, "foreground": {"pid": 11, "cwd": "/r/sub"}},
            {"address": "t2", "state": "live", "name": "helper", "parent": "t1", "cwd": "/r",
             "status": {"app": "claude-code"}, "foreground": {"pid": 22, "cwd": "/r"}},
            {"address": "t3", "state": "live", "name": null, "parent": "t2", "cwd": "/r",
             "status": {"app": "pi"}, "foreground": {"pid": 33, "cwd": "/r"}},
            {"address": "t4", "state": "finished", "name": "done", "parent": "t1", "cwd": "/r"},
            {"address": "t5", "state": "live", "name": null, "parent": null, "cwd": "/r",
             "status": {"app": "pi"}, "foreground": {"pid": 55, "cwd": "/r"}}
        ]});
        let resume = |address: &str, pid: u32| {
            (address == "t1" && pid == 11)
                .then(|| vec!["pi".to_owned(), "--session".to_owned(), "s1".to_owned()])
        };
        let agent = agent_in(&list, "t1", &resume).unwrap();
        assert_eq!(agent.app.as_deref(), Some("pi"));
        assert_eq!(agent.cwd, PathBuf::from("/r/sub"));
        assert_eq!(agent.pid, Some(11));
        assert_eq!(
            agent.reported,
            Some(Reported::Resume(vec![
                "pi".into(),
                "--session".into(),
                "s1".into()
            ]))
        );
        let helpers: Vec<(&str, Option<&str>, usize)> = agent
            .children
            .iter()
            .map(|c| (c.name.as_str(), c.app.as_deref(), c.children.len()))
            .collect();
        assert_eq!(helpers, [("helper", Some("claude-code"), 1)]);
        assert_eq!(
            agent.children[0].children[0].name, "t3",
            "unnamed: its address"
        );
        assert_eq!(agent_in(&list, "t9", &resume), None);
    }

    #[test]
    fn cwd_prefers_the_foreground_program() {
        let facts = json!({"cwd": "/tmp/x", "foreground": {"cwd": "/private/tmp/x/sub"}});
        assert_eq!(cwd_of(&facts), Some(PathBuf::from("/private/tmp/x/sub")));
        assert_eq!(
            cwd_of(&json!({"cwd": "/tmp/x"})),
            Some(PathBuf::from("/tmp/x"))
        );
    }
}
