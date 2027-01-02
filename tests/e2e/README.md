# box: isolated end-to-end test box for herdr-nvim

Run by hand or by agents (see `.agents/skills/verify/`); CI does not run it.

A box is one Docker container that runs the real stack, offline, with both of herdr-nvim's **sides**:

- **tui**: herdr-nvim as a herdr TUI plugin (`herdr-plugin.toml`), in the real herdr TUI, driven and filmed with VHS.
- **app**: herdr-nvim's Herdr desktop app mod (`herdr-app/`), in the real Herdr app on a private virtual X display (Xvfb), driven with real clicks and keys and filmed from the app's own frames.

`box sides` prints them. `up`, `sync`, `test` and `typecheck` are the same for both: one box, one build, the whole test suite. Only `box scene` picks a side, the one the scene names. What the box holds:

- **herdr**: the official Linux release binary (the tui side).
- **the Herdr app and herdr-core**: their official Linux releases (the app side), rendering on the CPU (Mesa).
- **herdr-nvim**: built from the worktree you pass in, then linked with `herdr plugin link`.
- **pi**: the coding agent, with herdr's pi integration installed. pi talks to a local **mock LLM** that replays a script. It costs nothing and gives the same result every run.
- **VHS**: types keys into a real terminal and records GIF/PNG proof.

Use it to reproduce a bug and to verify a fix.

