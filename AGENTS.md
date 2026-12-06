# herdr-nvim

Neovim in [Herdr](https://herdr.dev): one nvim per tab beside the agents, a picker for the files the agent
touched, and review comments sent from nvim to an agent with their `file:line`.

It has two sides, served by one Rust binary (`herdr-nvim`) and one Lua plugin:
- **The TUI**: a herdr plugin (`herdr-plugin.toml`): `prefix+e` toggles a full-height nvim sidebar, `prefix+o`
  opens the picker. User guide: [TUI.md](TUI.md).
- **The Herdr app mod** (`herdr-app/`): the Files panel (a file tree with the tab's nvim), `cmd-o`, Preview.
  Recipe and install: [herdr-app/RECIPE.md](herdr-app/RECIPE.md).

## Where things are

- `src/`: the binary. `daemon/` (the hidden nvim per tab, its socket registry), `picker.rs`,
  `agentfiles/` (what the agent and its sub-agents touched, from each one's own log), `layout.rs` / `maneuver.rs` (the sidebar
  split), `app/` (the app mod's side: tree, preview, mermaid), `install/` (`herdr-nvim app-install`).
- `lua/herdr-nvim/`, `plugin/`: the nvim side: comments, the prompt sent to the agent, `:Herdr`.
- `herdr-app/mods/`: the app mod (JavaScript, Herdr's mod API). `herdr-app/e2e/`: its end to end on a Mac.
- `tests/*.rs`, `tests/test_*.lua`: cargo and Lua tests.
- `tests/e2e/`: the test box (Docker, Linux, offline): the real herdr TUI or the real Herdr app with this
  checkout's herdr-nvim.
- `.agents/skills/verify/`: how to reproduce a bug and prove a fix in the box, and `features/` (what each
  feature does for a user and how to drive it).

## What belongs here

- nvim next to the agents, and moving code between them: open what the agent touched, send it review comments.
- The same behaviour in the TUI and the app: nvim, file and agent logic goes in the binary or the Lua plugin,
  which both sides share; `herdr-app/mods/` holds the app's UI. Which Herdr is served is decided once,
  in `src/host.rs`.
- OS-specific code (Windows above all) stays in its own modules (`osfs.rs`, `winproc.rs`), not spread through
  callers.
- A change to a feature updates its `.agents/skills/verify/features/*.md` entry in the same commit.

## How to work here

- `just setup` enables the commit-message hook (`.githooks/commit-msg`).
- Follow the [verify skill](.agents/skills/verify/SKILL.md) to reproduce a bug or prove a fix.
- Conventional Commits for commits and PR titles: release-please makes the changelog and the version from them.

## How to verify a change

```sh
cargo fmt --check && cargo test
nvim --headless --noplugin -u NONE -l tests/run.lua
tests/e2e/box scene <item> <scene.sh> --run after   # what the user sees, in the real Herdr
```

- What the user sees: write a scene and run it with `box scene` ([tests/e2e/README.md](tests/e2e/README.md)).
  It starts a fresh copy of the real Herdr with this checkout, films it and checks it. It must fail on `main` and
  pass on your branch.
- Pick the scene's side with its `# side: app|tui` line: the side where the user meets the change
  (the pull-request skill lists what belongs to each).
- Code you didn't write (someone else's PR, a fork) runs only in the box: `box test`, `box typecheck`,
  `box scene`. The box has no network and mounts the worktree read-only.
- New tests check what a user sees, end to end. A bug fix gets a regression test only where the scene and the
  existing tests leave a gap.
- Without Docker: `herdr-app/e2e/run.sh` drives a private, hidden app on a Mac, for what only macOS shows (⌘ keys, menus) (trusted code only).

## Pull requests

Follow the [pull-request skill](.agents/skills/pull-request/SKILL.md) every time you open a PR or write its text:
the sections, and the before/after proof from `box scene`.
