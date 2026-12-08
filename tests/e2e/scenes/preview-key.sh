#!/usr/bin/env bash
# side: app
# Scene: a Markdown file in the tab's nvim, then cmd-shift-v twice from the
# tab's shell pane (#106).
# Without the key nothing happens: Preview / Source are header clicks only.
# With it, the first press shows the preview in nvim's place and the second
# brings nvim back on the same file.
#   tests/e2e/box scene <item> tests/e2e/scenes/preview-key.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play (real
# keys in the app, filmed) and check (prints FAIL <what is wrong> and exits 1).
# `app help` lists the app side's verbs.
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup)
    printf '# Notes\n\nAgents typing quickly.\n' >notes.md
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null          # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app open notes.md >/dev/null                    # a click on notes.md in the tree
    app until '[ "$(app eval "expand(\"%:t\")")" = notes.md ]' 10
    app click 450 400                               # the keyboard to the shell pane
    sleep 1
    ;;
  play) # cmd-shift-v: Preview, then cmd-shift-v again: Source
    app key v Super_L Shift_L
    { app until 'app preview' 5 && app preview; } >"$SCENE_OUT/first-press.txt" || true
    sleep 1.5
    app key v Super_L Shift_L
    app until '! app preview' 5 || true
    sleep 1.5
    ;;
  check)
    grep -q 'notes\.md$' "$SCENE_OUT/first-press.txt" ||
      { echo "FAIL cmd-shift-v showed no preview of notes.md"; exit 1; }
    ! app preview >/dev/null || { echo "FAIL the second cmd-shift-v left the preview"; exit 1; }
    app until 'app nvim' 10 || { echo "FAIL the second cmd-shift-v did not bring nvim back"; exit 1; }
    [ "$(app eval 'expand("%:t")')" = notes.md ] || { echo "FAIL nvim came back without notes.md"; exit 1; }
    echo "ok: cmd-shift-v shows the preview, and again brings nvim back on notes.md"
    ;;
esac
