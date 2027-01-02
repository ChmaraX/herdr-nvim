// herdr-nvim's mod helpers.

import { exec, focused, notify, watchFolder } from "herdr";
import { openCard } from "./card.js";
import { bin, canonical, wsl } from "./path.js";

// The app's folder watch: the paths that changed in `dir`, canonical.
export async function changesIn(dir) {
  return (await watchFolder(dir)).map(canonical);
}

// Where a key was pressed, as `herdr-nvim --ctx` takes it (parsed), or null
// without a tab: the space, tab, terminal and pane, no folder (herdr-nvim
// reads it live: src/aim.rs). Capture it before any await: the person may
// switch tabs meanwhile.
export function place(f = focused()) {
  if (!f?.space || !f?.tab) return null;
  return { space: f.space, tab: f.tab, terminal: f.terminal ?? null, pane: f.pane ?? null };
}

export function context() {
  const p = place();
  return p && JSON.stringify(p);
}

// A command's `notice` (e.g. the tab's nvim runs an older herdr-nvim and was
// kept for its unsaved work) as a warning toast.
function noticeIn(stdout) {
  let notice = null;
  try {
    notice = JSON.parse(stdout)?.notice;
  } catch {}
  if (notice) notify({ title: "herdr-nvim", body: notice, level: "warning", timeout: 15000 });
}

// Runs `herdr-nvim <command> [args] --ctx <tab>` (the focused tab unless
// given); resolves with its stdout, or null after a toast saying what went
// wrong. No Neovim to start the tab's nvim with (exit 3): the card that
// offers to install it instead, unless `quiet`.
export async function nvim(command, args = [], tab = null, { quiet = false } = {}) {
  const ctx = tab ? JSON.stringify(tab) : context();
  if (!ctx) {
    notify({ title: "herdr-nvim", body: "Open a tab first.", level: "warning" });
    return null;
  }
  try {
    const r = await exec(bin(), [command, ...args, "--ctx", ctx]);
    if (r.code === 0) {
      noticeIn(r.stdout);
      return r.stdout;
    }
    if (r.code === 3) {
      let missing = null;
      try { missing = JSON.parse(r.stdout).nvim_missing; } catch {}
      if (missing) {
        if (!quiet) openCard({ kind: "nvim", ...missing });
        return null;
      }
    }
    // WSL mode, and no herdr-nvim in the distro (`env`'s exit for no such program).
    if (r.code === 127 && wsl()) {
      notify({ title: `herdr-nvim is not installed in ${wsl()} (WSL)`, body: "Run its Linux installer there: see Install in github.com/ChmaraX/herdr-nvim.", level: "error" });
      return null;
    }
    notify({ title: `herdr-nvim ${command} failed`, body: (r.stderr || r.stdout).trim().slice(-400), level: "error" });
  } catch (e) {
    notify({ title: "herdr-nvim is not installed here", body: `${bin()}: ${e}`, level: "error" });
  }
  return null;
}