**Dependencies follow the worktree:** `box up` runs on `hnv-box:deps-<hash>` (12 hex of the worktree's `Cargo.toml` + `Cargo.lock`); when that lockfile differs from main's, the first `up` builds it once (main's image + its crates, only those two files as context) and prints the time.
Main's own lockfile and every later `up` build nothing; main's deps image and the 4 newest others are kept, older ones pruned.

**Isolation:** the box runs with `--network none` and holds no credentials. The worktree is mounted read-only at `/work`; no folder of the host is writable in the box. What is kept comes out by `docker cp`, and only plain files of it stay (`box: left out, not a plain file: …` names the rest). You run git on the host. Several boxes can run at once; each has its own herdr server, its own cargo target volume and its own proof directory. Boxes carry the Docker label `hnv.box=1`; `box down`/`ls` only touch containers and volumes with that label.

**Code you did not write (external PRs) never runs on the host.** Build and test it only in the box: `box test <item>` (see below), and record tapes with `box record`. Do not run its `cargo test`, `cargo build` or lua tests on your machine.

## Commands

```sh
B=~/projects/herdr-nvim/tests/e2e/box
$B build                                    # build image hnv-box:latest (~8 min cold)
$B up issue-42 <worktree> [--scenario f.json]  # start the box, build herdr-nvim, start herdr
$B sides                                    # the sides a scene can start: app, tui
$B scene issue-42 my-scene.sh --run before  # fresh box, the scene's side, setup, play (filmed), check: see Scenes
$B record issue-42 my.tape --run before     # run a tape; outputs go to <proof>/before/
$B record issue-42 my.tape --run before --replace  # deliberately overwrite a run
$B test issue-42                            # cargo test + lua tests, inside the box
$B typecheck issue-42                       # what CI checks before the tests: cargo fmt --check
$B doctor issue-42                          # read-only health check for stale/broken boxes
$B scenario issue-42 other.json             # swap the mock LLM script
$B exec issue-42 -- herdr pane list         # run any command in the box
$B shell issue-42                           # interactive shell in the box
$B reset issue-42                           # fresh container (herdr/pi state, ~/demo); rebuilds herdr-nvim
$B sync issue-42                            # the same as reset (/work is live; this rebuilds from it)
$B logs issue-42                            # build, herdr, mock-LLM and vhs logs
$B ls                                       # list boxes
$B down issue-42                            # remove the box (proof is kept)
$B versions                                 # versions baked into the image
```

Proof goes to `~/.cache/hnv-box/<item>/` (set `HNV_BOX_PROOF_DIR` to use another root). `/proof` inside the box is the box's own folder; `up`, `reset`, `record`, `scene`, `logs` and `down` copy its logs here, and `record` what the tape made:

- `<run>/` for each `box record … --run <run>` (for example `before/` and `after/`), holding:
  - every output the tape produces (paths in the tape are relative to this dir)
  - `tapes/`: the tape as recorded, plus `_start.tape`
  - `.worktree-rev`: the worktree commit at record time, with `(dirty)` if it had uncommitted changes
  - `versions.txt`: herdr, pi, nvim and tool versions of the image
  - `scenario.json`: the mock LLM scenario used for the run (the default scenario if no custom one was set)
  - `git-diff-head.patch` and `untracked-files.txt` when `--allow-dirty` records dirty `before`/`after` proof
- Without `--run`, the same files land in the proof dir itself (a second record of the same tape overwrites the first).
- Existing run dirs are refused unless `--replace` is passed. Runs are transactional: a failed `--replace` leaves the previous run dir and stamp untouched.
- Proof runs named `before` or `after` require a clean worktree unless `--allow-dirty` is passed. Exploratory run names stay allowed.
- `.worktree-rev` and `versions.txt` at the top level: rewritten by `up`, `reset` and successful `record` runs.
- `logs/`: box-start, cargo build, herdr, mock LLM, `vhs-<run>-<tape>.log`, `test-*.log`
- `scenario.json`: the active scenario for the box; absent means the default scenario applies

The box builds the release profile without LTO (`CARGO_PROFILE_RELEASE_LTO=false` in the image): the same code as the shipped binary, rebuilt in about 15 s instead of 5 min.

After you edit the worktree on the host, run `box reset <item>`, or just `box record`. Both recreate the runtime container and rebuild herdr-nvim; `box reset` uses the same fresh-container path as a default recording. `box record --keep-session` keeps state but rebuilds when the worktree revision changed. Only the herdr-nvim crate is compiled (about 15 s); dependencies are precompiled in the image.

**One verb at a time a box.** A verb that finds the box in use by another run (`scene`, `record`, `test`, `typecheck`, `sync`/`reset`, `down`) prints `box: busy: …` and exits 75, changing nothing. The lock is `$HNV_BOX_PROOF_DIR/_locks/<item>`, a link whose target names the holder; a holder whose process is gone frees it.

## Scenes

A scene is the one check and the one proof of a change the user can see: the same `scene.sh` runs on `main` (it must fail, with a `FAIL` line naming the bug) and on the fix (it must pass), and its two clips are the before/after. The issue factory runs every item this way. One example a side:

- tui: [`scenes/sidebar-zoomed-tab.sh`](scenes/sidebar-zoomed-tab.sh) (#88: the sidebar on a zoomed tab), and [`scenes/comment-empty-line.sh`](scenes/comment-empty-line.sh) (#58).
- app: [`scenes/preview-font-size.sh`](scenes/preview-font-size.sh) (#74: the Markdown preview's text size), and [`scenes/comments-own-nvim-app.sh`](scenes/comments-own-nvim-app.sh) (#91: comments from your own nvim, submit, paste and ref), and [`scenes/claude-session-by-pid.sh`](scenes/claude-session-by-pid.sh) (#97: two Claude agents in one folder, `cmd-o` lists each one's own files).

```sh
$B scene issue-42 my-scene.sh --run before [--replace] [--allow-dirty]
# scene: ~/.cache/hnv-box/_scenes/issue-42/before (exit 1)
```

**Pick the side.** A scene names its side in a line near its top: `# side: tui` (the bug is in the herdr TUI plugin: the sidebar, the picker, comments in a herdr pane) or `# side: app` (the bug is in the Herdr app mod: the Files tree, the app's nvim pane, Preview, `cmd-o`, the install with `--app`). Code shared by both (`src/`, `lua/`) shows on either: pick the side the issue was reported on. A scene with no side line, or another side, exits 2 with `scene: name the side (# side: app|tui)`.

`box scene` recreates the box (herdr-nvim rebuilt from the worktree, a clean `~/demo`, the herdr server up, the X display up), starts only that side, then runs `scene.sh` in it, one part at a time, each as `bash scene.sh <part>` in `~/demo`:

| Part | Does | Exit |
|---|---|---|
| `setup` | builds the state with shell commands (files in `~/demo`, a config). app: also `app <verb>`s (a space, cmd-e, a file opened). Not filmed. | non-zero: the run is broken, not the bug |
| `play` | what the user does, filmed. tui: **prints** VHS commands. app: **runs** `app` input verbs. See each side below. | |
| `check` | reads the real state after `play` and prints `FAIL <what the user sees that is wrong>` and exits 1, or exits 0. | 0 or 1 |
| `crop` | optional: `width:height:x:y` of the clip (tui: of the 1400×800 tape; app: of the 1280×820 window). | |

The exit of `box scene` is `check`'s. Exit 3 means there is no verdict: setup failed, the box did not build, the app did not start or the mod did not install, `play` stopped or ran over, or `check` hung. So **in `play`, wait only for what shows with and without the bug**; seeing the bug's result is `check`'s job.

### The tui side

`play` prints VHS commands (`Ctrl+B`, `Type "e"`, `Enter`, `Wait+Screen /re/`, `Sleep 1s`). They run filmed after the hidden [`smoke/_start.tape`](smoke/_start.tape): herdr attached, the shell in `~/demo`. The sidebar pane is crop `590:770:810:30`.

What `check` can read: `$SCENE_SCREEN` (the last frame as text: what the user saw), the sidebar's nvim (`nvim --server /tmp/herdr-nvim/w1_t1.sock --remote-expr …`; an nvim stopped at a hit-enter prompt answers nothing, so read the screen first, and wrap it in `timeout`), `herdr pane list` / `herdr pane read`, `box-agent-input`, files. It may write extra proof to `$SCENE_OUT`. Wait for the sidebar's nvim (`Wait+Screen /\[No Name\]/`), not its pane title, before typing into it: keys sent before nvim attaches are lost.

### The app side

Before `setup`, `box scene` starts a fresh private Herdr app (its own home, core session, XDG and daemon folders, zoom 1, a 1280×820 window) and installs the mod with the worktree's own `herdr-app/install.sh` and the binary the box built. The app shows no space yet. `play` runs `app` verbs and is filmed at 12 fps from the app's own frames (`herdr-app shot`), with the pointer drawn in; it may take up to 60 s. Everything is the `app` helper on the scene's `PATH` (`app help` lists it):

- **Drive:** `app space <folder>`, `app do <command>` (`mod.open:herdr-nvim` is cmd-e, `herdr-nvim.reveal` cmd-shift-e, `herdr-nvim.pick` cmd-o), `app files` (the Files button), `app open <file>` (a click in the tree), `app swap [file]` (the pane header's Preview / Source), `app settings '<json>'` (the app's settings, e.g. `{"font_size": 24}`), `app hc …`.
- **Input:** real X events in the window's pixels: `app move|click|drag|scroll|type|key`, `app sequence '<json>'` (one connection, so hover survives), `app spec` (`herdr-app/e2e/keys.py`'s specs). Linux binds keys.json's `cmd-` to Super: `app key e Super_L` is cmd-e.
- **Read:** `app tab`, `app nvim` (the tab's nvim pane, when one shows), `app eval '<vim expr>'` (in the tab's nvim daemon), `app preview` (the file the preview shows), `app panel` (`hidden`, or `files`), `app dialog` (a card is open), `app screen <terminal>`, `app status|ls`, `app shot <png>` (then ImageMagick's `convert` for what only the pixels show), `app until '<cond>' [secs]`, `app log`.

The readers are `herdr-app/e2e/lib.sh`'s and `probe.py`'s, the macOS run's own (`herdr-app/e2e/run.sh`), from the checkout that runs `box scene`. Input is `image/app/x11input.py` and filming `image/app/record.py`, both adapted from herdr-app's `scripts/sandbox` (Apache-2.0), as in herdr-chat's box. The app side's run dir also holds `clip.webp`, `setup.png`, `check.png`, `end.png` and `app.log`. The first nvim pane brings the "nvim is ready" card: close it in `setup` (`app key Escape`) unless the scene is about it.

### The run dir

`$HNV_BOX_PROOF_DIR/_scenes/<item>/<run>/` (the box has no access to it):

- `.worktree-rev`, `versions.txt`, `scene.sh` (the scene as run), `git-diff-head.patch` when the worktree was dirty
- `box/run.log`: the parts' output, with check's `FAIL` line
- `box/clip.mp4`: `play`, filmed (cropped by `crop`)
- tui: `box/screen.txt` (the last frame as text), `box/scene.tape` (the tape that ran), `box/vhs.log`; app: the files above; both: `box/box-start.log`

`--run before` and `--run after` refuse a dirty worktree unless `--allow-dirty`; an existing run dir is refused unless `--replace`. What the box wrote comes out by `docker cp`; only plain files are kept.

## Health checks

Run `box doctor <item>` first whenever a box behaves strangely or proof might be stale. It prints one line per check and exits non-zero for failures:

- container exists and is running;
- `/work` is mounted and the host HEAD matches `<proof>/.worktree-rev` and the commit the box last built (`/proof/.last-build-rev` in the box);
- the box was made by this version of the script (if not, `box sync` makes it anew);
- herdr server is running;
- herdr-nvim is linked from `/opt/herdr-nvim`;
- mock LLM `/health` answers;
- container disk has at least 2G free (warning only).

Each failing line includes the command to recover, usually `box reset <item>` or `box exec <item> -- box-start`.

## In-box verification helpers

These commands are on PATH inside the box. Call them from a tape (as the user's shell would), or with `box exec <item> -- …` after a `box record … --keep-session` run: herdr only has panes while a client session is attached, so right after `box up` there is nothing to click.

- Link click: `box-click-link --pane w1:p1 --text 'https://example.com/index.html'` (or `--row ROW --col COL`, 0-indexed viewport cells). With `--text` it clicks the last visible match, skipping its own command line, and fails unless herdr reports exactly that URL. It calls herdr's `pane.link.activate` API and prints compact JSON for `{url, handled}`, the plugin handler/exit code if one ran, and the clicked cell. `handled:false` with `plugin_handler:null` means herdr will use its default browser path.
- Agent input: `box-agent-input` prints the last prompt pi sent to the mock LLM from `/proof/logs/mock-llm.jsonl`.
- Claude stand-in: opt in with `box exec <item> -- box-claude-setup`, then run `claude` in a herdr pane. The stand-in uses herdr's real Claude hook and writes a scripted Claude transcript: a parent session reads `src/greet.js`, delegates to a sub-agent, and the sub-agent writes `~/notes/plan.md` and edits `~/notes/todo.md`. Like Claude Code, it records its session in `~/.claude/sessions/<pid>.json`. `box-claude-state` dumps the detected Claude session, transcript paths, touched files and picker handoff candidates.

## Running the tests

`box test <item> [cargo|lua]` runs `cargo test --locked --offline` and `nvim --headless --noplugin -u NONE -l tests/run.lua` inside the box. Logs go to `logs/test-cargo.log` and `logs/test-lua.log`; the exit code is non-zero if either fails. Each failing test prints one line on stdout, `✖ <name> (<duration>)` (cargo's `module::test` names, the lua test's name); a suite that fails without naming a test (a build error) is one `✖ cargo test: did not build` line.

`box typecheck <item>` runs what CI checks before the tests: `cargo fmt --check` (CI runs no clippy). It only reads `/work`, so it takes under a second.

It copies `/work` to a writable snapshot (`~/test-src` in the box, with a fresh one-commit git repo) and builds into `/cargo-target/test`. A plain `box exec <item> -- sh -c 'cd /work && cargo test --offline'` does not work: `/work` is read-only (some tests write under `target/`) and, for a git worktree, `/work/.git` points at a host path, so git-based tests fail. The lua tests alone also run straight from `/work`: `box exec <item> -- sh -c 'cd /work && nvim --headless --noplugin -u NONE -l tests/run.lua'`. The first `box test` compiles the debug dependencies (about 2 min); later runs are incremental.

## Writing a tape

A tape is a [VHS](https://github.com/charmbracelet/vhs) script.

- Paths in `Output`, `Screenshot` and `Source` are relative to the run directory (`<proof>/<run>/`, or the proof dir without `--run`).
- Every `box record` starts from a fresh runtime container with a fresh herdr session, fresh herdr-nvim state, no pi sessions, a clean `$HOME`, and a clean `~/demo`. Only the cargo target volume/build cache is kept. Pass `--keep-session` to continue from the previous state.
- herdr's prefix is `ctrl+b`. herdr-nvim's keys are bound as its README says: `prefix+e` toggles the sidebar, `prefix+o` opens the file picker.
- Start with `Source tapes/_start.tape` right after `Output`. It sets the size and font, then (hidden) starts herdr and runs `cd ~/demo` (a small git repo) in its pane; herdr's first workspace opens in `$HOME`. It ends hidden, so add `Show` after it (and after any extra hidden setup). `box record` copies `smoke/_start.tape` into `<run>/tapes/` next to your tape; a `_*.tape` next to your tape overrides it.
- Wait for screen text (`Wait+Screen /regex/`), not fixed sleeps. Keep a short `Sleep` before each `Screenshot` and at the end: the drawn frame lags the text.

```
Output repro.gif
Source tapes/_start.tape
Show
# prefix+e: toggle the nvim sidebar
Ctrl+B
Type "e"
Wait+Screen /nvim sidebar/
Sleep 500ms
Screenshot repro.png
Sleep 1s
```

Smoke tests in `smoke/` (box health check after a rebuild, and templates for new tapes):

- `_start.tape`: the shared start that every tape sources.
- `sidebar.tape`: toggles the sidebar.
- `agent.tape` with `agent.scenario.json`: pi edits a file, the picker shows it, and the file opens in the sidebar.
- `agent-choice.tape`: two agents in two tabs; sending comments picks this tab's agent without asking. The tape checks the prompt landed in tab 1's pi; its header has the `box exec` command that shows tab 2's pi got nothing.
- `journey.tape` with `journey.scenario.json`: the core loop. pi edits, picker, sidebar, comment, send to pi, pi replies. The tape checks the review prompt (`src/greet.js:5-7`, the comment, the closing line) in pi's pane before the reply.

Regression tapes in `regress/` each pair with a `.scenario.json` of the same name (set it with `box scenario` first). Each tape fails on the bug it guards:

- `picker-relative.tape`: pi edits by a relative path; the picker lists the file once, with git's diff stat.
- `picker-spellings.tape`: pi reads an absolute path, edits `./…`, reads `@…`; each file is one row and the `@` file is listed.
- `picker-scrape.tape`: pi edits through bash, so the picker scrapes the pane; the mention and git's row are one row that opens at the mentioned line.

Use video (GIF) when the bug takes several steps to show. Use a screenshot when one frame shows it.

## Writing a mock LLM scenario

```json
{
  "fallback": "text for any request past the last turn",
  "turns": [
    { "text": "I'll edit it.",
      "tools": [ { "name": "edit", "args": { "path": "src/greet.js",
                   "edits": [ { "oldText": "a", "newText": "b" } ] } } ] },
    { "text": "Done." }
  ]
}
```

- **Turn selection:** turn *N* answers the request that already holds *N* assistant messages. So the first reply to a prompt is `turns[0]`. After pi runs that turn's tool calls, the next reply is `turns[1]`. A new pi session starts again at turn 0.
- **Tools:** pi's built-in tools, with their real argument names:
  - `write {path, content}`
  - `edit {path, edits: [{oldText, newText}]}`
  - `read {path}`
  - `bash {command}`
- **Timing (optional, per turn):** `delayMs` pauses before the reply starts. `chunkMs` sets the streaming speed (default 25).
- The file is re-read on every request.
- Each request is logged to `logs/mock-llm.jsonl`: which turn answered it and the full last user message as `lastUser` (pi sends it as a list of content parts; the review prompt is the `text` part).

## Limits

- **Linux only.** macOS-only bugs (for example the terminal app, or macOS paths and keys) cannot be reproduced here. The app side is the Herdr app's Linux build: Linux fonts, Super where macOS has ⌘, no macOS menus. Check macOS-only app behaviour with `herdr-app/e2e/run.sh` on a Mac (trusted code only).
- **No mouse on the tui side.** VHS sends keys only, so a real Ctrl+click cannot be done (the app side has a real pointer). Link handlers are driven by invoking the action directly (see `.agents/skills/verify/features/links.md`).
- **The terminal is VHS's ttyd/xterm.js in headless Chromium.** It is not Ghostty, kitty or iTerm, so terminal-specific rendering can differ.
- **pi's replies are scripted.** You test herdr-nvim's reaction to agent activity, not model behaviour. Other agents (claude, codex) are not installed.
- **herdr, the Herdr app, herdr-core and pi versions are fixed at `box build` time** (`versions.txt`). herdr-core is 0.1.23 or later: earlier cores give a terminal's program no OSC 7577 token, so pi never reports its session and `cmd-o` can't find pi's log. Rebuild to pick up new releases; only the last layers rebuild.
