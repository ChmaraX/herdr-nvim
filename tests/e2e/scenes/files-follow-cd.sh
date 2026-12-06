#!/usr/bin/env bash
# side: app
# Scene (#90, fixed in #89): Files follows a `cd` in the tab's shell. A tab in
# ~/demo (a git repo: src/, package.json, README.md: 3 rows), README.md open
# in the tab's nvim, Files opened once, then closed. ~/other is another repo
# (far.txt: 1 row). In the tab's shell:
#   1. Files closed, `cd ~/other`, cmd-e: the tree shows ~/other, nvim works
#      there, and still shows README.md;
#   2. Files open, `cd ~/demo`: the tree follows within about a second;
#   3. `cd src`: the same repo, nothing moves;
#   4. `cd ~`: nothing moves (home is never the tab's folder).
# With the bug the tree stays on ~/demo in 1 and never follows in 2.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-follow-cd.sh --run before
set -euo pipefail
rows() { # the tree's rows with ink, of its first six (28 px apart), below the
  # `↗ <file>` row when nvim's file is outside the tree's root (an accent-blue ↗)
  local n=0 y top=102
  [ "$(convert "$1" -crop 18x16+982+96 +repage -fx '(b>0.59 && b-r>0.2)?1:0' -format '%[fx:mean>0.02?1:0]' info:)" = 1 ] && top=126
  for y in 0 28 56 84 112 140; do
    [ "$(convert "$1" -crop 240x20+1000+$((top + y)) +repage -colorspace gray -threshold 40% -format '%[fx:mean>0?1:0]' info:)" = 1 ] && n=$((n + 1))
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
settled() { # until the tab's nvim keeps <folder> (up to 6 s; never on main), then a moment to draw
  app until "[ \"\$(app eval 'get(g:, \"herdr_nvim_folder\", \"\")')\" = $1 ]" 6 || true
  sleep 1.5
}
step() { # the frame, nvim's folder and file, for check
  sleep "${2:-0}"
  app shot "$SCENE_OUT/$1.png" >/dev/null
  { echo "$(app eval 'getcwd()' || echo '?')"; echo "$(app eval 'expand("%:p")' || echo '?')"; } >"$SCENE_OUT/$1.nvim"
}
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other && printf 'elsewhere\n' >~/other/far.txt
    git -C ~/other init -q
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app open ~/demo/README.md >/dev/null
    app until '[ "$(app eval "expand(\"%:t\")")" = README.md ]' 10
    app do mod.open:herdr-nvim >/dev/null
    app until '[ "$(app panel)" = hidden ]' 10
    sleep 1
    ;;
  play)
    shell 'cd ~/other'; sleep 1
    files files; settled "$HOME/other"; step other
    shell 'cd ~/demo'; settled "$HOME/demo"; step live
    shell 'cd src'; step sub 3
    shell 'cd ~'; step home 3
    ;;
  check)
    fail=0
    want() { # want <step> <rows> <nvim folder> <what the user should see>
      local n cwd file
      n=$(rows "$SCENE_OUT/$1.png") cwd=$(sed -n 1p "$SCENE_OUT/$1.nvim") file=$(sed -n 2p "$SCENE_OUT/$1.nvim")
      echo "$1: tree rows $n, nvim in $cwd on $file"
      [ "$n" = "$2" ] && [ "$cwd" = "$3" ] && [ "$file" = "$HOME/demo/README.md" ] ||
        { echo "FAIL $4 (tree rows $n, nvim in $cwd on $file)"; fail=1; }
    }
    want other 1 "$HOME/other" "after cd ~/other, reopened Files does not show ~/other with nvim there on its file"
    want live 3 "$HOME/demo" "a cd ~/demo while Files is open is not followed"
    want sub 3 "$HOME/demo" "a cd into the repo's src/ moved the tree off the repo's top"
    want home 3 "$HOME/demo" "a cd ~ moved the tree or nvim"
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
