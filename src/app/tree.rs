//! The native file tree's backend. The app draws the tree; the tab's nvim does
//! the work, so its buffers and language servers stay in step exactly as with
//! LazyVim's explorer:
//!
//! - `fs <request JSON> --ctx <tab>`: a file operation, run by the tab's nvim
//!   (`lua/herdr-nvim/fs.lua`); prints its JSON result.
//! - `app-find --root <dir> --query <text>`: fuzzy search of a folder with fff.
//! - `app-current --ctx <tab>`: the file the tab's nvim shows, the file that
//!   nvim rewrites whenever that changes (for the tree to watch), and the
//!   tab folder's real path (nvim's names for files in it).
//! - `app-reveal [--toggle]`: from inside the tab's nvim: focus the tree on
//!   the current file (`<leader>E`, `<leader>fe`); with `--toggle` (the tree
//!   key, `<leader>e`), hide the tree instead when it shows, keeping nvim.

use std::{env, time::Duration};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::{config, daemon, pathkey, state};

use super::{cli, raw_tab, sidebar};

const NVIM_WAIT: Duration = Duration::from_secs(10);

/// `herdr-nvim fs '<request>' --ctx <tab>`.
pub fn fs_cmd() -> Result<()> {
    let args: Vec<String> = crate::argv::args().skip(2).collect();
    let request = args
        .first()
        .context("usage: herdr-nvim fs '<request JSON>' --ctx <tab>")?;
    let mut request: Value = serde_json::from_str(request).context("the request is not JSON")?;
    let ctx = sidebar::ctx(&cli::read_ctx(&args)?)?;
    let config = config::load();
    // A first request can start the tab's nvim: in the tab's folder, as the
    // pane does.
    let folder = sidebar::nvim_folder(&ctx);
    // `cd` (the tab's terminal moved): nvim goes to the tab's folder for the
    // ctx's terminal, decided here once, as for a start.
    if request.get("op").and_then(Value::as_str) == Some("cd") {
        request["path"] = json!(pathkey::canonical(&folder));
    }
    let socket = daemon::ensure_daemon(&ctx.tab, &daemon::plugin_root()?, &config, &folder)?;
    let expr = format!(
        "luaeval(\"require('herdr-nvim.fs').run(_A)\", {})",
        daemon::vim_string_literal(&request.to_string())
    );
    let Some(out) = daemon::remote_expr_within(&socket, &expr, &config.sidebar, NVIM_WAIT) else {
        bail!("the tab's nvim did not answer (is it waiting at a prompt?)");
    };
    let result: Value =
        serde_json::from_str(&out).with_context(|| format!("nvim answered {out:?}"))?;
    println!("{result}");
    // `outside`: not done yet, the tree asks the person first (exit 0).
    if let Some(error) = result
        .get("error")
        .and_then(Value::as_str)
        .filter(|_| result.get("outside").is_none())
    {
        bail!("{error}");
    }
    Ok(())
}

/// `herdr-nvim app-find --root <dir> --query <text>`: up to 100 paths relative
/// to `root`, best first.
pub fn find_cmd() -> Result<()> {
    let args: Vec<String> = crate::argv::args().skip(2).collect();
    let root = cli::flag(&args, "--root")?.context("--root is required")?;
    let query = cli::flag(&args, "--query")?.unwrap_or_default();
    let index = crate::fff::FffIndex::open(root, config::load().picker.frecency)
        .context("cannot index that folder")?;
    let prefix = format!("{}/", root.trim_end_matches('/'));
    let hits: Vec<String> = index
        .search(query)
        .into_iter()
        .map(|hit| {
            hit.path
                .strip_prefix(&prefix)
                .unwrap_or(&hit.path)
                .to_owned()
        })
        .collect();
    println!("{}", json!({ "paths": hits }));
    Ok(())
}

/// `herdr-nvim app-current --ctx <tab>`.
pub fn current_cmd() -> Result<()> {
    let args: Vec<String> = crate::argv::args().skip(2).collect();
    let ctx = sidebar::ctx(&cli::read_ctx(&args)?)?;
    let mut watch = state::current_file_path(&ctx.tab);
    if let Some(dir) = watch.parent() {
        // The tree watches this folder before nvim first writes into it,
        // by its real path: the paths a folder watch reports are real
        // (/private/tmp on macOS), and the mods compare them with this one.
        std::fs::create_dir_all(dir)?;
        if let Some(name) = watch.file_name() {
            watch = pathkey::canonical(dir).join(name);
        }
    }
    // The tree works with real paths (/private/tmp on macOS, not /tmp), so
    // one tab's folder is one tree whichever of its panes had the focus.
    // Before the tab's nvim runs: where it will start.
    let real_root = || pathkey::canonical(&sidebar::nvim_folder(&ctx));
    // What the tab's nvim last wrote (`app.lua` `write_state`); an nvim that
    // hasn't written yet is asked, once. A stopped nvim's file is not the
    // tab's: its folder may be one the tab no longer works in.
    let running = daemon::registry::socket_path(&ctx.tab).exists();
    let state: Value = running
        .then(|| std::fs::read_to_string(&watch).ok())
        .flatten()
        .and_then(|text| serde_json::from_str(&text).ok())
        .filter(|state: &Value| state.get("cwd").is_some_and(Value::is_string))
        .or_else(|| {
            if !running {
                return None;
            }
            let config = config::load();
            let socket = daemon::registry::socket_path(&ctx.tab);
            let out = daemon::remote_expr_within(
                &socket,
                "json_encode({'file': expand('%:p'), 'cwd': getcwd()})",
                &config.sidebar,
                Duration::from_secs(2),
            )?;
            serde_json::from_str(&out).ok()
        })
        .unwrap_or_default();
    let real = |key: &str| {
        state
            .get(key)
            .and_then(Value::as_str)
            .filter(|path| !path.is_empty())
            .map(|path| pathkey::canonical(std::path::Path::new(path)))
            .filter(|path| path.exists())
    };
    let file = real("file").filter(|path| path.is_file());
    // The tab's folder for the tree: where the tab's nvim works (`:pwd`), which
    // doesn't move when another pane of the tab is focused or `cd`s.
    let tab_root = real("cwd").unwrap_or_else(real_root);
    println!(
        "{}",
        json!({"file": file, "watch": watch, "tab_root": tab_root})
    );
    Ok(())
}

/// `herdr-nvim app-reveal [--toggle]`, run by the tab's nvim (it knows its
/// tab from `HERDR_TAB_ID`): the controller mod opens the Files panel if
/// needed and gives the tree the keyboard on the current file. With
/// `--toggle`, a tree already showing is hidden instead and nvim stays.
pub fn reveal_cmd() -> Result<()> {
    let args: Vec<String> = crate::argv::args().skip(2).collect();
    let tab = env::var("HERDR_TAB_ID").context("app-reveal runs inside a herdr-nvim nvim")?;
    cli::app_do(&reveal_command(&args, raw_tab(&tab)), &json!({}))?;
    Ok(())
}

/// Pure: the controller mod's command for `app-reveal <args>` in a tab.
pub(crate) fn reveal_command(args: &[String], tab: &str) -> String {
    let verb = if args.iter().any(|a| a == "--toggle") {
        "toggle"
    } else {
        "reveal"
    };
    format!("herdr-nvim.{verb}:{tab}")
}
