// A stand-in for the app's `herdr` module (and the two UI kits), so
// js-checks.mjs can load the mod's own files in node. Only what those files
// import, reading from `app`: each check sets what the app would report.
export const app = {
  layout: null,
  panes: [],
  terminals: [],
  focused: null,
  spaces: [],
  shared: {},
  ran: [],
  overlays: [],
  platform: "macos",
  wsl: undefined, // the distro, in the app's WSL mode
  home: "/nonexistent-app-home",
  userHome: "/Users/me",
  // exec(cmd, args, opts) -> {code, stdout, stderr}; a check replaces it.
  exec: async () => ({ code: 1, stdout: "", stderr: "no exec in this check" }),
  // readTextFile(path) and watchFolder(dir) -> changed paths; a check
  // replaces them (by default: no files, and no change ever comes).
  readTextFile: async () => { throw new Error("no files in this check"); },
  watchFolder: () => new Promise(() => {}),
};

export const exec = (...a) => app.exec(...a);
export const layout = () => app.layout;
export const panes = () => app.panes;
export const terminals = () => app.terminals;
export const focused = () => app.focused;
export const spaces = () => app.spaces;
export const shared = (k) => app.shared[k];
export const setShared = (k, v) => {
  if (v === null) throw new Error(`setShared(${k}, null): the app can't read a null back`);
  app.shared[k] = v;
  return null;
};
export const run = (name, args) => app.ran.push([name, args]);
export const notify = () => {};
export const nextCommand = () => new Promise(() => {});
export const appHome = () => app.home;
export const home = () => app.userHome;
export const readTextFile = (...a) => app.readTextFile(...a);
export const watchFolder = (...a) => app.watchFolder(...a);
export const window = () => ({ platform: app.platform });
export const hc = async () => ({ code: 1, stdout: "", stderr: "" });
export const openOverlay = (spec) => app.overlays.push(spec);
export const closeOverlay = () => {};
export const props = () => ({});
export const theme = () => ({});
// gpui-kit / gpui-base: never drawn in a check.
export const div = () => ({});
export const svg = () => ({});
export const h_flex = () => ({});
export const v_flex = () => ({});
// What the tree view (tree-view.js) and the files it imports name; a check
// builds a Tree but never draws it.
export const TextView = {};
export const image = () => ({});
export const settings = () => ({ wsl: app.wsl });
export const Input = {};
export const InputState = {};
export const Scrollbar = {};
export const VirtualListScrollHandle = { new: () => ({}) };
export const v_virtual_list = () => ({});
