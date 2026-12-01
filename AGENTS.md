# herdr-nvim

Neovim in [Herdr](https://herdr.dev): one nvim per tab beside the agents, a picker for the files the agent
touched, and review comments sent from nvim to an agent with their `file:line`. It has two surfaces, served by
one Rust binary (`herdr-nvim`) and one Lua plugin:
- **The TUI**: a herdr plugin (`herdr-plugin.toml`): `prefix+e` toggles a full-height nvim sidebar, `prefix+o`
  opens the picker. User guide: [TUI.md](TUI.md).
- **The Herdr app mod** (`herdr-app/`): the Files panel (a file tree with the tab's nvim), `cmd-o`, Preview.
  Recipe and install: [herdr-app/RECIPE.md](herdr-app/RECIPE.md).

## Where things are

- `src/`: the binary. `daemon/` (the hidden nvim per tab, its socket registry), `picker.rs`, `candidates.rs`,
  `sessions.rs` (what the agent touched, from its session files), `layout.rs` / `maneuver.rs` (the sidebar
  split), `app/` (the app mod's side: tree, preview, mermaid), `install/` (`herdr-nvim app-install`).
- `lua/herdr-nvim/`, `plugin/`: the nvim side: comments, the prompt sent to the agent, `:Herdr`.
- `herdr-app/mods/`: the app mod (JavaScript, Herdr's mod API). `herdr-app/e2e/`: its macOS end to end.
- `tests/*.rs`, `tests/test_*.lua`: cargo and Lua tests. `tests/e2e/`: the test box (Docker, the real TUI).
- `.agents/skills/verify/`: how to reproduce a bug and prove a fix in the box, and
  `features/` (what each feature does for a user and how to drive it).

## What belongs here

- nvim next to the agents, and moving code between them: open what the agent touched, send it review comments.
- The same behaviour in the TUI and the app: nvim, file and agent logic goes in the binary or the Lua plugin,
  which both surfaces share; `herdr-app/mods/` holds the app's UI. Which Herdr is served is decided once,
  in `src/host.rs`.
- OS-specific code (Windows above all) stays in its own modules (`osfs.rs`, `winproc.rs`), not spread through
  callers.
- A change to a feature updates its `.agents/skills/verify/features/*.md` entry in the same commit.

## How to work and verify

```sh
cargo fmt --check && cargo test                               # Rust (what CI runs, with the Lua suite)
nvim --headless --noplugin -u NONE -l tests/run.lua           # Lua
tests/e2e/box scene <item> <scene.sh> --run after             # what the user sees, in the real TUI or app
```

- The box ([tests/e2e/README.md](tests/e2e/README.md)) builds herdr-nvim from a worktree, offline, the
  worktree read-only, with both sides (`box sides`): `tui` (real herdr, pi on a scripted mock LLM) and `app`
  (the real Linux Herdr app on a virtual display, the mod installed by `herdr-app/install.sh`). `box scene`
  films a scene in a fresh box and checks it; `box test` and `box typecheck` run the suites in it.
- **Pick the side** with the scene's `# side:` line: `app` for the app mod (`herdr-app/`, the Files tree,
  Preview, `cmd-o`, `--app` installs), `tui` for the herdr plugin (sidebar, picker, comments in herdr).
  Shared code (`src/`, `lua/`): the side the issue was reported on. Examples: `tests/e2e/scenes/`.
- **Code you didn't write (someone else's PR, a fork) runs only in the box**, never on your machine.
- New tests check what a user sees, end to end; a bug fix gets a regression test only where the box scene and
  the existing tests leave a gap. Follow the [verify skill](.agents/skills/verify/SKILL.md).
- macOS-only app behaviour: `herdr-app/e2e/run.sh` (macOS, trusted code only).
- Conventional Commits for commits and PR titles (`.githooks/commit-msg`; `just setup` enables it).

## Pull requests

Follow the [pull-request skill](.agents/skills/pull-request/SKILL.md): the PR text, and the before/after clips
from `box scene`.
