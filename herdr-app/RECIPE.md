# herdr-nvim

Neovim beside your agents. The Files button (or `cmd-e`; `alt-e` on
Windows) opens a file tree of the tab's repo with the tab's own nvim next to
it, and a file you pick opens there. `cmd-o` (`alt-o` on Windows)
lists the files the agent just read and edited, and comments you write in
nvim go to the agent with their `file:line`.

![herdr-nvim](preview.png)

## Adding it (for the app's agent)

Don't copy the folders: herdr-nvim needs its binary, and it edits the
person's layout, which copying doesn't do. With the app open, run the
installer for this OS:

- macOS, Linux:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/ChmaraX/herdr-nvim/main/install.sh | sh -s -- --app
  ```

- Windows (x64; one line that works from cmd, PowerShell or bash, no Git Bash
  or admin needed; add `-InstallNvim`, `-Uninstall` after `-App`):

  ```sh
  powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ChmaraX/herdr-nvim/main/install.ps1))) -App"
  ```

  Windows support is checked in CI only so far (a stand-in app); say so.
- Windows with This computer = a WSL distro: the Windows line, then the
  macOS/Linux line inside the distro (it puts the Linux program there and
  leaves the app's mods, keys and layout alone). Uninstalling takes both too:
  `--uninstall` inside the distro first, with the app open, then `-Uninstall`
  on Windows.

Tell the person first what it does:

- downloads the prebuilt `herdr-nvim` for this machine from the GitHub
  release, checked against its SHA-256, into `~/.local/share/herdr-nvim/app`
  (on Windows too, under the user's profile);
- runs programs (an nvim per tab, `hc`, `git`) and reads the tab's repo and
  the agent's session logs; the mod itself uses no network;
- adds two mods (`herdr-nvim`, `herdr-nvim-header`), adds its keys where they
  are free, and edits the layout on screen (on one of Herdr's own, a copy of
  it, which it switches to).

It needs Neovim 0.10+. Without it the installer asks to install it
(Homebrew's, else Neovim's own release into `~/.local/share/herdr-nvim/nvim`,
no sudo or admin); with no one to ask (your shell) it stops and says so: add
`--install-nvim` (`-InstallNvim`) once the person has said yes. Running the
installer again upgrades; `--uninstall` (`-Uninstall`) takes all of it out
and keeps the Neovim it downloaded (it says where).

## What you see

- **Files panel**, at the window's right edge, 300px: a 42px header with
  "Files" and the folder name in `dim`, and a spinner while a file opens.
  28px rows: chevron, the shipped `files` mod's icons, name, git mark (`A` in
  `ansi2`, `D`/`U` in `ansi1`, `M` in `blocked`). Selected row `selected`,
  hover `hover`; a 1px `border` frame with 10px corners, `accent` while the
  tree has the keyboard. Away from the tab's folder, the header shows crumbs
  back to it (`accent`). Footer: "? keys" in `dim`.
- **nvim pane**, just left of the panel, as tall as the tab; the tab's other
  panes keep their arrangement on its left. Its header reads `nvim · <file>`.
- **Preview button** on that header while nvim's file is markdown, an image
  or an SVG (11.5px, a 1px `border` pill). The preview takes nvim's place at
  nvim's size: markdown rendered, an image fitted with 14px around it. Its
  header reads `Preview · <file>` with a **Source** button (**nvim** for an
  image). Its ```` ```mermaid ```` blocks are diagrams: the text between
  them markdown, each diagram at its own size up to the pane's width, one
  scroll; "Drawing diagram…" in `dim` until it lands; a broken one shows
  Mermaid's error in `ansi1` above its code.
- **Picker** (`cmd-o`): an 820×470 dialog, "Open file from agent output" on a
  38px `chrome` bar with its keys as keycaps. Below it, a terminal picker:
  the files the agent and its sub-agents worked on (`↳name`), then changes
  no agent made under `git`, with `+N -M` and ages; typing fuzzy-searches
  the whole repo.
