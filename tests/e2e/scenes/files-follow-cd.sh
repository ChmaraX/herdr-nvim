#!/usr/bin/env bash
# side: app
# Scene (#90, fixed in #89): Files follows a `cd` in the tab's terminal. A tab
# in ~/demo (a git repo: src/, package.json, README.md, 3 rows); Files opened
# once, then closed. In the tab's shell:
#   1. `cd ~/other` (no repo, one file), cmd-e: the tree is ~/other (1 row);
#   2. cmd-e, `cd ~/demo/src`, cmd-e: the tree is the repo's top, ~/demo
#      (3 rows), not src/ (2 rows);
#   3. nvim's own `:lcd src`: the tree stays on ~/demo (3 rows).
# With the bug, 1 and 2 show ~/demo's tree whatever the shell did.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-follow-cd.sh --run before
set -euo pipefail
rows() { # the tree's rows with ink, of its first three (y 112, 140, 168)
  local n=0 y
  for y in 102 130 158; do
    [ "$(convert "$1" -crop 240x20+1000+$y +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)" = 1 ] && n=$((n + 1))
  done
  echo "$n"
}
files() { # cmd-e, until the panel is shown (or hidden)
  app key e Super_L
  app until "[ \"\$(app panel)\" = $1 ]" 10
}
step() { # the frame and nvim's folder, for check
  sleep 3
  app shot "$SCENE_OUT/$1.png" >/dev/null
  app eval 'getcwd()' >"$SCENE_OUT/$1.cwd" || echo '?' >"$SCENE_OUT/$1.cwd"
}
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other && printf 'elsewhere\n' >~/other/far.txt
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app until '[ "$(app eval "getcwd()")" = "$HOME/demo" ]' 10
    sleep 1
    app do mod.open:herdr-nvim >/dev/null
    app until '[ "$(app panel)" = hidden ]' 10
    app click 700 400
    sleep 1
    ;;
  play)
    app type 'cd ~/other'; app key Return; sleep 1
    files files; step other
    files hidden; app click 700 400; sleep 0.5
    app type 'cd ~/demo/src'; app key Return; sleep 1
    files files; step src
    app eval 'execute("lcd src")' >/dev/null; step lcd
    ;;
  check)
    fail=0
    want() { # want <step> <rows> <nvim folder> <what the user should see>
      local n cwd
      n=$(rows "$SCENE_OUT/$1.png") cwd=$(cat "$SCENE_OUT/$1.cwd")
      echo "$1: tree rows $n, nvim in $cwd"
      [ "$n" = "$2" ] && { [ -z "$3" ] || [ "$cwd" = "$3" ]; } || { echo "FAIL $4 (tree rows $n, nvim in $cwd)"; fail=1; }
    }
    want other 1 "$HOME/other" "after cd ~/other, reopened Files still shows ~/demo's tree"
    want src 3 "$HOME/demo" "after cd ~/demo/src, Files is not rooted at the repo's top ~/demo"
    want lcd 3 "" "nvim's own :lcd src moved the tree off ~/demo"
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
