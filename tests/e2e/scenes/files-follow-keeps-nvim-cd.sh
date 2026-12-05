#!/usr/bin/env bash
# side: app
# Scene (#89): the tab's folder follows the shell, but a folder the person
# chose in nvim stays. A tab in ~/demo (3 rows); ~/other is another repo (1
# row); ~/x a plain folder.
#   1. In nvim, `:cd ~/x`, then Files closed and opened again: nvim stays in
#      ~/x, and the tree stays on the tab's folder ~/demo (not ~/x).
#   2. `cd ~/other` in the shell: the tree follows (1 row); nvim stays in ~/x.
#   3. `:cd ~/other` (nvim back on the tab's folder) then `:lcd ~/x`, and
#      `cd ~/demo` in the shell: the tree follows; nvim keeps its `:lcd` and
#      the folder under it.
# With the bug (#89 before), reopening Files moves nvim back off ~/x, and
# nvim's own `:cd` / `:lcd` moves the tree.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-follow-keeps-nvim-cd.sh --run before
set -euo pipefail
rows() { # the tree's rows with ink, of its first six (28 px apart)
  local n=0 y
  for y in 102 130 158 186 214 242; do
    [ "$(convert "$1" -crop 240x20+1000+$y +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)" = 1 ] && n=$((n + 1))
  done
  echo "$n"
}
files() { # cmd-e, until the panel is shown (or hidden)
  app key e Super_L
  app until "[ \"\$(app panel)\" = $1 ]" 10
}
shell() { # a command typed in the tab's shell
  app click 450 400; sleep 0.3
  app type "$1"; app key Return
}
ex() { # an Ex command typed in the tab's nvim
  app click 800 400; sleep 0.3
  app key Escape; app type ":$1"; app key Return
}
step() { # the frame, nvim's global and window folders, for check
  sleep "${2:-3}"
  app shot "$SCENE_OUT/$1.png" >/dev/null
  { echo "$(app eval 'getcwd(-1, -1)' || echo '?')"; echo "$(app eval 'getcwd()' || echo '?')"; } >"$SCENE_OUT/$1.nvim"
}
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other ~/x && printf 'elsewhere\n' >~/other/far.txt && printf 'x\n' >~/x/a.txt && printf 'x\n' >~/x/b.txt
    git -C ~/other init -q
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    sleep 1
    ;;
  play)
    ex 'cd ~/x'; sleep 1
    files hidden; files files; step reopen
    shell 'cd ~/other'; step other
    ex 'cd ~/other'; ex 'lcd ~/x'; sleep 1
    shell 'cd ~/demo'; step back
    ;;
  check)
    fail=0
    want() { # want <step> <rows> <nvim's global folder> <its window's> <what the user should see>
      local n g w
      n=$(rows "$SCENE_OUT/$1.png") g=$(sed -n 1p "$SCENE_OUT/$1.nvim") w=$(sed -n 2p "$SCENE_OUT/$1.nvim")
      echo "$1: tree rows $n, nvim in $g (window $w)"
      [ "$n" = "$2" ] && [ "$g" = "$3" ] && [ "$w" = "$4" ] || { echo "FAIL $5 (tree rows $n, nvim in $g, window $w)"; fail=1; }
    }
    want reopen 3 "$HOME/x" "$HOME/x" "after :cd ~/x in nvim and Files closed and opened, nvim left ~/x or the tree left ~/demo"
    want other 1 "$HOME/x" "$HOME/x" "after cd ~/other in the shell, the tree did not follow or nvim left the ~/x it chose"
    want back 3 "$HOME/other" "$HOME/x" "after :lcd ~/x and cd ~/demo in the shell, the tree did not follow or nvim's :lcd was lost"
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
