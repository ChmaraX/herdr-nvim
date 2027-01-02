# herdr-nvim

[![CI](https://github.com/ChmaraX/herdr-nvim/actions/workflows/ci.yml/badge.svg)](https://github.com/ChmaraX/herdr-nvim/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ChmaraX/herdr-nvim)](https://github.com/ChmaraX/herdr-nvim/releases)
[![License](https://img.shields.io/github/license/ChmaraX/herdr-nvim)](LICENSE)

Neovim, built into your [herdr](https://herdr.dev) workspace: a persistent
nvim sidebar one key away, with quick access to the files your agent works on.

> Using the **Herdr desktop app**? Its guide is the [README](README.md).

https://github.com/user-attachments/assets/9a6092b4-6851-4e47-a4b7-d09fda1f5121

> **Pairs well with**
> - [herdr-gitview](https://github.com/ChmaraX/herdr-gitview): review, stage, and commit agent changes
> - [pi-declutter](https://github.com/ChmaraX/pi-declutter): see what the agent did at a glance

## Features

- **Full-height nvim sidebar, one key to toggle.** Your panes move into the
  left half, and nvim takes the right. Toggle it off, and herdr restores the
  original layout. Each tab keeps its own persistent nvim, so buffers, cursor,
  and pending annotations survive the toggle.
- **Fuzzy file picker.** It opens on the files your agent and its sub-agents worked on
  (newest first, with diff stats). Type to fuzzy-search the whole repo. `⏎`
  opens the file in the sidebar at the right line.
- **Code annotations you send to the agent.** Comment lines or a selection
  like a code review. Then send them all to any agent in the workspace (pi,
  claude, codex), with file:line and git context.
- **Inline file:line references.** Drop `path:12-20` into the agent's input
  mid-sentence.

## Requirements

nvim ≥ 0.10 · herdr ≥ 0.7.5.

## Install

One command installs it; run it again to upgrade:

```sh
curl -fsSL https://raw.githubusercontent.com/ChmaraX/herdr-nvim/main/install.sh | sh -s -- --tui
```

`--uninstall` takes it out.

Both halves come from this repo:

**1. The herdr plugin** (sidebar + picker; `install.sh --tui` runs this):

```sh
herdr plugin install ChmaraX/herdr-nvim
# or, for a local checkout: herdr plugin link /path/to/herdr-nvim
```

On Windows, run `herdr plugin install` yourself (`install.sh` is for macOS
and Linux), and `herdr plugin update chmarax.herdr-nvim` to upgrade; open
sidebars can stay open. It downloads the prebuilt x64 binary, so it needs no Rust. On
Windows on ARM, or for a release without a Windows binary, it builds from
source instead, which needs Rust 1.89 or newer ([rustup](https://rustup.rs)) and the MSVC
build tools: any Visual Studio or Build Tools for Visual Studio with
"Desktop development with C++".

Bind keys to the two actions in `~/.config/herdr/config.toml` (herdr binds
none by default):

```toml
[[keys.command]]
key = "prefix+e"
type = "plugin_action"
command = "chmarax.herdr-nvim.toggle"
description = "nvim sidebar"

[[keys.command]]
key = "prefix+o"
type = "plugin_action"
command = "chmarax.herdr-nvim.pick-file"
description = "open file from agent output"
```

**2. The nvim plugin** (annotations), with your plugin manager (e.g. lazy.nvim):

```lua
{ "ChmaraX/herdr-nvim", opts = {} }
```

## The sidebar

`prefix+e` toggles it. Each tab gets its own nvim, backed by a headless
daemon that survives the toggle. Two tabs can show two different files in two
sidebars. When you close and reopen a sidebar, it loses nothing.

### Where nvim opens

`prefix+e` opens nvim where you are: in the git repo of the focused pane's
folder (its top, whichever subfolder you `cd`'d into), else in that folder
itself. While it is open, nothing moves it: focusing another pane or a `cd`
leaves it where it is. Press `prefix+e` twice from a pane in another folder
and nvim, still the same nvim with its buffers, moves there, unless you moved
it yourself with `:cd` (or a window has its own `:lcd` / `:tcd`): then it
stays. The Herdr app's `cmd-e` follows the same rule.

It first opens at half the tab. Resize it like any herdr pane, and it reopens
at the size it had when you last closed one with `prefix+e` (as a share of
the tab, the same in every tab, between 10% and 90%).

A daemon lives as long as its tab. Closing the tab (or its whole workspace)
stops that nvim right away, along with its LSP servers; unsaved buffers in it
are discarded. Daemons survive a herdr restart, so restored tabs reattach to
their nvim; any whose tab did not come back are reaped when herdr starts.

To see which tab each hidden nvim belongs to and how much memory it (with its
LSP servers) holds, run `herdr-nvim daemons` (`--json` for machine-readable
output). The listing ends with the commands to free them:

```text
TAB       WORKSPACE / TAB   RAM      UP       STATE
w26:t2    novu / api        1.4 GB   3h 31m   alive · 2 unsaved
w26:t5    novu / web        612 MB   12m      alive
w9:t1     —                 180 MB   2d 4h    orphaned

3 daemons · 2.2 GB total
stop one: herdr-nvim daemons stop w26:t2   (--force discards unsaved work)
stop all: herdr-nvim daemons stop --all
orphans:  herdr-nvim daemons stop --orphans   (safe: their tabs are gone)
```

`daemons stop <tab>` refuses a daemon with unsaved buffers or pending comments
unless given `--force`; `--orphans` stops the daemons whose tab is gone.

A daemon whose nvim stops answering (a plugin stuck in a loop, say) shows as
`unresponsive`. The listing gives every daemon 5 s to answer, all of them at
once, so a hung one never holds it up. herdr-nvim never waits on one forever
either: toggling the sidebar or opening a file in that tab fails instead (a
picked or clicked file says so in a notification): after 10 s when the daemon
was already hung. One that hangs halfway through an open can take up to 27 s,
the sum of the time limits of the steps involved (10 s + 10 s + 2 s + 5 s),
not a measured time. A daemon that is only waiting for input — a half-typed
command, a prompt — is sent `<C-\><C-n>` and asked once more, and answers
again. No second daemon is started over a hung one. It can only be killed, so
a plain `daemons stop <tab>` refuses it; `daemons stop <tab> --force` kills it
(unsaved work in it is lost), and so does closing its tab. A daemon that has
not exited 10 s after being asked to quit is killed the same way. Killing one
is not supported on Windows yet: end its `nvim.exe` by hand. A daemon that
died without cleaning up shows as `stale`; any stop removes it. One that
answers with an error shows as `error`, with the reason; no stop touches it,
while the other daemons are listed and stopped as usual.

The next toggle in that tab starts a fresh nvim.

## The file picker

`prefix+o` pops a fuzzy file picker. It has two modes:

- **Default view (no query):** the files the agent and its sub-agents
  worked on. They come from the session herdr's integration reports for the
  pane (`agent_session`: pi, Claude Code, Codex, Antigravity), read for the
  calls that worked: created (`new`), edited (`+N -M`, opening at the first
  changed line), edited and changed back (dimmed), read. Then, under `git`,
  changes no agent's log names. Claude Code's sub-agents are marked
  `↳name`. For agents with no session herdr knows, it lists the paths on
  the pane's screen instead. The cursor starts on the first row, so `⏎`
  opens it with no typing.
- **Typing:** fuzzy matches across the **whole repo**, ranked best first.
  This includes every file that `git ls-files` reports, and it honors
  `.gitignore`. The match is on the path and filename, not the file contents.

The repo-wide tier is served by [fff-search](https://crates.io/crates/fff-search)
(fff.nvim's core matcher): multi-term queries (`cargo toml`), typo
tolerance, and frecency ranking. If a fff.nvim frecency database exists at
`stdpath("cache")/fff_nvim` (`~/.cache/nvim/fff_nvim`; `%TEMP%\nvim\fff_nvim` on Windows), the picker reuses it read-only (it copies the DB
to a temp dir and opens the copy; your database is never opened, locked, or
written) so files you actually open often rank higher. Set `frecency =
false` to skip the DB reuse. The agent-touched session tier always ranks
first and uses its own matcher regardless.

Each row shows:

- the path, relative to the agent's cwd
- `↳name` for a sub-agent's file
- a `new` badge for files the agent created
- green/red `+N -M` diff stats for uncommitted changes
- `git` for a change no agent's log names
- a relative touched-age (`2m`, `3h`)

If you start the picker from a non-agent pane (for example, the sidebar
itself), it reads the agent in the same tab. So it searches the repo that
you see.

The default view shows the latest `max_files` entries (20). A typed query is
uncapped.

## Annotations

Each action has a default keymap and a `:Herdr` subcommand (subcommands
tab-complete):

| Keymap | Command | Action |
| --- | --- | --- |
| `<leader>ac` | `:Herdr comment` / `comment_selection()` | comment the current line / selection; visual `v` keymaps using `comment_selection()` send only that span (the command also takes whole-line ranges: `:5,10Herdr comment`) |
| `<leader>al` | `:Herdr list` | list comments (float): hover to jump, `⏎` edit, `d` delete |
| `<leader>as` | `:Herdr send` | paste all comments into the agent's input |
| `<leader>aS` | `:Herdr submit` | send all comments to the agent (auto-submits) |
| `<leader>ai` | `:Herdr ref` | reference the current line / selection at the agent's cursor (also takes a range: `:5,10Herdr ref`) |

Keymaps are on by default (prefix `<leader>a`) and never override a map you
already set. To bind your own, set `keymaps = false` and map the command:

```lua
require("herdr-nvim").setup({ keymaps = false })
vim.keymap.set("n", "<leader>ac", "<CMD>Herdr comment<CR>", { desc = "Comment" })
vim.keymap.set("x", "<leader>ac", function() require("herdr-nvim").comment_selection() end, { desc = "Comment" })
```

Or call the Lua API directly (`comment_line`, `comment_selection`,
`comment_range(s, e)`, `list_comments`, `send_all{ submit = false|true }`,
`ref_line`, `ref_selection`, `ref_range(s, e)`).
See `:help herdr-nvim` for the full reference.

Sending skips the picker when the target is obvious: the lone agent in the
workspace, or the single agent sharing this tab (the sibling pane). The picker
only appears when two or more agents could plausibly be meant.

## References

`<leader>ai` (or `:Herdr ref`) drops just `path:12-20` into the agent's input,
so you can mention code mid-sentence. It never submits.

Comments are ephemeral by design: in-memory only, extmark-tracked (they follow
your edits), cleared after a successful send. The sent prompt includes each
comment's file:line plus the repo and branch, so the agent has context.

For a pending-comment indicator (`● 3`) in your statusline:
`require("herdr-nvim").statusline()`.

## Config

Two small config surfaces, one per half:

**nvim side** — `setup{}` opts:

```lua
require("herdr-nvim").setup({
  prefix = "<leader>a",     -- keymap prefix
  keymaps = true,           -- set false to define your own
  clear_after_send = true,  -- comments are ephemeral by design
})
```

**herdr side** — `~/.config/herdr-nvim/config.toml` (optional; missing or
malformed files fall back to these defaults):

```toml
[sidebar]
nvim_bin = "nvim"     # binary used to spawn the per-tab nvim daemon
nvim_env = []         # env overrides for that nvim, applied to the daemon,
                      # the sidebar window, and open-file clients. For
                      # example, nvim_env = ["NVIM_APPNAME=myapp"] runs the
                      # sidebar under the config in ~/.config/myapp instead
                      # of vanilla nvim (replace myapp with your app name).
position = "right"    # right (default), left, top, or bottom

[picker]
scan_lines = 300    # pane lines scanned by the fallback text-scrape
max_files = 20      # session entries shown before you type a query
                    # (a typed query fuzzy-searches the whole repo, uncapped)
frecency = true     # let fff reuse stdpath("cache")/fff_nvim (read-only copy)
```

If your normal nvim config lives under a custom `NVIM_APPNAME` (any name you
launch `nvim` with — e.g. a distro or your own config directory), set
`sidebar.nvim_env = ["NVIM_APPNAME=myapp"]` so the sidebar's daemon and window
run that configuration too. Without it the sidebar is vanilla nvim. The daemon
still injects this plugin's lua over runtimepath after your config loads
(VimEnter fallback), so annotations work under any appname.

Colors: the sidebar's nvim has no terminal of its own, so it does what nvim does
for one: if `$COLORTERM` is `truecolor` or `24bit`, it turns on `termguicolors`
before your config loads (`set notermguicolors` in your config still wins).
A tab's nvim keeps its setting until you restart it: `herdr-nvim daemons stop <tab>`.

## Troubleshooting

```sh
herdr-nvim doctor                     # live checks: splits, toggle, daemon, remote-ui
herdr-nvim doctor --with-agent claude # also verify agent registration
```

Doctor runs labeled checks in a scratch workspace and always removes them
afterward. The most common failure is `daemon-healthy` FAIL: the nvim daemon
did not start. Make sure that `sidebar.nvim_bin` points at a working nvim ≥
0.10. The picker writes its errors to `finisher.log` in the state folder.

If the sidebar does not start, its pane says why and waits for Enter (herdr
closes a plugin pane the moment it exits, so an error would otherwise flash
by). The most common one is `nvim` not being found: herdr hands plugin panes
the PATH of the herdr server process, which is not necessarily yours — a
server started from a systemd unit, or over SSH, inherits a minimal PATH
without your Homebrew prefix. Either set an absolute path:

```toml
[sidebar]
nvim_bin = "/home/linuxbrew/.linuxbrew/bin/nvim"  # your Homebrew prefix
```

or start the herdr server from a shell whose PATH has `nvim` on it. The plugin
adds the common Homebrew prefixes (including Linux's) to that PATH where
missing, so a Homebrew-installed nvim is found either way. The PATH's own order
is kept, so an older nvim on it can come first; `nvim_bin` overrides that.

## Tests

```sh
just ci    # cargo fmt + cargo test + headless Lua suite
```
test
