#!/usr/bin/env bash
# side: app
# Scene (#89): a split tab, pi in ~/demo (a repo: src/, package.json,
# README.md) above a shell in ~/other (another repo: lib/, far.txt). Files
# shows the repo of the pane worked in last:
#   1. Files opened from the shell: ~/other (2 rows); open lib/ (3 rows);
#   2. a click in pi: ~/demo (3 rows);
#   3. a click in the tab's nvim: still ~/demo;
#   4. a click in the shell: ~/other again, lib/ still open (3 rows).
# With the bug the tree shows the tab's first folder, ~/demo, throughout.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-follow-split-tab.sh --run before
set -euo pipefail
row() { # whether tree row <n> (1 = first) has ink
  [ "$(convert "$1" -crop 240x20+1000+$((102 + ($2 - 1) * 28)) +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)" = 1 ]
}
rows() { local n=0 i; for i in 1 2 3 4 5 6; do row "$1" "$i" && n=$((n + 1)); done; echo "$n"; }
step() { sleep "${2:-3}"; app shot "$SCENE_OUT/$1.png" >/dev/null; echo "$(app eval 'g:herdr_nvim_folder' || echo '?')" >"$SCENE_OUT/$1.folder"; }
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other/lib && printf 'b\n' >~/other/far.txt && printf '1\n' >~/other/lib/one.txt
    git -C ~/other init -q
    app do space.new '{"folder":"'"$HOME"'/demo","argv":["pi"]}' >/dev/null
    sleep 3
    app do pane.split '{"direction":"down"}' >/dev/null
    sleep 1
    app type 'cd ~/other'; app key Return
    sleep 1
    app do mod.open:herdr-nvim >/dev/null
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app do pane.focus '{"terminal":"t2"}' >/dev/null
    sleep 3
    ;;
  play)
    step shell 1
    app click 1060 112; step opened 1            # lib/ (the first row, if the tree is ~/other)
    app click 450 200; step agent                # pi
    app click 800 400; step nvim                 # the tab's nvim
    app click 450 600; step back                 # the shell
    ;;
  check)
    fail=0
    want() { # want <step> <rows> <folder> <what the user should see>
      local n f
      n=$(rows "$SCENE_OUT/$1.png") f=$(cat "$SCENE_OUT/$1.folder")
      echo "$1: tree rows $n, tab folder $f"
      [ "$n" = "$2" ] && [ "$f" = "$3" ] || { echo "FAIL $4 (tree rows $n, tab folder $f)"; fail=1; }
    }
    want shell 2 "$HOME/other" "Files opened from the shell in ~/other does not show ~/other"
    want opened 3 "$HOME/other" "lib/ did not open in ~/other's tree"
    want agent 3 "$HOME/demo" "a click in pi (in ~/demo) did not move the tree to ~/demo"
    want nvim 3 "$HOME/demo" "a click in the tab's nvim moved the tree off ~/demo"
    want back 3 "$HOME/other" "back in the shell, the tree is not ~/other with lib/ still open"
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