- **Cards**: "nvim is ready", once after the first nvim pane, with the keys
  as the person's `keys.json` binds them and where keys and settings live.
  Without Neovim, "Neovim 0.10 or newer is needed" with **Not now** and
  **Install Neovim**.

## How it behaves

- **Files = `cmd-e`.** In a tab without them, both open: the panel, and the
  tab's nvim pane with the keyboard. Pressed again, both close. With
  another pane zoomed over nvim, `cmd-e` ends the zoom and shows nvim with
  the keyboard instead, and the panel; nothing closes. Closing never
  stops the tab's nvim, and its screen is only put away: Files again shows it
  as it was, at once (about 30 ms), with the same buffers, cursor and
  language servers. The first open in a tab, or one in a tab with several
  panes, starts nvim's screen in a new pane (300–500 ms).
- **One nvim per tab, one panel per window.** The panel follows the tab you
  switch to: shown where that tab's nvim pane is open, hidden where it isn't.
  Looking at a tab never starts an nvim. If nvim's pane opens another way
  (the picker, another mod), the panel opens with it; if it closes (`:q`),
  the panel goes too. Switching the panel to Changes leaves nvim open.
- **The tab's folder** is where nvim opens: where you are when you open it
  (Files, `cmd-e`), the same rule as the TUI's `prefix+e`
  ([TUI.md](../TUI.md), "Where nvim opens"; `src/aim.rs`). The focused
  pane is an agent (pi, Claude Code, Codex, a herdr-chat chat: its agent's
  terminal): that agent's folder; a shell or any terminal: its live folder
  (the program running in it now, so a `cd` counts even in a shell that
  doesn't report its folder, zsh on macOS); no terminal (nvim, the tree, a
  preview, another mod): the tab's agent's, else its first terminal's, else
  the space's folder. Of that place, its git repo's top, else the folder
  itself. The tree is rooted where nvim works. While nvim is open, nothing
  moves either: not a click into another pane, not a `cd`. Opened again
  (`cmd-e` twice) from another folder, nvim (still running, its buffers
  kept) moves there, unless you moved it with `:cd` (or a window has its own
  `:lcd` / `:tcd`): then it stays, and so does the tree. Your own `:cd`
  moves the tree with nvim; `:lcd`, `:tcd` and `autochdir` don't. Going back
  to a folder opens the folders that were open there. Remote spaces have no
  tree.
- **The tree** gets the keyboard from a click, from the pane keys moving
  right, or from `cmd-shift-e`, which also selects nvim's file. A file opened
  from it shows in the tab's nvim, which takes the keyboard. A row dragged
  onto a terminal (an agent's input, a shell) pastes its path there (quoted
  if needed), without Enter, like a file dropped from Finder; a row of the
  Tab picks carries all the picks. A drop on the tab's nvim pane pastes
  nothing (checked on Linux), and the drag does not open the row. It refreshes when files
  change (a folder watch); git marks at most every 2 s.
- **nvim's file outside the tree's root** (opened from the picker, a link,
  `:e` or a go-to-definition) doesn't move the tree (above). The tree drops its selection, so it never points at a
  file that nvim doesn't show, and a row under the header names the file and
  where a jump goes: `↗ main.rs  in ~/code/app`. That is the tab's folder if
  it holds the file, else the file's repo, else its folder. A click on the
  row, or `cmd-shift-e` (`<leader>E`, the tree key), jumps there and selects
  the file; the crumbs show `↩ <tab's folder>` to go back. The jump is a root
  you chose, like `.` or ⌫: it stays for the tab until you go back, pick
  another root, or nvim's folder moves. The row goes once nvim is back on
  a file under the root; a buffer with no file (`:help`, a terminal) changes
  nothing.
