# Herdr desktop app

herdr-nvim also serves the Herdr desktop app (herdr-app + herdr-core), from the same binary and Lua: `--app-home H --app-bin B` in front of a command (the mod's launcher `mods/herdr-nvim/bin/herdr-nvim` passes it; `main` exports it as `HERDR_NVIM_HOST=app` and friends) selects it. The full brief is [herdr-app/RECIPE.md](../../../../herdr-app/RECIPE.md); the TUI plugin is unchanged without that variable.

## Sub-features

- pair: the tab bar's Files button or `cmd-e` opens the native tree (the layout's `files` slot) and the tab's nvim pane (a full-height split of the tab, backed by a per-tab daemon) together, and closes both. The panel follows the tab on tab and space switches. The tab's nvim draws 24-bit colors: it starts with `COLORTERM=truecolor` (the app's terminals draw it, as the picker's does), so it turns on `termguicolors` before the user's config, which can still turn it off.
- the tab's folder follows a `cd`: each time Files shows the tab's nvim (Files opened, or a switch to the tab with Files open), the controller (`sync.js` → `cwd-sync.js`) runs `herdr-nvim fs '{"op":"cd"}'` with the tab's own terminal last focused as `--ctx` terminal; the binary works out that terminal's folder (its repo's top, else itself: `sidebar::nvim_folder`, as for a start), nvim `:cd`s there (`fs.lua` `ops.cd`), and the tree re-roots on that move (shared `herdr-nvim.moved`), not on nvim's own `:cd`/`:lcd`/`autochdir`. Local spaces only. To see it: Files open then closed, `cd` elsewhere in the tab's shell, `cmd-e`: the tree and nvim's pane header name the new folder.
- tree: LazyVim's Snacks explorer keys (`mods/herdr-nvim/tree-keys.js`); file operations done by the tab's nvim (`lua/herdr-nvim/fs.lua`), so a rename keeps a buffer's unsaved edits; nothing outside the tab's folder (symlinks resolved) without a confirm; `cmd-shift-e` and the tree key (`[app] tree_key`) move between nvim and the tree.
- picker: `cmd-o` (`herdr-nvim.pick`) lists the files the agent's session log shows it touched, then git changes, in a dialog; ⏎ opens one in the tab's nvim.
- preview: the nvim pane's header (`mods/herdr-nvim-header`) has a Preview button for markdown, images and SVGs; the button (and an image opened any way: Enter in the tree, cmd-o, `open`) asks the controller (`sync.js` `startSwap`, `herdr-nvim.swap:<tab>:<file>`), which splits across nvim's slot and closes the old pane once the new one is there, so the preview has nvim's exact size; Source does the reverse on the same daemon; Files closes and reopens it with the tree. Markdown's ```` ```mermaid ```` blocks are drawn as diagrams by the binary (`app-mermaid`, merman: no browser, nothing to install) in Herdr's theme, light or dark; the text between them stays markdown (link definitions carried into each part); a broken one shows Mermaid's error above its code. `run.sh --only preview` checks Preview / Source and the diagrams: drawn dark, not drawn again for a text edit, drawn light on a theme switch with the dark ones kept (screenshots `04b-mermaid-dark`, `04c-mermaid-light`, cache listing `mermaid-cache.txt`).
- open: `<appHome>/mods/herdr-nvim/bin/herdr-nvim open --tab <tab> <file>[:line[:col]]` opens a file in that tab's nvim (the contract other mods use).
- install: `herdr-nvim app-install [--uninstall [--force]]` (`src/install/`; `herdr-app/install.sh` builds the checkout and runs it): a stamped runtime per version, the mods in generations (`main.js` points at `gen/<id>/`, switched for both mods together), keys merged where free (one set per OS: Windows `ctrl-shift-*`), the person's layout edited as RECIPE.md's Layout footprint says, one lock per app home; `--uninstall` takes it all out and keeps every layout, and keeps nvims with unsaved work unless `--force`. Users install with the root `install.sh --app` (`install.ps1` on Windows), which downloads a release's app bundle (`herdr-app/bundle.sh`) and runs its `bin/herdr-nvim app-install`; `e2e/run.sh --bundle FILE` tests that path, `--upgrade-from TAG` an upgrade from a release. `pwsh herdr-app/e2e/install-e2e.ps1` checks install, upgrade, migration and uninstall against a stand-in app on any OS. Neovim 0.10+ is checked when a tab's nvim has to start (`src/nvim_check.rs`): the install asks to install it (`src/nvim_get.rs`, `--install-nvim`), the app shows a card (`mods/herdr-nvim/card.js`) with an Install button; the welcome card shows once after the first nvim pane (shared `herdr-nvim.welcomed`).
- stale nvims: an install stops no running nvim; it reports the stale ones. Reopening a pair restarts a stale clean nvim; one with unsaved work is kept with a toast.

## How to get to it (user POV)

Install into a Herdr app home with `herdr-app/install.sh`, then use Files / `cmd-e` / `cmd-o` in the window.

## Driving it

- Not in the TUI box (macOS app). `herdr-app/e2e/run.sh --app-bin <Herdr binary> --proof DIR` is a smoke test of the main flows (about a minute) against a private app and a private core (its own home, XDG dirs and sockets), posting keys to that app's PID only. It writes `run.log`, `app.log` and screenshots into `DIR`. `--only <flows>` (comma-separated: picker, tree, preview, teardown) runs the setup and the first flow, then just those.
- Never run it against the person's own app home, core or daemons; never foreground a window; drop `HC_SCOPE` for every `hc` call.

## Gotchas

- Shipped layouts can't change content: the install uses or makes the person's copy (`<name>-copy`).
- `cmd-o` and `cmd-shift-e` are controller commands: they need the patched layout on screen.
- `pane.focus` fails on overlay terminals; dialogs take the keyboard.
