#!/usr/bin/env bash
# side: app
# Scene (#84): Files tree rows dragged onto a terminal paste their paths (the
# app quotes them as needed, no Enter). The shell gets `printf '<%s>\n' ` typed
# first, so Enter shows each pasted path as one argument. Drags: a file whose
# name has a space, a folder, then two Tab-picked rows (dragging one carries
# both). A click on a dragged row still opens it in the tab's nvim.
#   tests/e2e/box scene <item> tests/e2e/scenes/tree-drag.sh --run after
set -euo pipefail
# Rows, 28 px apart from y 112: docs/, src/, my notes.md, package.json, README.md
ROW_DOCS=112 ROW_NOTES=168 ROW_PKG=196 ROW_README=224 X=1055
drag() { # a tree row at y $1 onto the shell pane
  app sequence "[[\"move\",700,600,$X,$1,12],[\"sleep\",0.3],[\"press\"],[\"sleep\",0.2],
    [\"move\",$X,$1,1000,$(($1 + 14)),6],[\"move\",1000,$(($1 + 14)),450,320,24],[\"sleep\",0.3],[\"lift\"],[\"sleep\",0.6]]"
}
shell() { # type into the shell pane (focus it with a click first)
  app click 450 500; sleep 0.3; app type "$1"
}
run() { # Enter in the shell, once the drop has landed
  sleep 0.4; app click 450 500; sleep 0.3; app key Return; sleep 0.6
}
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p docs && printf 'd\n' >docs/guide.md && printf 'n\n' >"my notes.md"
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    app until 'app screen t1 | grep -qF "demo \$"' 15
    sleep 1
    ;;
  play)
    shell "printf '<%s>\\n' "; drag $ROW_NOTES; run
    shell "printf '<%s>\\n' "; drag $ROW_DOCS; run
    # Pick package.json and README.md: open package.json, cmd-shift-e selects it
    # in the tree, Tab picks it and moves down, Tab picks README.md.
    app click $X $ROW_PKG; sleep 1
    app do herdr-nvim.reveal >/dev/null; sleep 0.6
    app key Tab; sleep 0.2; app key Tab; sleep 0.4
    shell "printf '<%s>\\n' "; drag $ROW_README; run
    app click $X $ROW_NOTES; sleep 1.5          # a plain click still opens the row
    ;;
  check)
    out=$(app screen t1)
    printf '%s\n' "$out" | sed '/^[[:space:]]*$/d'
    want() { printf '%s\n' "$out" | grep -qxF "$1" || { echo "FAIL $2"; exit 1; }; }
    want '</home/box/demo/my notes.md>' "the dragged 'my notes.md' did not paste as one quoted path"
    want '</home/box/demo/docs>' "the dragged folder docs did not paste its path"
    want '</home/box/demo/package.json>' "dragging a picked row did not carry the other picked row (package.json)"
    want '</home/box/demo/README.md>' "dragging a picked row did not paste it (README.md)"
    f=$(app eval 'expand("%:t")')
    [ "$f" = "my notes.md" ] || { echo "FAIL a click on a dragged row no longer opens it (nvim shows '$f')"; exit 1; }
    echo "ok: paths pasted quoted, one argument each; picks dragged together; a click still opens"
    ;;
  crop) echo '1000:760:270:40' ;;
esac
