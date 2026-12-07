// The tab's folder follows the pane the person works in (RECIPE.md "The
// tab's folder"). This decides only when, and for which pane: the binary
// works the folder out (tree.rs `fs_cmd`, `sidebar::nvim_folder`, as for a
// start), the tab's nvim keeps it and decides whether its own cwd follows
// (fs.lua `follow`), and the tree roots on it (the state file's `folder`).

import { exec, panes } from "herdr";
import { nvimTerminals, ownPanes } from "./panel.js";
import { bin } from "./path.js";

// A folder must hold this long before it is followed: a `cd a && cd b`, or
// focus passing over a pane, moves nothing.
const SETTLE_MS = 300;

// An agent: a program the app knows as one, or any that reports an agent
// status (a wrapped agent, such as pi in herdr-chat, runs as `node`), as in
// the app's agents list.
export const isAgent = (p) => Boolean(p?.program?.agent || p?.status);

// A pane the person works in: an agent or a shell, on this computer (not
// nvim's pane, a mod pane, or a program such as less that runs in a shell).
const worksIn = (p) => Boolean(p?.terminal && !p.terminal.includes("/") && (p.program?.shell || isAgent(p)));

export class FolderFollow {
  constructor() {
    this.used = new Map(); // tab id -> the terminal of the pane last worked in
    this.agents = new Map(); // tab id -> the terminal of the agent focused last (cmd-o's)
    this.shown = null; // the tab Files shows
    this.sent = null; // "terminal|folder" last sent for it
    this.due = null; // the same, while it settles
    this.queue = Promise.resolve(); // the calls, one at a time, in order
  }

  // Each look, even while the controller is busy: the pane focused now.
  saw(f) {
    const p = f?.pane && panes().find((x) => x.pane === f.pane);
    if (!worksIn(p) || !ownPanes(f.tab).some((x) => x.pane === p.pane)) return;
    this.used.set(f.tab, p.terminal);
    if (isAgent(p)) this.agents.set(f.tab, p.terminal);
  }

  // The agent cmd-o lists the files of: the focused one, else the one of the
  // tab focused last (while nvim, the tree or a mod pane is focused). Null
  // without one: herdr-nvim then takes the tab's agent.
  agentOf(tab) {
    const last = this.agents.get(tab);
    return last && ownPanes(tab).some((p) => p.terminal === last) ? last : null;
  }

  // The pane the tab follows (the one worked in last, else its first agent
  // or shell), with the folder it is in now; null while it runs something
  // else, or the tab's nvim isn't there yet.
  target(tab) {
    if (!nvimTerminals(tab).length) return null;
    const own = ownPanes(tab);
    const p = own.find((x) => x.terminal && x.terminal === this.used.get(tab)) ?? own.find(worksIn);
    return worksIn(p) && p.cwd ? { terminal: p.terminal, cwd: p.cwd, key: `${p.terminal}|${p.cwd}` } : null;
  }

  // `at`: the tab Files shows ({space, tab}), or null. Once Files shows a
  // tab, and whenever its pane or that pane's folder changes, the tab's nvim
  // is told, once the folder settled. Failures stay silent: nobody asked.
  look(at, cx) {
    if (at?.tab !== this.shown) {
      this.shown = at?.tab ?? null;
      this.sent = this.due = null;
    }
    const want = at && this.target(at.tab);
    if (!want || want.key === this.sent || want.key === this.due) return;
    this.due = want.key;
    cx.spawn(async (cx) => {
      await cx.sleep(SETTLE_MS);
      if (this.due === want.key) this.due = null;
      if (this.shown !== at.tab || this.sent === want.key || this.target(at.tab)?.key !== want.key) return;
      this.sent = want.key;
      const ctx = JSON.stringify({ space: at.space, tab: at.tab, terminal: want.terminal, cwd: want.cwd });
      // In order: the last folder sent is the one nvim keeps.
      this.queue = this.queue
        .then(() => exec(bin(), ["fs", JSON.stringify({ op: "follow" }), "--ctx", ctx]))
        .catch(() => null);
    });
  }

  forget(known) {
    for (const map of [this.used, this.agents]) for (const tab of map.keys()) if (!known.has(tab)) map.delete(tab);
  }
}
