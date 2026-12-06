// What the tree shows: a root folder (the tab's folder, or one the person
// moved to with `.` / Backspace), the folders that are open, the entries of
// each (with whether git ignores it), git marks, and the hidden/ignored toggles.
// Paths are the mod's (path.js); a folder's entries are listed on first open
// and again when something under the root changes (a folder watch, no
// polling).

import { child, dirname, inside, key, relative, same } from "./path.js";
import { gitMarks, listFolder } from "./tree.js";

const ROWS = 3000;

// `git status` runs at most this often for file events (a build or an agent
// writing files is a lot of them).
export const GIT_EVERY_MS = 2000;

// How many folders list at once.
const AT_ONCE = 6;

async function each(items, fn) {
  const queue = [...items];
  await Promise.all(Array.from({ length: Math.min(AT_ONCE, queue.length) }, async () => {
    while (queue.length) await fn(queue.shift());
  }));
}

export class TreeModel {
  constructor() {
    this.opened = new Map(); // root -> its open folders, for a return to it
    this.reset(null);
    this.showHidden = false;
    this.showIgnored = false;
  }

  // A new root, with the folders that were open when it was last shown.
  reset(root) {
    if (this.root) this.opened.set(this.root, this.open);
    this.version = (this.version ?? 0) + 1;
    this.resets = (this.resets ?? 0) + 1; // an expandTo from before stops
    this.root = root;
    this.marksAt = 0;
    this.entries = new Map(); // folder -> [{name, dir, hidden, ignored}]
    this.loads = new Map(); // folder -> the latest listing's number
    this.open = new Set(root ? this.opened.get(root) : []);
    this.marks = {};
  }

  // Lists `folder` (and which of its entries git ignores).
  // The latest listing of a folder wins, whichever finishes first; one that
  // changed nothing changes no rows. Returns whether it changed any.
  async load(folder) {
    const resets = this.resets, seq = (this.loads.get(folder) ?? 0) + 1;
    this.loads.set(folder, seq);
    const entries = await listFolder(folder);
    // A reset since (even back to the same root) makes this listing stale.
    if (this.resets !== resets || this.loads.get(folder) !== seq) return false;
    const same = (e, f) => e.name === f.name && e.dir === f.dir && e.hidden === f.hidden && e.ignored === f.ignored;
    const was = this.entries.get(folder);
    if (was && was.length === entries.length && was.every((e, i) => same(e, entries[i]))) return false;
    this.entries.set(folder, entries);
    this.version++;
    return true;
  }

  async reload() {
    await each([this.root, ...this.open], (folder) => this.load(folder).catch(() => {}));
    await this.refreshMarks();
  }

  async refreshMarks() {
    const root = this.root, resets = this.resets;
    this.marksAt = Date.now();
    const marks = await gitMarks(root);
    if (this.resets === resets) this.marks = marks;
  }

  // After a watch batch (absolute paths; one that holds the root means
  // everything): lists again only the folders on screen a changed path is in
  // (or is), so events inside closed folders list nothing. Git marks follow
  // unless they ran less than GIT_EVERY_MS ago: then the result says "later"
  // and the caller runs refreshMarks once that time is up.
  async reloadChanged(changed) {
    const root = this.root;
    if (!changed?.length || changed.some((path) => same(path, root))) {
      await this.reload();
      return { marks: "done" };
    }
    // Paths inside a folder git ignores (target/, node_modules/: a build) or
    // inside .git change nothing the tree shows unless ignored files show.
    const unseen = (path) => {
      if (path.includes("/.git/") || path.endsWith("/.git")) return true;
      const rel = relative(path, root);
      if (this.showIgnored || !rel) return false;
      let folder = root;
      for (const part of rel.split("/")) {
        if (this.entries.get(folder)?.some((e) => e.ignored && e.name === part)) return true;
        folder = child(folder, part);
      }
      return false;
    };
    const seen = changed.filter((path) => !unseen(path));
    if (!seen.length) return { marks: "none" };
    const listed = new Map([root, ...this.open].map((folder) => [key(folder), folder]));
    const touched = new Set();
    for (const path of seen) {
      for (const folder of [dirname(path), path]) if (listed.has(key(folder))) touched.add(listed.get(key(folder)));
    }
    await each(touched, (folder) => this.load(folder).catch(() => {}));
    if (Date.now() - this.marksAt < GIT_EVERY_MS) return { marks: "later" };
    await this.refreshMarks();
    return { marks: "done" };
  }

  shown(folder, entry) {
    if (!this.showHidden && entry.hidden) return false;
    if (!this.showIgnored && entry.ignored) return false;
    return true;
  }

  // The rows on screen, depth first through the open folders; built again
  // only after something they show changed (a render builds none).
  rows() {
    const key = `${this.version}:${this.showHidden}:${this.showIgnored}`;
    if (this.rowsKey !== key) {
      this.rowsKey = key;
      this.rowsCache = this.walk();
    }
    return this.rowsCache;
  }

  walk(folder = this.root, depth = 0, out = []) {
    for (const entry of this.entries.get(folder) ?? []) {
      if (out.length >= ROWS) break;
      if (!this.shown(folder, entry)) continue;
      const abs = child(folder, entry.name);
      out.push({ ...entry, abs, depth });
      if (entry.dir && this.open.has(abs)) this.walk(abs, depth + 1, out);
    }
    return out;
  }

  async toggle(abs) {
    if (this.open.has(abs)) return this.close(abs);
    this.open.add(abs);
    this.version++;
    if (!this.entries.has(abs)) await this.load(abs);
  }

  close(abs) {
    for (const folder of [...this.open]) if (inside(folder, abs)) this.open.delete(folder);
    this.version++;
  }

  collapseAll() {
    this.open.clear();
    this.version++;
  }

  // Opens every folder on the way to `abs` (inside the root), and shows
  // hidden or ignored entries if one on the way is: its row's path, named as
  // the listings name it (on Windows a path may differ from them in case),
  // or null if it can't be shown.
  // A reset while it waits for a listing ends it, before it opens or shows
  // anything in the new root's tree; so does `stop()` (its caller gave up).
  async expandTo(abs, stop = () => false) {
    const rel = this.root && relative(abs, this.root);
    if (!rel) return null;
    const resets = this.resets;
    let folder = this.root, entry = null;
    for (const part of rel.split("/")) {
      if (entry) {
        folder = child(folder, entry.name);
        if (!this.open.has(folder)) {
          this.open.add(folder);
          this.version++;
        }
      }
      if (!this.entries.has(folder)) await this.load(folder).catch(() => {});
      if (this.resets !== resets || stop()) return null;
      entry = this.entries.get(folder)?.find((e) => same(e.name, part)) ?? { name: part, hidden: part.startsWith(".") };
      if (entry.hidden) this.showHidden = true;
      if (entry.ignored) this.showIgnored = true;
    }
    return child(folder, entry.name);
  }
}
