# File picker

A popup that lists the files the agent touched. Typing searches the whole repo, and `⏎` opens the file in the sidebar.

## Sub-features

- opens at once: the popup (TUI) or dialog (app) shows as soon as the agent pane is found, and gathers the files in the background. Until they arrive the count says "loading agent files…"; typing already searches the repo, and `⏎` waits for a row rather than closing on nothing. If the agent has touched nothing, the count says "nothing yet: no session log, no git changes, no paths on the agent's screen" (or "agent files: <error>" if gathering failed), and typing still searches.
- default list: files the agent touched this session, newest first, with the cursor on the newest. Rows show a `new` badge for created files, green/red `+N -M` stats and an age (`now`, `2m`, `3h`). At most `picker.max_files` (20) rows. Sources are the agent's session (for Claude Code, with its sub-agents' transcripts, `<id>/subagents/agent-*.jsonl`), git changes (uncommitted, plus commits since the session started) and recent pane text. Files that were edited and then reverted rank lower.
- fuzzy search: typing searches every repo file (tracked plus untracked, respecting `.gitignore`) by path and name, not by contents. Multi-term and typo-tolerant. Agent-touched files rank first and matches are highlighted.
- keys: the list: `↑/↓`, `Ctrl+P/N`, `PgUp/PgDn`, `Home/End`, `Ctrl+A/E`, `Esc`/`Ctrl+C` (close).
- query caret: the query has a text caret, drawn as a reversed cell. `←/→` move it one character; `Alt` or `Ctrl` + `←/→` and `Alt+B/F` one word. `Backspace` (and `Ctrl+H`, which some terminals send for it) and `Delete` remove the character before or after it; `Alt` or `Ctrl` + `Backspace` and `Ctrl+W` the word before it, `Alt` or `Ctrl` + `Delete` the word after it. `Ctrl+U` deletes to the start (so from the end it still clears everything), `Ctrl+K` to the end. Typing inserts at the caret. Each side gets only what its terminal sends: in the Herdr app on macOS, Option+B/F may arrive as `∫`/`ƒ` and get typed, and Cmd chords never reach the picker; the Ctrl keys work everywhere.
- open at line: `⏎` closes the popup and opens the file in this tab's sidebar, at the line if one is known, and focuses the sidebar. A closed sidebar is opened; an open one is never toggled shut. If that fails (say the tab's nvim daemon is unresponsive: no answer within 10 s), a herdr notification titled "herdr-nvim" says why, and the finisher exits; it never hangs.
- frecency: an existing fff.nvim history is reused for ranking. `picker.frecency=false` turns this off.

## How to get to it (user POV)

Press `prefix+o` from the agent pane or from any pane in the same tab, the sidebar included. The popup is titled "open file" and shows "loading agent files…", then "N files" ("N matches" while searching) and the footer `↑↓ move · ⏎ open · ^U clear · esc close`.

## Driving it in the box

- Template: `smoke/agent.tape` with `smoke/agent.scenario.json`. pi edits `src/greet.js`, `Ctrl+B` `o` lists it, and `Enter` opens it in the sidebar. Wait for `/[1-9]\d* files/`, not the title: the count says "loading agent files…" for a moment after "open file" appears, and "nothing yet" means the agent's file is missing.
- In a scenario, the `write` tool gives the `new` badge and `edit` gives `+N -M`. Put `delayMs` on the last turn to open the picker while pi is still working; the files touched so far are already listed.
- Search: with the picker open, `Type "main"`. The counter switches to "N matches". `Ctrl+U` clears (from the end). Caret keys: `Left`, `Ctrl+W`, `Alt+Backspace`, `Ctrl+K`; assert the `› ` line in `$SCENE_SCREEN` (scene: `tests/e2e/scenes/picker-caret.sh`). For a large repo use `cd /work` instead of `~/demo`.
- `Enter` with the sidebar closed opens it. `Ctrl+B` `o` from inside the sidebar, `Down`, `Enter` swaps the file in the open sidebar.
- No agent: `Ctrl+B` `o` in a plain shell. Nothing appears; check `box exec <item> -- herdr plugin log list` for the reason.

## Gotchas

- The workspace needs a pane that herdr detects as an agent. In a plain shell the key does nothing visible; the plugin log says "no agent panes found". An agent that has touched nothing opens the picker with "nothing yet: …" in the count, and typing still searches the repo.
- Each touched file can appear twice in the list (once plain, once with `+N -M`), and "N files" counts both. Treat it as a known defect, not a recipe failure.
- When the sidebar is already open but another pane has focus, `Enter` loads the file but focus stays where it was (herdr 0.9.3 refuses to focus a non-agent pane).
- Only pi exists in the box by default. For Claude detection/session checks, opt in with `box exec <item> -- box-claude-setup`, run `claude` in the pane, and inspect with `box exec <item> -- box-claude-state`. The stand-in uses herdr's real Claude hook but a scripted transcript, not a real Claude model. herdr reports it as `agent: claude` with a session id. Its sub-agent writes `~/notes/plan.md` and edits `~/notes/todo.md`, outside the repo, so git can't list them: `Ctrl+B` `o` shows both only from the sub-agent transcript, `plan.md` with the `new` badge. App side: `tests/e2e/scenes/picker-claude-subagents.sh` (`cmd-o`; the app finds the session by path, and knows the agent only by its `7501` status report, so the scene wraps `claude` to print one). agy sessions cannot be tested, and codex sessions are not read at all.
- The box has no fff.nvim history, so frecency cannot be tested unless you seed one.
