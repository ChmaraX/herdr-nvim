#!/usr/bin/env bash
# side: app
# Scene: cmd-e opens the tab's nvim and its tree where you are, and nothing
# moves them while they are open. A tab split in two shells, both started in
# ~/demo (a repo: 3 rows in the tree); ~/other is another repo (lib/ with
# one.txt, a.txt, b.txt, and far.txt: 5 rows once nvim opens lib/one.txt). The box's
# bash reports no folder (no OSC 7), like zsh on macOS: the app's pane `cwd`
# stays ~/demo after a `cd`, only the foreground program's is live. Setup
# opens and closes the tab's nvim once from the upper shell (the first one
# brings the welcome card), so its nvim runs in ~/demo, parked.
#   1 b: the lower shell `cd ~/other/lib`, cmd-e from it: nvim and the tree
#     in ~/other (its repo top); nvim opens lib/one.txt;
#   2 still: a click in the upper shell (in ~/demo): nothing moves;
#   3 back: cmd-e twice from the upper shell: nvim closes and opens in
#     ~/demo, its buffer of one.txt kept;
#   4 kept: `:cd ~/x` in nvim, cmd-e twice from the lower shell: nvim stays
#     in ~/x (the person moved it).
# Before: nvim opens in ~/demo in step 1 (the folder the shell started in),
# and the tree follows focus and `cd`s (#89).
#   tests/e2e/box scene <item> tests/e2e/scenes/files-open-where-you-are.sh --run after
set -euo pipefail
cmde() { app key e Super_L; }
# What the Files panel shows, from the frame (1280x820 window, panel x 973-1272):
hint() { # 1 when the `↗ <file>  in <root>` row under the header shows (accent-blue ink)
  convert "$1" -crop 18x16+982+96 +repage -fx '(b>0.59 && b-r>0.2)?1:0' -format '%[fx:mean>0.02?1:0]' info:
}
rows() { # the tree's rows with text (28 px apart, below the hint row when it shows)
  local n=0 y top=$((102 + 24 * $(hint "$1")))
  for y in 0 28 56 84 112 140; do
    [ "$(convert "$1" -crop 200x18+1005+$((top + y)) +repage -colorspace gray -threshold 50% -format '%[fx:mean>0?1:0]' info:)" = 1 ] && n=$((n + 1))
  done
  echo "$n"
}
step() { # the frame, nvim's folder and buffers, for check
  sleep "${2:-2}"
  app shot "$SCENE_OUT/$1.png" >/dev/null
  { app eval 'getcwd(-1, -1)' || echo '?'; echo; app eval 'bufnr(expand("~/other/lib/one.txt"))' || echo '?'; echo; } >"$SCENE_OUT/$1.nvim"
}
term_at() { # the shell terminal of pane <n> (1: upper, 2: lower)
  sed -n "${1}p" "$SCENE_OUT/shells"
}
shells() { app hc ls --json | python3 -c 'import json,sys
for t in json.load(sys.stdin)["terminals"]:
  if t.get("state") == "live": print(t["address"])'; }
focus() { app do pane.focus "{\"terminal\":\"$(term_at "$1")\"}" >/dev/null; sleep 0.5; }
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other/lib ~/x && printf 'b\n' >~/other/far.txt
    for f in one a b; do printf '1\n' >~/other/lib/$f.txt; done
    git -C ~/other init -q
    app space ~/demo >/dev/null
    app until 'app hc ls --json | grep -q live' 10
    app do pane.split '{"direction":"down"}' >/dev/null
    sleep 1
    shells >"$SCENE_OUT/shells"
    [ "$(wc -l <"$SCENE_OUT/shells" | tr -d " ")" = 2 ]
    focus 1; cmde; app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    cmde; app until '! app nvim' 10
    sleep 1
    ;;
  play)
    focus 2; app type 'cd ~/other/lib'; app key Return; sleep 1
    cmde; app until 'app nvim' 20
    app eval 'execute("edit ~/other/lib/one.txt")' >/dev/null || true
    step b 3
    app click 450 200; step still 3                 # the upper shell, in ~/demo
    focus 1; cmde; app until '! app nvim' 10; sleep 0.5
    focus 1; cmde; app until 'app nvim' 10
    step back 3
    app eval 'execute("cd ~/x")' >/dev/null || true
    focus 2; cmde; app until '! app nvim' 10; sleep 0.5
    focus 2; cmde; app until 'app nvim' 10
    step kept 3
    ;;
  check)
    fail=0
    want() { # want <step> <nvim folder> <tree rows> <what the user should see>
      local n f buf
      n=$(rows "$SCENE_OUT/$1.png") f=$(sed -n 1p "$SCENE_OUT/$1.nvim") buf=$(sed -n 2p "$SCENE_OUT/$1.nvim")
      echo "$1: nvim in $f, tree rows $n, one.txt buffer $buf"
      [ "$f" = "$2" ] && { [ -z "$3" ] || [ "$n" = "$3" ]; } || { echo "FAIL $4 (nvim in $f, tree rows $n)"; fail=1; }
      [ "$buf" != "-1" ] || { echo "FAIL $1: nvim lost the buffer of one.txt"; fail=1; }
    }
    want b "$HOME/other" 5 "cmd-e from a shell that did cd ~/other/lib does not open nvim and the tree in ~/other"
    want still "$HOME/other" 5 "a click in another pane moved nvim or the tree"
    want back "$HOME/demo" 3 "cmd-e twice from the shell in ~/demo does not re-aim nvim and the tree at ~/demo"
    want kept "$HOME/x" "" "cmd-e twice moved nvim off the folder the person chose with :cd"
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
