use std::{
    env, fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{bail, Context, Result};
use serde_json::Value;

use crate::{
    config::SidebarPosition,
    daemon,
    herdr::{CliHerdr, Dir, Edge, Layout, PaneRect},
    layout::plan_rebuild,
    state::{self, Phase, StateFile},
};

pub struct Ctx {
    pub workspace: String,
    pub tab: String,
    pub focused_pane: String,
    /// Where the person is: the focused pane's live folder (each host reads
    /// it: `read_ctx`, `app::sidebar::ctx`). The tab's nvim opens in its repo
    /// (`aim::folder`), never where this process happened to start.
    pub cwd: PathBuf,
}

/// Read the invoking plugin context, resolving `cwd` in priority order:
/// `workspace_cwd` from the context JSON, then `focused_pane_cwd` from the
/// same JSON, then (only if a very old herdr populated neither field) a
/// live `pane get` call via `h` as a last resort.
pub fn read_ctx(h: &mut dyn Layout) -> Result<Ctx> {
    let workspace = env::var("HERDR_WORKSPACE_ID").context("HERDR_WORKSPACE_ID is not set")?;
    let focused_pane = env::var("HERDR_PANE_ID").context("HERDR_PANE_ID is not set")?;
    let plugin_context =
        env::var("HERDR_PLUGIN_CONTEXT_JSON").context("HERDR_PLUGIN_CONTEXT_JSON is not set")?;
    let plugin_context: Value =
        serde_json::from_str(&plugin_context).context("invalid HERDR_PLUGIN_CONTEXT_JSON")?;
    let tab = tab_id(&plugin_context).context("plugin context is missing pane tab_id")?;

    let cwd = match cwd_from_context(&plugin_context) {
        Some(cwd) => cwd,
        None => h.pane_cwd(&focused_pane)?,
    };

    Ok(Ctx {
        workspace,
        tab: tab.to_owned(),
        focused_pane,
        cwd,
    })
}

fn tab_id(context: &Value) -> Option<&str> {
    context
        .get("tab_id")
        .and_then(Value::as_str)
        .or_else(|| context.pointer("/pane/tab_id").and_then(Value::as_str))
        .or_else(|| {
            context
                .pointer("/focused_pane/tab_id")
                .and_then(Value::as_str)
        })
}

/// Pure: extract the workspace's cwd from the plugin invocation context
/// JSON -- prefer the top-level `workspace_cwd` string field, fall back to
/// `focused_pane_cwd` (both per herdr's PluginInvocationContext schema).
/// `None` if neither is present (a very old herdr) -- `read_ctx` falls back
/// to a live `pane get` call in that case.
fn cwd_from_context(context: &Value) -> Option<PathBuf> {
    context
        .get("workspace_cwd")
        .and_then(Value::as_str)
        .or_else(|| context.get("focused_pane_cwd").and_then(Value::as_str))
        .map(PathBuf::from)
}

pub fn toggle(h: &mut dyn Layout, ctx: &Ctx) -> Result<()> {
    // Opportunistic, best-effort gc: reap stale per-tab daemons left behind by
    // closed tabs. Non-fatal -- a gc failure must never block a toggle.
    let config = crate::config::load();
    let _ = daemon::registry::gc(h, &config.sidebar);

    // Only a fully-Open sidebar is eligible for the fast close-and-return
    // path. A sidebar_pane recorded while phase is still Evacuating is a
    // mid-open checkpoint (see `open()`): closing it here and removing state
    // directly would strand any still-parked panes and destroy the recovery
    // info recover() needs to put them back. Evacuating state always falls
    // through to recover() below instead, which already knows how to close
    // an orphaned sidebar AND replay parked moves.
    if let Some(sidebar) = live_open_sidebar(h, &ctx.tab)? {
        // Remember the size the user left it at, for the next open in any
        // tab. Best-effort: a failed measure must not keep it from closing.
        if let Some(share) = h
            .pane_rects(&ctx.tab)
            .ok()
            .and_then(|rects| sidebar_share(&rects, &sidebar))
        {
            let _ = state::save_sidebar_size(share);
        }
        h.close_pane(&sidebar)?;
        state::remove(&ctx.tab)?;
        return Ok(());
    }

    // herdr refuses pane moves into or out of a zoomed tab, and both
    // recover() and open() move panes. Opening the sidebar ends the zoom
    // anyway (the split shows every pane), so end it first, before the layout
    // is read. Closing the sidebar does not zoom the tab again. Best-effort:
    // on an unzoomed tab it changes nothing, and if it fails (a herdr without
    // `pane zoom --off`) on a zoomed one, the first refused move fails the
    // toggle with herdr's reason instead.
    let _ = h.unzoom_tab(&ctx.tab);
    recover(h, &ctx.tab)?;
    open(h, ctx, config.sidebar.position)
}

/// The pane id of `tab`'s sidebar if state records it as fully Open and its
/// pane is still alive; `None` otherwise (no state, a dead sidebar, or a
/// mid-open Evacuating checkpoint). Shared by `toggle`'s fast close-and-return
/// path and `ensure_open`'s idempotent open check.
pub(crate) fn live_open_sidebar(h: &mut dyn Layout, tab: &str) -> Result<Option<String>> {
    let Some(existing) = state::load(tab)? else {
        return Ok(None);
    };
    if !matches!(existing.phase, Phase::Open) {
        return Ok(None);
    }
    let Some(sidebar) = existing.sidebar_pane else {
        return Ok(None);
    };
    if h.pane_alive(&sidebar)? {
        Ok(Some(sidebar))
    } else {
        Ok(None)
    }
}

/// Idempotently ensure a sidebar is open in `ctx.tab`, returning its pane id.
///
/// If state already records a live sidebar for this tab, it is already open —
/// return it untouched (calling `toggle` here would *close* it). Otherwise (no
/// state, a dead sidebar, or a mid-open checkpoint) delegate to `toggle`,
/// which follows its own open/recover semantics and leaves a fresh sidebar in
/// `ctx.tab`.
pub(crate) fn ensure_open(h: &mut dyn Layout, ctx: &Ctx) -> Result<String> {
    if let Some(sidebar) = live_open_sidebar(h, &ctx.tab)? {
        return Ok(sidebar);
    }
    toggle(h, ctx)?;
    let opened = state::load(&ctx.tab)?
        .context("sidebar state missing after opening")?
        .sidebar_pane
        .context("sidebar pane id missing after opening")?;
    Ok(opened)
}

fn open(h: &mut dyn Layout, ctx: &Ctx, position: SidebarPosition) -> Result<()> {
    // Best-effort: clear out ready markers abandoned by earlier opens (see
    // `sweep_stale_markers`) before this open adds its own.
    state::sweep_stale_markers();

    let rects = h.pane_rects(&ctx.tab)?;
    let plan = plan_rebuild(&rects)?;
    let mut state_file = StateFile {
        phase: Phase::Open,
        workspace: ctx.workspace.clone(),
        tab: ctx.tab.clone(),
        anchor: plan.anchor.clone(),
        parking_tab: None,
        parked: vec![],
        plan_steps: plan.steps.clone(),
        sidebar_pane: None,
    };

    let mut parking = if rects.len() > 1 {
        let (parking_tab, placeholder) = h.create_tab(&ctx.workspace)?;
        state_file.phase = Phase::Evacuating;
        state_file.parking_tab = Some(parking_tab.clone());
        state_file.parked = rects
            .iter()
            .filter(|rect| rect.pane_id != plan.anchor)
            .map(|rect| rect.pane_id.clone())
            .collect();
        state::save(&state_file)?;

        for pane in &state_file.parked {
            h.move_pane(pane, &parking_tab, Dir::Right, None, None, false)?;
        }
        Some((parking_tab, placeholder))
    } else {
        None
    };

    // herdr only supports creating splits to the right or down. For a left
    // or top sidebar, create the inverse split and then move the original
    // anchor to the other side of the new sidebar.
    let split_dir = match position {
        SidebarPosition::Left | SidebarPosition::Right => Dir::Right,
        SidebarPosition::Top | SidebarPosition::Bottom => Dir::Down,
    };
    // `plugin pane open` takes no ratio, so the sidebar opens at herdr's
    // default split (~50%); `restore_size` below gives it its remembered size.
    //
    // `sidebar_cmd` execs `nvim --remote-ui` as soon as its pane opens and
    // reads its UI size from the pty at attach time, but the layout moves
    // below still have to run after the pane exists. `ready_marker` is a
    // nonced marker file `sidebar_cmd` polls for (with a timeout fallback),
    // touched below once every move is done.
    // The pid is folded into the low bits so a clock error (`unwrap_or_default`
    // collapsing the nanos to 0) still can't collide between two opens
    // racing on the same tab.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let nonce = (nanos << 32) | u128::from(std::process::id());
    let ready_marker = state::ready_marker_path(&ctx.tab, nonce);
    let sidebar = h.open_sidebar_pane(&plan.anchor, split_dir, &ctx.cwd, true, &ready_marker)?;
    state_file.sidebar_pane = Some(sidebar.clone());
    state::save(&state_file)?;

    if matches!(position, SidebarPosition::Left | SidebarPosition::Top) {
        // Moving a pane relative to a sibling in the same tab does not reorder
        // them. Round-trip the original anchor through a temporary tab, then
        // place it right/below the sidebar so the sidebar becomes left/top.
        if parking.is_none() {
            let (parking_tab, placeholder) = h.create_tab(&ctx.workspace)?;
            parking = Some((parking_tab, placeholder));
        }
        let Some((parking_tab, _)) = parking.as_ref() else {
            unreachable!("inverse positions always create a parking tab")
        };
        h.move_pane(&plan.anchor, parking_tab, Dir::Right, None, None, false)?;
        let dir = match position {
            SidebarPosition::Left => Dir::Right,
            SidebarPosition::Top => Dir::Down,
            SidebarPosition::Right | SidebarPosition::Bottom => unreachable!(),
        };
        h.move_pane(
            &plan.anchor,
            &ctx.tab,
            dir,
            Some(&sidebar),
            Some(0.5),
            false,
        )?;
    }

    for step in &plan.steps {
        h.move_pane(
            &step.pane,
            &ctx.tab,
            step.dir,
            Some(&step.target),
            Some(step.ratio),
            false,
        )?;
    }
    if let Some((_, placeholder)) = parking {
        h.close_pane(&placeholder)?;
    }
    // Give the sidebar the size it had when it was last closed, now that the
    // layout is final and before nvim attaches (the ready marker below), so
    // nvim draws at that size from its first frame. Best-effort, like the
    // resync: a sidebar at herdr's default size is still a good sidebar.
    if let Some(share) = state::load_sidebar_size() {
        let _ = restore_size(h, &ctx.tab, &sidebar, position, share);
    }
    // Every branch must end with an explicit winsize resync (see
    // `Herdr::sync_pane_sizes`): on a single-pane tab with a Right/Bottom
    // sidebar, `open_sidebar_pane` is the only layout-touching call, so
    // nothing else would push a winsize. Best-effort: panes are already in
    // their final position, so failing here must not abort before
    // `Phase::Open` is recorded and strand a good sidebar in `recover()`.
    let _ = h.sync_pane_sizes(&sidebar);
    // Signal `sidebar_cmd`'s poll. Must come after every geometry-affecting
    // step, including the placeholder close above, or the sidebar could
    // attach before the layout is final. Best-effort: this is an advisory
    // signal with a timeout fallback on the consumer side, so it must not
    // abort the maneuver with the panes already moved and the placeholder
    // never closed.
    let _ = fs::write(&ready_marker, b"");

    state_file.phase = Phase::Open;
    state_file.parking_tab = None;
    state_file.parked.clear();
    state_file.sidebar_pane = Some(sidebar);
    state::save(&state_file)
}

/// Pure: the sidebar's share of the tab across its split: its width when it
/// runs the tab's full height (left/right), its height when it runs the full
/// width (top/bottom). Measured on the sidebar's own geometry, not the
/// configured position, which may have changed since it opened. `None` if
/// `sidebar` is not among `rects`, or spans both or neither (alone in the
/// tab, or not a sidebar any more): no size worth remembering.
fn sidebar_share(rects: &[PaneRect], sidebar: &str) -> Option<f64> {
    let pane = rects.iter().find(|rect| rect.pane_id == sidebar)?;
    let width = rects.iter().map(|rect| rect.x + rect.w).max()?;
    let height = rects.iter().map(|rect| rect.y + rect.h).max()?;
    let full_height = pane.y == 0 && pane.h == height;
    let full_width = pane.x == 0 && pane.w == width;
    match (full_height, full_width) {
        (true, false) => Some(f64::from(pane.w) / f64::from(width)),
        (false, true) => Some(f64::from(pane.h) / f64::from(height)),
        _ => None,
    }
}

/// Resize the freshly opened `sidebar` to `share` of the tab. The sidebar is
/// a child of the tab's root split (it was split off the lone anchor, and
/// every other pane is rebuilt inside the anchor's side), so `pane resize`'s
/// amount, a fraction of that split, is a fraction of the whole tab.
fn restore_size(
    h: &mut dyn Layout,
    tab: &str,
    sidebar: &str,
    position: SidebarPosition,
    share: f64,
) -> Result<()> {
    let Some(current) = sidebar_share(&h.pane_rects(tab)?, sidebar) else {
        return Ok(());
    };
    let delta = share - current;
    // Under a cell either way is noise from rounding the split to cells.
    if delta.abs() < 0.01 {
        return Ok(());
    }
    // The edges the sidebar's inner border moves toward to grow or shrink it.
    let (grow, shrink) = match position {
        SidebarPosition::Right => (Edge::Left, Edge::Right),
        SidebarPosition::Left => (Edge::Right, Edge::Left),
        SidebarPosition::Bottom => (Edge::Up, Edge::Down),
        SidebarPosition::Top => (Edge::Down, Edge::Up),
    };
    let edge = if delta > 0.0 { grow } else { shrink };
    h.resize_pane(sidebar, edge, delta.abs())
}

pub fn recover(h: &mut dyn Layout, tab: &str) -> Result<()> {
    let Some(mut state_file) = state::load(tab)? else {
        return Ok(());
    };
    if !matches!(state_file.phase, Phase::Evacuating) {
        return Ok(());
    }

    if let Some(sidebar) = state_file.sidebar_pane.as_deref() {
        if h.pane_alive(sidebar)? {
            h.close_pane(sidebar)?;
        }
    }

    for step in &state_file.plan_steps {
        if !state_file.parked.iter().any(|pane| pane == &step.pane) {
            continue;
        }
        h.move_pane(
            &step.pane,
            &state_file.tab,
            step.dir,
            Some(&step.target),
            Some(step.ratio),
            false,
        )?;
        state_file.parked.retain(|pane| pane != &step.pane);
        state::save(&state_file)?;
    }

    if let Some(pane) = state_file.parked.first() {
        bail!("recovery state contains parked pane {pane} without a rebuild step");
    }
    state::remove(tab)
}

/// `prefix+e`: the tab's nvim opens where the person is (`aim.rs`): the
/// repo of the focused pane's folder, a running nvim aimed there.
pub fn toggle_cmd() -> Result<()> {
    let mut herdr = CliHerdr;
    let mut ctx = read_ctx(&mut herdr)?;
    if live_open_sidebar(&mut herdr, &ctx.tab)?.is_none() {
        crate::aim::reaim(&ctx.tab, &ctx.cwd);
    }
    ctx.cwd = crate::aim::folder(&ctx.cwd);
    toggle(&mut herdr, &ctx)
}

#[cfg(test)]
mod tests {
    use std::{collections::VecDeque, env, path::PathBuf, sync::MutexGuard};

    use super::*;
    use crate::{
        herdr::{MockHerdr, PaneRect},
        layout::MoveStep,
        state::{self, Phase, StateFile},
        test_support::TestEnv,
    };

    fn ctx() -> Ctx {
        Ctx {
            workspace: "wT".into(),
            tab: "wT:t1".into(),
            focused_pane: "wT:p1".into(),
            cwd: PathBuf::from("/repo"),
        }
    }

    fn rect(pane_id: &str, x: u32, y: u32, w: u32, h: u32) -> PaneRect {
        PaneRect {
            pane_id: pane_id.into(),
            x,
            y,
            w,
            h,
        }
    }

    fn three_pane_rects() -> Vec<PaneRect> {
        vec![
            rect("wT:p1", 0, 0, 40, 100),
            rect("wT:p2", 40, 0, 60, 30),
            rect("wT:p3", 40, 30, 60, 70),
        ]
    }

    // The opportunistic gc(h) at the start of toggle() calls h.tab_infos() only
    // if the (isolated, per-test) runtime dir has registered daemons; TestEnv
    // points HERDR_NVIM_RUNTIME_DIR at a directory that is never created, so gc
    // is normally a no-op. Scripting a response here anyway is defensive: it
    // keeps these tests correct even if that gc short-circuit ever changes.
    fn mock_3pane() -> MockHerdr {
        MockHerdr {
            pane_rects_results: VecDeque::from([Ok(three_pane_rects())]),
            create_tab_results: VecDeque::from([Ok(("wT:t9".into(), "wT:p90".into()))]),
            split_pane_results: VecDeque::from([Ok("wT:p99".into())]),
            tab_infos_results: VecDeque::from([Ok(vec![])]),
            ..Default::default()
        }
    }

    fn mock_1pane() -> MockHerdr {
        MockHerdr {
            pane_rects_results: VecDeque::from([Ok(vec![rect("wT:p1", 0, 0, 100, 100)])]),
            split_pane_results: VecDeque::from([Ok("wT:p99".into())]),
            tab_infos_results: VecDeque::from([Ok(vec![])]),
            ..Default::default()
        }
    }

    fn mock_with_alive_sidebar() -> MockHerdr {
        MockHerdr {
            pane_alive_results: VecDeque::from([Ok(true)]),
            tab_infos_results: VecDeque::from([Ok(vec![])]),
            ..Default::default()
        }
    }

    /// Replaces the marker path segment in mocked `open_sidebar` ops with a
    /// fixed placeholder, since the nonce is time-seeded and unpredictable.
    fn normalize_marker(ops: &[String]) -> Vec<String> {
        ops.iter()
            .map(|op| match (op.find("marker:"), op.find(" focus:")) {
                (Some(start), Some(end)) if start < end => {
                    format!("{}marker:<M>{}", &op[..start], &op[end..])
                }
                _ => op.clone(),
            })
            .collect()
    }

    fn open_state() -> StateFile {
        StateFile {
            phase: Phase::Open,
            workspace: "wT".into(),
            tab: "wT:t1".into(),
            anchor: "wT:p1".into(),
            parking_tab: None,
            parked: vec![],
            plan_steps: vec![],
            sidebar_pane: Some("wT:p99".into()),
        }
    }

    fn evacuating_state() -> StateFile {
        StateFile {
            phase: Phase::Evacuating,
            workspace: "wT".into(),
            tab: "wT:t1".into(),
            anchor: "wT:p1".into(),
            parking_tab: Some("wT:t9".into()),
            parked: vec!["wT:p2".into(), "wT:p3".into()],
            plan_steps: vec![
                MoveStep {
                    pane: "wT:p2".into(),
                    dir: Dir::Right,
                    target: "wT:p1".into(),
                    ratio: 0.4,
                },
                MoveStep {
                    pane: "wT:p3".into(),
                    dir: Dir::Down,
                    target: "wT:p2".into(),
                    ratio: 0.3,
                },
            ],
            sidebar_pane: None,
        }
    }

    fn with_state_dir(test: impl FnOnce()) {
        let _env = TestEnv::new();
        test();
    }

    #[test]
    fn open_on_multi_pane_tab_emits_validated_sequence() {
        with_state_dir(|| {
            let mut h = mock_3pane();
            open(&mut h, &ctx(), SidebarPosition::Right).unwrap();
            assert_eq!(
                normalize_marker(&h.ops),
                vec![
                    "rects wT:t1",
                    "create_tab wT",
                    "move wT:p2 -> tab:wT:t9 dir:Right target:- ratio:- focus:false",
                    "move wT:p3 -> tab:wT:t9 dir:Right target:- ratio:- focus:false",
                    "open_sidebar wT:p1 dir:Right cwd:/repo marker:<M> focus:true",
                    "move wT:p2 -> tab:wT:t1 dir:Right target:wT:p1 ratio:0.4 focus:false",
                    "move wT:p3 -> tab:wT:t1 dir:Down target:wT:p2 ratio:0.3 focus:false",
                    "close wT:p90",
                    "marker_exists_at_close:false",
                    "sync_sizes wT:p99",
                    "marker_exists_at_sync:false",
                ]
            );
            let state = state::load("wT:t1").unwrap().unwrap();
            assert!(matches!(state.phase, Phase::Open));
            assert!(state.parked.is_empty());
            assert_eq!(state.sidebar_pane.as_deref(), Some("wT:p99"));
        });
    }

    #[test]
    fn open_writes_ready_marker_only_after_placeholder_close() {
        with_state_dir(|| {
            let mut h = mock_3pane();
            open(&mut h, &ctx(), SidebarPosition::Right).unwrap();

            // `close_pane` records this synthetic op itself (see MockHerdr) by
            // checking on-disk marker existence at the moment it's called.
            let close = h
                .ops
                .iter()
                .position(|op| op == "close wT:p90")
                .expect("placeholder must be closed");
            assert_eq!(
                h.ops.get(close + 1).map(String::as_str),
                Some("marker_exists_at_close:false"),
                "marker must not exist yet when the placeholder closes: {:?}",
                h.ops
            );

            // The marker must exist by the time open() returns (nothing in
            // this test consumes it).
            let marker = h
                .ops
                .iter()
                .find_map(|op| op.strip_prefix("open_sidebar wT:p1 dir:Right cwd:/repo marker:"))
                .and_then(|rest| rest.split(' ').next())
                .expect("open_sidebar op must record the marker path");
            assert!(
                PathBuf::from(marker).exists(),
                "ready marker must exist once open() has settled the layout"
            );
        });
    }

    #[test]
    fn open_on_single_pane_tab_skips_evacuation() {
        with_state_dir(|| {
            let mut h = mock_1pane();
            open(&mut h, &ctx(), SidebarPosition::Right).unwrap();
            assert!(h.ops.iter().all(|op| !op.starts_with("create_tab")));
            assert!(h
                .ops
                .iter()
                .any(|op| op.starts_with("open_sidebar wT:p1") && op.ends_with("focus:true")));
        });
    }

    /// Every branch of `open` must end with an explicit winsize resync before
    /// the ready marker, since a single-pane tab with a Right/Bottom sidebar
    /// has no other layout-touching call to push one.
    #[test]
    fn open_syncs_pane_sizes_on_every_branch_before_the_ready_marker() {
        for position in [
            SidebarPosition::Left,
            SidebarPosition::Right,
            SidebarPosition::Top,
            SidebarPosition::Bottom,
        ] {
            for panes in ["1pane", "3pane"] {
                with_state_dir(|| {
                    let mut h = if panes == "1pane" {
                        mock_1pane()
                    } else {
                        mock_3pane()
                    };
                    // Left/Top round-trip the anchor through a parking tab, so
                    // the single-pane mock needs one scripted `create_tab`.
                    if panes == "1pane"
                        && matches!(position, SidebarPosition::Left | SidebarPosition::Top)
                    {
                        h.create_tab_results
                            .push_back(Ok(("wT:t9".into(), "wT:p90".into())));
                    }
                    open(&mut h, &ctx(), position).unwrap();

                    // The resync happens, on the sidebar pane, exactly once.
                    let sync = h
                        .ops
                        .iter()
                        .position(|op| op == "sync_sizes wT:p99")
                        .unwrap_or_else(|| {
                            panic!("{position:?}/{panes}: no winsize resync: {:?}", h.ops)
                        });
                    assert_eq!(
                        h.ops
                            .iter()
                            .filter(|op| op.starts_with("sync_sizes"))
                            .count(),
                        1,
                        "{position:?}/{panes}: {:?}",
                        h.ops
                    );

                    // It is the LAST layout-affecting op...
                    assert_eq!(
                        sync + 2,
                        h.ops.len(),
                        "{position:?}/{panes}: resync must be the final op: {:?}",
                        h.ops
                    );
                    // ...and the marker is not on disk yet when it runs, so
                    // the sidebar cannot attach to the un-resized pty.
                    assert_eq!(
                        h.ops.get(sync + 1).map(String::as_str),
                        Some("marker_exists_at_sync:false"),
                        "{position:?}/{panes}: {:?}",
                        h.ops
                    );
                });
            }
        }
    }

    #[test]
    fn sidebar_position_controls_split_direction() {
        with_state_dir(|| {
            let cases = [
                (
                    SidebarPosition::Left,
                    "open_sidebar wT:p1 dir:Right cwd:/repo",
                    Some("move wT:p1 -> tab:wT:t1 dir:Right target:wT:p99 ratio:0.5 focus:false"),
                ),
                (
                    SidebarPosition::Right,
                    "open_sidebar wT:p1 dir:Right cwd:/repo",
                    None,
                ),
                (
                    SidebarPosition::Top,
                    "open_sidebar wT:p1 dir:Down cwd:/repo",
                    Some("move wT:p1 -> tab:wT:t1 dir:Down target:wT:p99 ratio:0.5 focus:false"),
                ),
                (
                    SidebarPosition::Bottom,
                    "open_sidebar wT:p1 dir:Down cwd:/repo",
                    None,
                ),
            ];

            for (position, split, reposition) in cases {
                let mut h = mock_1pane();
                if matches!(position, SidebarPosition::Left | SidebarPosition::Top) {
                    h.create_tab_results
                        .push_back(Ok(("wT:t9".into(), "wT:p90".into())));
                }
                open(&mut h, &ctx(), position).unwrap();
                assert!(
                    h.ops
                        .iter()
                        .any(|op| op.starts_with(split) && op.ends_with("focus:true")),
                    "{position:?}: {:?}",
                    h.ops
                );
                if let Some(reposition) = reposition {
                    let parked = h
                        .ops
                        .iter()
                        .position(|op| {
                            op == "move wT:p1 -> tab:wT:t9 dir:Right target:- ratio:- focus:false"
                        })
                        .expect("inverse position must park the anchor first");
                    let restored = h
                        .ops
                        .iter()
                        .position(|op| op == reposition)
                        .expect("inverse position must restore the anchor beside the sidebar");
                    assert!(parked < restored, "{position:?}: {:?}", h.ops);
                } else {
                    assert!(
                        h.ops.iter().all(|op| !op.starts_with("create_tab")),
                        "{position:?}: {:?}",
                        h.ops
                    );
                }
            }
        });
    }

    #[test]
    fn toggle_with_live_sidebar_closes_it() {
        with_state_dir(|| {
            state::save(&open_state()).unwrap();
            let mut h = mock_with_alive_sidebar();
            toggle(&mut h, &ctx()).unwrap();
            assert_eq!(h.ops, vec!["alive wT:p99", "rects wT:t1", "close wT:p99"]);
            assert!(state::load("wT:t1").unwrap().is_none());
        });
    }

    /// A sidebar that does not sit beside the tab when it closes has no size
    /// worth keeping: alone in the tab, or nested. Its axis comes from where
    /// it is, not from a position changed since. (A zoomed tab is no special
    /// case: herdr 0.9 reports its panes at their unzoomed rects.)
    #[test]
    fn only_a_sidebar_beside_the_tab_is_measured() {
        let right = [rect("wT:p1", 0, 0, 70, 40), rect("wT:p99", 70, 0, 30, 40)];
        assert_eq!(sidebar_share(&right, "wT:p99"), Some(0.3));
        let bottom = [rect("wT:p1", 0, 0, 100, 30), rect("wT:p99", 0, 30, 100, 10)];
        assert_eq!(sidebar_share(&bottom, "wT:p99"), Some(0.25));
        assert_eq!(
            sidebar_share(&[rect("wT:p99", 0, 0, 100, 40)], "wT:p99"),
            None
        );
        let nested = [
            rect("wT:p1", 0, 0, 50, 40),
            rect("wT:p2", 50, 0, 50, 20),
            rect("wT:p99", 50, 20, 50, 20),
        ];
        assert_eq!(sidebar_share(&nested, "wT:p99"), None);
    }

    /// The size the user left the sidebar at survives the close and is put
    /// back on the next open, for every position, and stays in bounds.
    #[test]
    fn sidebar_reopens_at_the_size_it_was_closed_at() {
        let cases = [
            // (position, sidebar rect when closed, expected resize on reopen)
            (
                SidebarPosition::Right,
                rect("wT:p99", 70, 0, 30, 100),
                "resize wT:p99 Right amount:0.200",
            ),
            (
                SidebarPosition::Left,
                rect("wT:p99", 0, 0, 70, 100),
                "resize wT:p99 Right amount:0.200",
            ),
            (
                SidebarPosition::Bottom,
                rect("wT:p99", 0, 75, 100, 25),
                "resize wT:p99 Down amount:0.250",
            ),
            (
                SidebarPosition::Top,
                rect("wT:p99", 0, 0, 100, 2),
                "resize wT:p99 Up amount:0.400",
            ),
        ];
        for (position, closed, resize) in cases {
            with_state_dir(|| {
                // Close: the tab is the anchor plus the resized sidebar.
                let (ax, ay, aw, ah) = match position {
                    SidebarPosition::Right => (0, 0, 70, 100),
                    SidebarPosition::Left => (70, 0, 30, 100),
                    SidebarPosition::Bottom => (0, 0, 100, 75),
                    SidebarPosition::Top => (0, 2, 100, 98),
                };
                let sidebar = closed.clone();
                let measured =
                    sidebar_share(&[rect("wT:p1", ax, ay, aw, ah), sidebar], "wT:p99").unwrap();
                state::save_sidebar_size(measured).unwrap();

                // Reopen on a single-pane tab: herdr opens it at half.
                let half = match position {
                    SidebarPosition::Right => rect("wT:p99", 50, 0, 50, 100),
                    SidebarPosition::Left => rect("wT:p99", 0, 0, 50, 100),
                    SidebarPosition::Bottom => rect("wT:p99", 0, 50, 100, 50),
                    SidebarPosition::Top => rect("wT:p99", 0, 0, 100, 50),
                };
                let mut h = mock_1pane();
                h.pane_rects_results
                    .push_back(Ok(vec![rect("wT:p1", 0, 0, 100, 100), half]));
                if matches!(position, SidebarPosition::Left | SidebarPosition::Top) {
                    h.create_tab_results
                        .push_back(Ok(("wT:t9".into(), "wT:p90".into())));
                }
                open(&mut h, &ctx(), position).unwrap();
                let at = h
                    .ops
                    .iter()
                    .position(|op| op.starts_with("resize"))
                    .unwrap_or_else(|| panic!("{position:?}: no resize on reopen: {:?}", h.ops));
                assert_eq!(h.ops[at], resize, "{position:?}");
                let sync = h
                    .ops
                    .iter()
                    .position(|op| op == "sync_sizes wT:p99")
                    .unwrap();
                assert!(
                    at < sync,
                    "{position:?}: resize must precede the resync: {:?}",
                    h.ops
                );
            });
        }
    }

    #[test]
    fn toggle_falls_through_to_recover_for_evacuating_checkpoint_with_alive_sidebar() {
        // Regression test: a mid-open crash can leave phase=Evacuating with
        // sidebar_pane already recorded (checkpointed right after split_pane).
        // toggle() must NOT take the fast Open-only close-and-return path here
        // -- it must fall through to recover(), which closes the orphaned
        // sidebar, replays the still-parked moves, and only then lets the
        // normal open() path create one fresh sidebar. Losing this gate would
        // strand p2/p3 on the parking tab and destroy the recovery state.
        with_state_dir(|| {
            let mut checkpoint = evacuating_state();
            checkpoint.sidebar_pane = Some("wT:p99".into());
            state::save(&checkpoint).unwrap();

            let mut h = mock_3pane();
            h.pane_alive_results.push_back(Ok(true));

            toggle(&mut h, &ctx()).unwrap();

            assert_eq!(h.ops[0], "unzoom wT:t1");
            assert_eq!(h.ops[1], "alive wT:p99");
            assert_eq!(h.ops[2], "close wT:p99");
            assert!(
                h.ops[3..].iter().any(|op| op
                    == "move wT:p2 -> tab:wT:t1 dir:Right target:wT:p1 ratio:0.4 focus:false"),
                "parked pane p2 must be replayed back by recover(), not stranded: {:?}",
                h.ops
            );
            assert!(
                h.ops[3..].iter().any(|op| op
                    == "move wT:p3 -> tab:wT:t1 dir:Down target:wT:p2 ratio:0.3 focus:false"),
                "parked pane p3 must be replayed back by recover(), not stranded: {:?}",
                h.ops
            );
            assert!(
                h.ops.iter().any(|op| op == "create_tab wT"),
                "toggle must fall through to a fresh open() after recovery: {:?}",
                h.ops
            );

            let state = state::load("wT:t1").unwrap().unwrap();
            assert!(matches!(state.phase, Phase::Open));
            assert!(state.parked.is_empty());
            assert_eq!(state.sidebar_pane.as_deref(), Some("wT:p99"));
        });
    }

    #[test]
    fn stale_state_dead_sidebar_reopens() {
        with_state_dir(|| {
            state::save(&open_state()).unwrap();
            let mut h = mock_3pane();
            h.pane_alive_results.push_front(Ok(false));
            toggle(&mut h, &ctx()).unwrap();
            assert_eq!(h.ops[0], "alive wT:p99");
            assert!(h.ops.iter().any(|op| op == "create_tab wT"));
            let state = state::load("wT:t1").unwrap().unwrap();
            assert!(matches!(state.phase, Phase::Open));
            assert_eq!(state.sidebar_pane.as_deref(), Some("wT:p99"));
        });
    }

    #[test]
    fn recover_moves_parked_panes_back() {
        with_state_dir(|| {
            state::save(&evacuating_state()).unwrap();
            let mut h = MockHerdr::default();
            recover(&mut h, "wT:t1").unwrap();
            assert_eq!(
                h.ops,
                vec![
                    "move wT:p2 -> tab:wT:t1 dir:Right target:wT:p1 ratio:0.4 focus:false",
                    "move wT:p3 -> tab:wT:t1 dir:Down target:wT:p2 ratio:0.3 focus:false",
                ]
            );
            assert!(state::load("wT:t1").unwrap().is_none());
        });
    }

    #[test]
    fn recover_closes_orphaned_sidebar_before_replaying_moves() {
        with_state_dir(|| {
            let mut saved_state = evacuating_state();
            saved_state.sidebar_pane = Some("wT:p99".into());
            state::save(&saved_state).unwrap();
            let mut h = MockHerdr {
                pane_alive_results: VecDeque::from([Ok(true)]),
                ..Default::default()
            };

            recover(&mut h, "wT:t1").unwrap();

            assert_eq!(
                h.ops,
                vec![
                    "alive wT:p99",
                    "close wT:p99",
                    "move wT:p2 -> tab:wT:t1 dir:Right target:wT:p1 ratio:0.4 focus:false",
                    "move wT:p3 -> tab:wT:t1 dir:Down target:wT:p2 ratio:0.3 focus:false",
                ]
            );
            assert!(state::load("wT:t1").unwrap().is_none());
        });
    }

    #[test]
    fn recover_skips_closing_dead_orphaned_sidebar() {
        with_state_dir(|| {
            let mut saved_state = evacuating_state();
            saved_state.sidebar_pane = Some("wT:p99".into());
            state::save(&saved_state).unwrap();
            let mut h = MockHerdr {
                pane_alive_results: VecDeque::from([Ok(false)]),
                ..Default::default()
            };

            recover(&mut h, "wT:t1").unwrap();

            assert_eq!(
                h.ops,
                vec![
                    "alive wT:p99",
                    "move wT:p2 -> tab:wT:t1 dir:Right target:wT:p1 ratio:0.4 focus:false",
                    "move wT:p3 -> tab:wT:t1 dir:Down target:wT:p2 ratio:0.3 focus:false",
                ]
            );
            assert!(state::load("wT:t1").unwrap().is_none());
        });
    }

    struct CtxEnvGuard {
        _lock: MutexGuard<'static, ()>,
        saved: Vec<(&'static str, Option<std::ffi::OsString>)>,
    }

    static CTX_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    const CTX_ENV_VARS: [&str; 3] = [
        "HERDR_WORKSPACE_ID",
        "HERDR_PANE_ID",
        "HERDR_PLUGIN_CONTEXT_JSON",
    ];

    impl CtxEnvGuard {
        fn new() -> Self {
            let lock = CTX_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let saved = CTX_ENV_VARS
                .iter()
                .map(|&key| (key, env::var_os(key)))
                .collect();
            for key in CTX_ENV_VARS {
                env::remove_var(key);
            }
            Self { _lock: lock, saved }
        }
    }

    impl Drop for CtxEnvGuard {
        fn drop(&mut self) {
            for (key, value) in &self.saved {
                match value {
                    Some(v) => env::set_var(key, v),
                    None => env::remove_var(key),
                }
            }
        }
    }

    #[test]
    fn read_ctx_prefers_workspace_cwd_from_context_json() {
        let _guard = CtxEnvGuard::new();
        env::set_var("HERDR_WORKSPACE_ID", "wA");
        env::set_var("HERDR_PANE_ID", "wA:p1");
        env::set_var(
            "HERDR_PLUGIN_CONTEXT_JSON",
            r#"{"tab_id":"wA:t1","workspace_cwd":"/repo/ws","focused_pane_cwd":"/repo/pane"}"#,
        );

        let mut h = MockHerdr::default();
        let ctx = read_ctx(&mut h).unwrap();
        assert_eq!(ctx.cwd, PathBuf::from("/repo/ws"));
        assert!(h.ops.is_empty(), "no pane_cwd fallback call expected");
    }

    #[test]
    fn read_ctx_falls_back_to_focused_pane_cwd_when_workspace_cwd_absent() {
        let _guard = CtxEnvGuard::new();
        env::set_var("HERDR_WORKSPACE_ID", "wA");
        env::set_var("HERDR_PANE_ID", "wA:p1");
        env::set_var(
            "HERDR_PLUGIN_CONTEXT_JSON",
            r#"{"tab_id":"wA:t1","focused_pane_cwd":"/repo/pane"}"#,
        );

        let mut h = MockHerdr::default();
        let ctx = read_ctx(&mut h).unwrap();
        assert_eq!(ctx.cwd, PathBuf::from("/repo/pane"));
        assert!(h.ops.is_empty(), "no pane_cwd fallback call expected");
    }

    #[test]
    fn read_ctx_falls_back_to_pane_cwd_call_when_neither_json_field_present() {
        let _guard = CtxEnvGuard::new();
        env::set_var("HERDR_WORKSPACE_ID", "wA");
        env::set_var("HERDR_PANE_ID", "wA:p1");
        env::set_var("HERDR_PLUGIN_CONTEXT_JSON", r#"{"tab_id":"wA:t1"}"#);

        let mut h = MockHerdr {
            pane_cwd_results: VecDeque::from([Ok(PathBuf::from("/repo/from-cli"))]),
            ..Default::default()
        };
        let ctx = read_ctx(&mut h).unwrap();
        assert_eq!(ctx.cwd, PathBuf::from("/repo/from-cli"));
        assert_eq!(h.ops, vec!["pane_cwd wA:p1"]);
    }
}
