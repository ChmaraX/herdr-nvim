// The tab's nvim follows a `cd` in the tab's terminal. It stays parked, in
// its first folder, while Files is closed, and the tree is rooted at nvim's
// folder; so each time Files shows it (sync.js `look()`), nvim moves to the
// tab's folder for where the tab's terminal is now. herdr-nvim works that
// folder out (tree.rs `fs_cmd`, as for a start: the terminal's live folder,
// its repo's top), nvim `:cd`s there (fs.lua `ops.cd`), and the tree is told
// (shared `MOVED`; tree-view.js re-roots on it, not on every DirChanged).

import { exec, setShared, shared } from "herdr";
import { nvimTerminals, ownPanes } from "./panel.js";
import { bin } from "./path.js";

export const MOVED = "herdr-nvim.moved"; // {tab, cwd, n}: the last move

// The tab's own terminals: not its nvim, not a mod pane, not remote.
export const ownTerminals = (tab) => ownPanes(tab).map((p) => p.terminal).filter((t) => t && !t.includes("/"));

// The terminal nvim follows: the one last focused (`last`), else the first.
export function shellOf(tab, last) {
  const own = ownTerminals(tab);
  return own.includes(last) ? last : own[0] ?? null;
}

// Moves the tab's nvim to the tab's folder for `shell`. It waits up to 3 s
// for Files to start nvim's pane; with none by then it gives up. Silent: the
// person didn't ask for it, so a failure (nvim at a prompt) is not worth a
// toast.
export async function alignCwd(at, shell, cx) {
  for (const end = Date.now() + 3000; !nvimTerminals(at.tab).length; ) {
    if (Date.now() > end) return;
    await cx.sleep(100);
  }
  const ctx = JSON.stringify({ space: at.space, tab: at.tab, terminal: shell, cwd: null });
  const r = await exec(bin(), ["fs", JSON.stringify({ op: "cd" }), "--ctx", ctx]);
  if (r.code !== 0) return;
  const { moved, cwd } = JSON.parse(r.stdout);
  if (moved) setShared(MOVED, { tab: at.tab, cwd, n: (shared(MOVED)?.n ?? 0) + 1 });
}