- **The tree key** (`<leader>e` by default) works like LazyVim's explorer:
  in nvim it shows the tree on nvim's file, or hides it with nvim kept open;
  in the tree it hides the tree and goes back to nvim. A key that opens
  Snacks, neo-tree or nvim-tree is taken over; a free key is mapped; one
  mapped to anything else is left alone. LazyVim's `<leader>E`, `<leader>fe`
  and `<leader>fE` show the tree too.

The tree's keys (LazyVim's Snacks explorer defaults; `?` lists them):

| Key | Does |
|---|---|
| `j`/`k`, ↓/↑ | move |
| `g`/`G` | first / last row |
| `l`, ⏎, → | open the file in the tab's nvim (it takes the keyboard), or open/close the folder |
| `h`, ← | close the folder (the open one, else the row's) and stand on it |
| `/` | find: type to fuzzy-search every file under the root (fff); ⏎ opens, Esc returns |
| Backspace | root up a folder |
| `.` | the row's folder becomes the root |
| `~` | root: back to the tab's folder |
| `q`, Esc | back to the tab's nvim (Snacks closes its window; here the pair closes with cmd-e) |
| `a` | new file in the row's folder (a dialog); end with `/` for a folder; a new file opens in nvim |
| `r` | rename (a path in the root; nvim's buffers, unsaved edits and language servers follow) |
| Tab | select the row (●) for `m`, `c`, `d`, `y` |
| `m` | move the selected rows into the row's folder (confirm); with none selected, rename |
| `c` | copy the selected rows into the row's folder (confirm); with none, copy to a new name |
| `d` | delete (confirm); to the trash when the person's Snacks says so; their buffers close |
| `y` / `p` | yank the paths into nvim's register / paste those files into the row's folder |
| `o` | open with the system's app |
| `H` | show hidden files (starts as the person's Snacks explorer has it) |
| `I` | show git-ignored files (starts as the person's Snacks explorer has it) |
| `Z` | close every folder |
| `u` | list again |
| `?` | every key, in a list |
| the tree key (`space` `e`) | hide the tree, back to nvim (nvim stays) |

- **File operations go through the tab's nvim**: a rename or move renames the
  open buffer, so unsaved edits, undo and language servers follow; a delete
  closes its buffers. Snacks' rename and trash are used when present.
  Anything outside the tab's folder, a symlink's target included, asks first.
- **Preview / Source** swap in place, in about 40 ms; nvim's screen waits
  behind the preview, unsaved edits and all. Opening any file in nvim brings nvim back. The preview
  reloads when its file is saved. Files closes a preview with the tree and
  brings it back next time. An image opened any way opens its preview.
- **Mermaid**: each diagram is drawn once per code and theme, so editing
  the text around it, or reloading, draws nothing again; a save keeps the
  diagrams on screen. A theme switch draws the other theme's, and switching
  back finds them still there. Link references resolve in every text part.
- **Picker** reads the focused agent (a herdr-chat chat counts as its
  agent), else the tab's agent, else the space's first
  (`bridge::target_agent_pane`, as in the TUI; agents are the terminals that
  report a status), and the agents it started with `hc run` (`parent`). Each one's log is the one it keeps for
  itself (`src/agentfiles/`): pi's resume command (OSC 7577, read from
  herdr-core's `terminals.json` until `terminal.get` serves it), Claude
  Code's `sessions/<pid>.json` for the terminal's process or one under it,
  checked against when that process started, Codex's only rollout started
  in the folder since (said in the count line). No record, no log: git and
  the paths on its screen, never the newest log in the folder. The agent's
  rows show at once; git's follow. ⏎ opens the file in the tab's nvim, Esc
  closes. With no agent in the space, an 8-second warning toast says so.
- **Comments to the agent** (nvim, `<leader>a…`): `ac` comments the line or
  selection, `al` lists them, `as` pastes them all into the agent's input,
  `aS` sends them (submitted once the person stops typing for ~3 s), `ai`
  inserts `path:line`. They go to the tab's agent (the space's only one, or
  the tab's); otherwise nvim asks which. The same keys work in your own
  `nvim` in any app terminal, also in a space on a remote machine: with
  herdr-nvim's Lua loaded (no binary there), they go through `hc`.
- **No Neovim**: opening nvim shows the card instead. Install opens an
  "Install Neovim" tab that installs it, points herdr-nvim at it, and closes
  on Enter; `cmd-e` then works. `herdr-app do herdr-nvim.welcome` shows the
  welcome again.
- **Closing** a tab stops its nvim and its language servers; closing a space
  stops all of its tabs'. Their unsaved buffers are lost.
- **Upgrades** stop no running nvim. The install reports the ones still on
  the old version; reopening a tab's pair restarts a clean one, and one with
  unsaved work is kept, with a toast saying to save and reopen.
- **Settings** (`~/.config/herdr-nvim/config.toml`; in WSL mode the distro's,
  not the Windows one): `[app] tree = "nvim"`
  takes the tab bar's Files button out (the app's `workspace.panels`; only
  what herdr-nvim took out goes back, on `"native"` or uninstall) and makes
  cmd-e toggle only the nvim pane, with nvim's own explorer inside (default
  `"native"`, the tree above); `[app] tree_key` is any lhs, or `""`
  for none (read when nvim starts); `[sidebar] nvim_bin` is the Neovim to
  run; `[sidebar] position = "bottom"` puts nvim below instead of beside. A
  bad value warns and falls back to the default.
- **Other mods** open a file in a tab's nvim with
  `<appHome>/mods/herdr-nvim/bin/herdr-nvim open --tab <tab id> <file>[:line[:col]]`
  (prints `{"terminal": "tN"}`); the panel opens with it. In WSL mode
  (`settings().wsl` is set) `exec` runs in the distro: the program is
  `herdr-nvim`, on its PATH.

## Built from

- **The install** is the binary itself: `herdr-nvim app-install
  [--uninstall]` (`src/install/`), which the bootstraps `install.sh` and
  `install.ps1` run from the release bundle they downloaded. It puts the
  runtime (binary, Lua) in `~/.local/share/herdr-nvim/app/<stamp>/`, one
  folder per version so running nvims keep theirs, and the mods in
  generations: `mods/<mod>/main.js` points at `gen/<id>/main.js`, and an
  upgrade adds a generation and replaces `main.js`, so the live folder is
  never renamed. A `.herdr-nvim` mark in each mod says it is herdr-nvim's;
  an install never touches a folder of that name without it.
- **The `herdr-nvim` binary** (Rust and Lua, in this repo; the same one the
  herdr TUI plugin uses), run through the mod's launcher
  `mods/herdr-nvim/bin/herdr-nvim` (`.exe` on Windows), a small compiled
  program that reads the live generation's `install.json` (the one
  `main.js` points at) and runs that runtime
  with `--app-home <home> --app-bin <herdr-app>` in front of its arguments
  (no shell in between). It makes every nvim and every pane: one
  headless nvim per tab, shown in the pane with `nvim --remote-ui`. A rebuild
  reuses it; its commands are the mods' whole interface:
  - `toggle --state open|close [--preview F]`: opens or closes the tab's nvim
    pane (`pane.split` right of the tab, labelled `herdr-nvim.sidebar=<tab>`),
    or puts a preview of F in its place;
  - `open [--no-focus] <file>[:line[:col]]`; `fs '<json>'` (the tree's file
    operations, done by nvim); `pick-file` (prints `{"terminal": "tN"}`, a
    picker in a hidden core terminal, or `{"empty": "<why>"}`);
    `app-preview`; `app-current` (nvim's file); `app-nvim-check`;
    `app-install-nvim`; `app-mermaid --theme dark|light --out <png> --code
    <text>` (one diagram, a bare name going into the preview's cache, drawn
    by merman with the system fonts it measures with, as a PNG at 2x on a transparent background, written beside as a
    dot-file and renamed);
  - each takes `--ctx` (the focused space, tab, terminal), exits 3 with
    `{"nvim_missing": …}` when there's no usable Neovim, and ends within 30 s.
- **Mod `herdr-nvim`** (`place: none`, focusable), by where it is shown:
  - the layout's `files` slot: the tree (`tree-view.js`; listing by `herdr-nvim app-list`,
    marks from `git status --porcelain -z`, `watchFolder`);
  - a floating 0×0 block (`role: "sync"`), always rendered: the controller
    (`sync.js`) that keeps the panel and each tab's nvim pane together, and
    takes the commands `herdr-nvim.pick`, `.reveal`, `.toggle`,
    `.swap:<tab>:<file>`, `.files`, `.welcome`, `.installed`
    (an install inside a WSL distro) and `.uninstall`;
  - an overlay (`mod.open:herdr-nvim`, `cmd-e` / `alt-e`): presses the Files button,
    then closes;
  - props `{preview}`: the preview pane; `{bar}`: the picker's title bar;
    `{card}` and `{dialog}`: the cards and the tree's prompts.
- **The preview's cache** (`mods/herdr-nvim/.cache`, `preview.js`): images
  copied in by content hash, diagrams as `mermaid-<theme>-<hash>.png` (split
  out of the markdown by `mermaid.js`: a TextView shows no local image). One
  draw loop per preview, one diagram at a time. Shared
  `herdr-nvim.preview-cache` `{recent, shown}`: what every preview shows
  (a diagram's both themes) stays; of the rest, the newest 40; files the
  record doesn't know are deleted, dot-files (writes in flight) kept.
- **Parked screens** (`sync.js` `openFast`, `previewFast`): closing a tab's
  nvim pane is `terminal.park` (the screen keeps running in no pane); Files
  again is `terminal.keep {place: beside}` with the tab's one own pane
  focused; Preview is `pane.split {mod, props: {preview, tab}}` across nvim's
  pane, then `terminal.park`; Source is `terminal.keep {place: across}` with
  the preview focused, then `pane.close` of the preview. No herdr-nvim
  process runs for any of them. "nvim is open" is a labelled terminal that
  a pane shows (`panel.js` `nvimPanes`). The first open, a tab with several
  panes (`keep` can only go beside the focused pane) and a screen from
  before the mod's build go through `toggle`, which ends the tab's parked
  screen first.
- **Mod `herdr-nvim-header`**: the app's shipped pane header (`pane-base.js`,
  copied from `mods/pane/main.js` at install) plus the Preview/Source button.
- **Keys** (`keys.json`, one set per OS, merged into `global` only where
  free): `mod.open:herdr-nvim` on `cmd-e` (Windows `alt-e`: the app's
  own Windows keys take `ctrl-shift-e` for a split, and `ctrl-alt` is AltGr),
  `herdr-nvim.pick` on `cmd-o` (`alt-o`), `herdr-nvim.reveal` on
  `cmd-shift-e` (`alt-shift-e`). An install takes out another OS's set
  where it still has our action, and keys bound to actions herdr-nvim no
  longer has (`setup.rs` `RETIRED`); uninstall takes out every set.

### Layout footprint

The install edits the one layout on screen and nothing else
(`src/app/layout_patch.rs`); uninstall takes exactly this out:

- `files` (the `panel-body` stack's Files child) gets `{mod: "herdr-nvim",
  props: {replaces: <old>}}`; a layout without one gets Herdr's side panel
  right of its tab block, recorded in `props.added`;
- `floating` gets the sync block `{id: "herdr-nvim-sync", content: {mod:
  "herdr-nvim", props: {role: "sync"}}}`;
- each of the app's own pane headers becomes `{mod: "herdr-nvim-header",
  props: {replaces: <old>}}`;
- the panel becomes 300px wide, only while it is still the shipped 368.

Herdr's own layouts can't be changed: on one, the install uses the person's
copy of it, else clones it once (`<name>-copy`), and switches to it.

## Watch out

- **It edits the person's layout**, against AGENTS.md's "the person's own
  layout stays as it was": no API lets a mod take the tab bar's Files button
  or add a tab-bar button of its own (herdrdev/herdr-app#246). The edit is
  the footprint above, and uninstall reverses it exactly.
- The copy (`main-copy`) stops following Herdr's updates to `main`: install
  again after an app update.
- A hidden block's mod copy isn't rendered, so the tree can't see the panel
  close: that's what the always-rendered sync block is for.
- Don't put the nvim terminal itself in the `files` slot: a terminal block is
  removed from the layout file when its terminal ends.
- `terminals()` lags a command by a moment: the controller must not read its
  own just-closed pane as still open.
- Never `setShared` a `null`: the app can't read it back, and every view
  stops re-rendering.
- A mod reads files only inside the app home: the preview `cat`s files from
  elsewhere, and copies images into `mods/herdr-nvim/.cache` for `image()`.
- An overlay's terminal can't be focused by command; only a dialog focuses
  its first terminal when it opens, so the picker is a dialog.
- A process started from a terminal that keeps using `hc` after the terminal
  ends must drop `HC_SCOPE` and `HC_TERMINAL_ID`, or herdr-core ends it too.
- The tree reaches nvim and back with `pane.go` left and right, so the panel
  must be right of nvim.
- A parked screen may run the herdr-nvim from before an install: the install
  ends every parked one, and the controller closes (not parks) a screen that
  ran before its build loaded, so the next Files makes a new one and
  restarts a stale clean nvim.
- `terminal.keep` goes beside the focused pane, so focus is set first and
  waited for (the app applies commands a moment later); without the wait it
  lands beside the wrong pane.
- Cmd+click on a path in a terminal opens the system's app, not nvim (no
  link handlers yet, herdrdev/herdr-app#228).
- In 0.1.12 the tree can show the focus ring without getting keys: it takes
  the keyboard again for 2 s after each arrival (herdrdev/herdr-app#362,
  fixed upstream, not released yet).
- Local spaces only. Tested on macOS; Linux should work (the same scripts, a
  Linux bundle) but is untested; Windows isn't supported.

## Done when

- `herdr-app check` passes for both mods, `herdr-app status` shows no
  errors, and installing again reports "already uses herdr-nvim".
- Files in a tab opens the 300px tree and the tab's nvim, focused; a file
  clicked in the tree opens in it; Files again closes both, and nvim keeps
  running.
- A file or folder dragged from the tree onto an agent's terminal pastes its
  path (quoted if needed) into the input, all the Tab picks when the row is
  one; a click on the same row still opens it.
- A second tab gets its own nvim; switching tabs shows each tab's own state
  and opens nothing.
- `cmd-o` over an agent whose log read `package.json`, then edited
  `src/notes.md`, lists `src/notes.md`, `package.json`, then the git change;
  ⏎ opens the file in nvim.
- `r` in the tree renames a file, and nvim's buffer follows with its unsaved
  edits.
- Preview on a markdown file replaces nvim at its size; Source brings the
  same nvim back.
- A markdown file with two diagrams and a broken one previews as both
  diagrams drawn in the app's theme and the broken one's error above its
  code; a text edit draws nothing again; switching to light draws the light
  ones and keeps the dark ones.
- `<leader>ac` then `<leader>aS`: the agent receives the comment with its
  `file:line`, submitted.
- With no Neovim, `cmd-e` shows the card; after Install, `cmd-e` opens nvim
  on the installed Neovim.
- Closing a tab stops its nvim; uninstall leaves the layout exactly as it
  was.
- The key table above matches `node mods/herdr-nvim/tree-keys.js`.

`herdr-app/e2e/run.sh` checks these in a private app and core in about a
minute; `--only nvim-install` adds the Neovim install, recorded as a video.
