---
name: pull-request
description: How to write a herdr-nvim pull request's text (What / Why / Visual / Verification & proof) and make its before/after clips with the test box's `box scene`. Use every time you open a PR, push to a branch that has one, or write or change a PR's title or description, in this repo.
---

# Pull requests in herdr-nvim

The title: Conventional Commits (`fix(area): …`, `feat(area): …`), under 72 characters, plain words. CI checks it,
and the changelog and the version come from it.

Before you open it, what CI runs passes (`AGENTS.md`, "How to verify a change"). For code you didn't write, run it
in the box: `tests/e2e/box typecheck <item>`, `tests/e2e/box test <item>`.

## The text

Use these sections, and only these. Keep it under about 400 words, not counting the diagram. The diff has the details.

For a PR that fixes an issue, the first line, without a heading: `Fixes #<issue>.`

### What

Describe in a few short sentences what changes, not how the code does it. Make it easy to read and understand.
Write in ASD-STE100 Simplified Technical English.

### Why

Explain why this change was made and why it's beneficial. Try to explain it with an actual user example: before, the
user did this and got this error; now the user does this and gets this, and that's good because...
Or, before the picker took 2 s to open, now it takes 300 ms, which makes the user interaction faster.

### Visual

Try to add one visual artifact, whichever suits the change best:

- a Mermaid diagram (state, flow, hierarchy, whatever fits best);
- a benchmark chart (`benchmark-chart` skill) if the change is about a difference in size, performance and so on;
- a screenshot if it relates to the product's UI;
- anything else that would be absolutely useful and beneficial in that specific case.

### Verification & proof

Always try to verify the change at runtime, on the most faithful reproduction there is: the test box, with herdr-nvim
built from the change, in the real Herdr.

The output is a before/after artifact: a screenshot if the change is simple, otherwise a video. What matters is to
show how it behaves from the actual user's point of view, so anyone watching sees the exact problem before and the
result after. Write one line above each image or video saying what to look at.

Never attach a video that only shows a terminal running scripts. If the change has no runtime effect (a refactor,
types, CI), say how it was checked.

- One artifact: a video, or a before/after table or image, not several. List tests one line each, with no commands.
- One-off scripts and pages made for the proof aren't part of the PR.
- Never show a password, sign-in link or secret key in the description, a screenshot or a video. PR attachments are
  public.

## Making the before/after

One scene, run twice with `box scene` ([tests/e2e/README.md](../../../tests/e2e/README.md)): on `main` it must fail on the
bug's `FAIL` line, on your branch it must pass. Add it as `tests/e2e/scenes/<area>-<what>.sh`, with `setup`, `play`,
`check` and `crop`, and commit it with the change: it stays as the feature's check, named in its
`.agents/skills/verify/features/*.md` entry. Commit first: the box copies the committed state.

**Pick the side** with a line `# side: app` or `# side: tui` near the top of the scene (`tests/e2e/box sides`
lists them; a scene without one exits 2):

- `# side: app`: the Herdr app mod (`herdr-app/`, the Files tree, Preview, `cmd-o`, the `--app` install). Example: `tests/e2e/scenes/preview-font-size.sh`.
- `# side: tui`: the herdr TUI plugin (the sidebar, the picker, comments in herdr). Example: `tests/e2e/scenes/sidebar-zoomed-tab.sh`.
- Shared code (`src/`, `lua/`): the side the issue was reported on.

```sh
tests/e2e/box build                                     # once, and after the box changes on main (a PR's Cargo.lock: box up handles it)
git worktree add --detach ../main-wt origin/main
tests/e2e/box up pr-main ../main-wt
tests/e2e/box scene pr-main tests/e2e/scenes/my-fix.sh --run before   # scene: <before dir> (exit 1)
tests/e2e/box up pr-mine .
tests/e2e/box scene pr-mine tests/e2e/scenes/my-fix.sh --run after    # scene: <after dir> (exit 0)
tests/e2e/box down pr-main; tests/e2e/box down pr-mine; git worktree remove ../main-wt
```

Look at both clips (`<dir>/box/clip.mp4`) before you attach them: the bug must show in the first and be gone in the
second. Before and after that look the same are a finding, not proof: check that the scene drives the path you
changed. Then attach the two clips, each with its alt text, and put them in the body under "Verification & proof"
(`gh` rewrites the local paths to the uploaded URLs):

```sh
cp <before dir>/box/clip.mp4 ./before.mp4
cp <after dir>/box/clip.mp4 ./after.mp4
gh pr create --title "fix(sidebar): …" --body-file body.md \
  --attach './before.mp4#Before: …' --attach './after.mp4#After: …'
# (an open PR: gh pr edit --body-file body.md --attach …)
```

If some uploads fail, `gh` exits non-zero but keeps the ones that worked: attach the missing ones again.

A `tui` clip films a terminal, but it is the product's own UI (the herdr TUI with the plugin), not a
terminal running scripts.

Without Docker: `herdr-app/e2e/run.sh` drives a private, hidden app on a Mac, for what only macOS shows (⌘ keys, menus) (trusted code only).
