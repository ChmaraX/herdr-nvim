# Sidebar

A full-height nvim on one side of the herdr tab. One key toggles it, and each tab has its own nvim behind it that stays alive.

## Sub-features

- toggle: `prefix+e` opens a full-height pane and focuses it: about 50% wide the first time, then at the size the last sidebar closed with `prefix+e` had (in any tab), kept between 10% and 90% of the tab. Only a `prefix+e` close beside the tab saves it: closing the pane another way (herdr's close, `:qa`) keeps the size saved before. The app's nvim pane (`cmd-e`) does not remember its size yet (see `app.md` pair: waits for herdrdev/herdr-app#1247). Pressing it again closes the pane and restores the previous layout of the other panes. On a zoomed tab, opening unzooms it first and gives the same layout as on an unzoomed tab; closing does not zoom it again. If the tab's nvim is hung (holds its socket, answers nothing), opening fails within 10 s instead of hanging, and no second nvim is started for the tab.
- where it opens: `prefix+e` opens the tab's nvim in the git repo top of the focused pane's folder (herdr's `workspace_cwd`: the focused pane's live folder), else that folder (`src/aim.rs`, shared with the app's `cmd-e`). While open nothing moves it. Opened again from another folder, the running nvim is aimed there as its pane starts (`daemon::start_sidebar` → `aim::reaim` → `lua/herdr-nvim/aim.lua`): its cwd moves only while it is still the last aim (`g:herdr_nvim_folder`, set at spawn with `--cmd`) with no `:lcd`/`:tcd`, so a person's `:cd` stays; buffers are kept. Box: `tests/e2e/scenes/sidebar-open-where-you-are.sh` (a subfolder of repo B opens at B's top; prefix+e twice from a pane in A re-aims to A).
- position: `[sidebar] position = "right"` (default), `"left"`, `"top"` or `"bottom"` in `~/.config/herdr-nvim/config.toml`.
- per-tab nvim: each tab has its own hidden nvim. After close and reopen, the buffers, cursor and pending comments are still there. Two tabs can show different files.
- auto-cleanup: closing a tab or a workspace stops that tab's nvim and discards unsaved buffers. A hung nvim, or one still running 10 s after it was told to quit, is killed by its pid. After a herdr restart, tabs that come back reattach to their nvim, and nvims whose tab is gone are stopped.
- nvim config: `nvim_bin` sets the nvim binary (needs nvim ≥ 0.10). `nvim_env = ["NVIM_APPNAME=myapp"]` loads the user's config; without it the sidebar runs vanilla nvim. `:Herdr` and the default keymaps work either way.
- PATH: the tab's nvim gets herdr's PATH in its own order, with common install folders added only where missing: `/opt/homebrew/bin` and `/usr/local/bin` just before the first system folder (so they win over `/usr/bin` under a minimal PATH), `/usr/bin`, `/bin`, `~/.local/bin`, `~/.cargo/bin` and linuxbrew at the end (`src/path.rs`). So a version manager's `ruby`/`python3` (mise, asdf, pyenv shims) that comes before `/usr/bin` in the shell also comes first in the sidebar and the LSP servers it starts (#115). Box: `tests/e2e/scenes/sidebar-path-order.sh` (a `python3` shim in `/opt/box/bin`; `:!command -v python3` in the sidebar prints the shim).
- colors: like plain nvim in a terminal, the tab's nvim turns on `termguicolors` (24-bit colors) when `$COLORTERM` is `truecolor` or `24bit` where it starts, before the user's config, which can still turn it off. Without that claim it stays on 256 colors. A running nvim keeps its setting until `herdr-nvim daemons stop <tab>`. In the box: `nvim --server /tmp/herdr-nvim/w1_t1.sock --remote-expr '&termguicolors'` is `1` (herdr gives its panes `COLORTERM=truecolor`).

## How to get to it (user POV)

Press `prefix+e` in any pane of a tab. It works with one pane or many. Other panes are squeezed into the rest of the tab. Resize the sidebar like any herdr pane; it reopens at that size. To change the side or the nvim used, edit `config.toml`, then toggle.

## Driving it in the box

- Toggle: `Ctrl+B`, `Type "e"`, `Wait+Screen /nvim sidebar/`. The template is `smoke/sidebar.tape`.
- Without keys: `box exec <item> -- herdr plugin action invoke toggle --plugin chmarax.herdr-nvim` toggles in the focused pane.
- Layout: `box exec <item> -- herdr pane list`, then `herdr pane layout --pane <id>`. For several panes, split inside the tape before toggling: `Type "herdr pane split --current --direction down >/dev/null"`, `Enter`.
- Zoomed tab: split, then `Ctrl+B`, `Type "z"` (the tab title shows `Z`), then toggle. The scene `tests/e2e/scenes/sidebar-zoomed-tab.sh` (#88) checks nvim opens as the right half with both shells on the left, and that closing leaves the two shells, unzoomed.
- Position: write the config in the tape's hidden setup, before `herdr` (every record starts with no config). Use backticks so the quotes survive: ``Type `mkdir -p ~/.config/herdr-nvim && printf '[sidebar]\nposition = "left"\n' > ~/.config/herdr-nvim/config.toml` `` then `Enter`, start herdr, toggle.
- Size: with the sidebar open, from nvim `:silent !herdr pane resize --pane w1:p2 --direction right --amount 0.2` narrows it; toggle twice and `herdr pane layout` shows the same width. `tests/e2e/scenes/sidebar-remember-size.sh` (#82) checks this on the right; for left/top/bottom, change the config in `setup` and the resize direction (left grows a right sidebar; down shrinks a bottom one). The size lives in `<state dir>/sidebar-size` (box: `~/.local/state/herdr-nvim/sidebar-size`); delete it to get 50% again.
- Persistence: in the sidebar `:e src/greet.js`, move the cursor (`Type "2Gw"`), toggle twice, and check the statusline still shows the same file and position.
- Per-tab nvim and cleanup: `Type "herdr tab create --cwd ~/demo --focus >/dev/null"` in the pane, toggle there, then `box exec <item> -- /opt/herdr-nvim/bin/herdr-nvim daemons` lists one nvim per tab. `herdr tab close <tab-id>` or `herdr workspace close <id>` through `box exec` removes that nvim.
- Restart: `box exec <item> -- herdr server stop`, then `sh -c 'cd ~/demo && (setsid nohup herdr server >/dev/null 2>&1 &)'`. Restored tabs keep their nvim. To see orphans reaped, delete `~/.config/herdr/session.json` before restarting.
- NVIM_APPNAME: write `~/.config/myapp/init.lua` (for example `vim.g.mapleader=" "`), set `nvim_env = ["NVIM_APPNAME=myapp"]` under `[sidebar]`, toggle, then `:echo $NVIM_APPNAME g:mapleader`.

## Gotchas

- Look at the first frame. nvim should draw at full size right away, with no shell prompt and no echoed command in the pane.
- herdr answers a refused `pane move` (for example `reason: "zoomed_tab"`) with exit 0. herdr-nvim treats it as an error, so a refused move shows as a toggle error instead of a broken layout.
- A missing or malformed `config.toml` falls back to the defaults without an error. Invalid `nvim_env` entries are skipped; the warning is only in `herdr plugin log list`, never on screen.
- Stopping an nvim with unsaved edits (`daemons stop --force`) leaves a swap file. Within the same session (`--keep-session`) the next `:e` of that file stops at nvim's swap prompt and opens it `[RO]`. A fresh `box record` clears swap files.
- A hung nvim is easiest made with `kill -STOP` on the daemon (see `ops.md`, "Unresponsive daemon"). SIGCONT or force-stop it before toggling that tab again.
- `box exec <item> -- ps aux | grep …` runs the grep on the host. Prefer `herdr-nvim daemons`, or wrap the pipe in `sh -c`.
- The box has no network, so plugin managers in an NVIM_APPNAME config cannot install anything.
