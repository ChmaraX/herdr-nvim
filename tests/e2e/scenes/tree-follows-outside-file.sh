#!/usr/bin/env bash
# side: app
# Scene (#98): the Files tree follows nvim's file outside its root. A tab in
# ~/demo (src/, package.json, README.md) with Files open and README.md shown in
# the tab's nvim. The person types `:e ~/other/src/main.rs` in the tab's nvim
# (another git repo, holding only src/main.rs). With the bug the tree stays on
# demo (three rows, README.md selected); fixed, it shows ~/other with src/
# opened and main.rs selected (two rows) and a crumb back to demo.
#   tests/e2e/box scene <item> tests/e2e/scenes/tree-follows-outside-file.sh --run after
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other/src && printf 'fn main() {}\n' >~/other/src/main.rs
    git -C ~/other init -q && git -C ~/other add -A &&
      git -C ~/other -c user.name=box -c user.email=box@box commit -qm init
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null           # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app open README.md >/dev/null                   # a click on README.md in the tree
    app until '[ "$(app eval "expand(\"%:t\")")" = README.md ]' 10
    app click 700 400                               # the nvim pane has the keyboard
    sleep 1.5
    ;;
  play) # the person opens a file of another repo in the tab's nvim
    app key Escape
    app type ':e ~/other/src/main.rs'
    app key Return
    app until '[ "$(app eval "expand(\"%:t\")")" = main.rs ]' 10
    sleep 3
    ;;
  check)
    file=$(app eval 'expand("%:p")' || echo '?')
    [ "$file" = "$HOME/other/src/main.rs" ] || { echo "the run broke: nvim shows $file" >&2; exit 3; }
    app shot "$SCENE_OUT/files.png" >/dev/null
    # The tree's third row (y 158-178, README.md on demo): demo lists three rows,
    # ~/other two (src/ opened, main.rs).
    ink=$(convert "$SCENE_OUT/files.png" -crop 240x20+1000+158 +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)
    row2=$(convert "$SCENE_OUT/files.png" -crop 240x20+1000+130 +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)
    echo "nvim shows $file; tree's second row inked: $row2, third: $ink"
    [ "$row2" = 1 ] || { echo "FAIL nvim shows ~/other/src/main.rs but the Files tree lists no file"; exit 1; }
    [ "$ink" = 0 ] || { echo "FAIL nvim shows ~/other/src/main.rs but the Files tree stays on ~/demo"; exit 1; }
    echo "ok: the Files tree moved to ~/other with main.rs"
    ;;
  crop) echo '660:740:620:45' ;;  # the nvim pane and the Files tree
esac
