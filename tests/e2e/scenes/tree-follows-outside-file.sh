#!/usr/bin/env bash
# side: app
# Scene (#98): nvim's file outside the Files tree's root. A tab in ~/demo (a
# git repo: src/, package.json, README.md: 3 rows); ~/other and ~/third are
# other repos (src/main.rs; notes.md). Each step leaves a screenshot:
#   1 inside: README.md in nvim: selected, no row under the header;
#   2 away: `:e ~/other/src/main.rs`: the tree stays on demo, nothing in it
#     highlighted, and a row `↗ main.rs  in ~/other` shows;
#   3 jumped: a click on that row: the tree shows ~/other with main.rs
#     selected and a `↩ demo` crumb; 4 back: the crumb: demo again, the row too;
#   5 keyed: cmd-shift-e: the same jump;
#   6 cd: `cd ~/third` in the shell: nothing moves while nvim is open; then
#     cmd-e twice from the shell: nvim and the tree re-aimed at ~/third, the
#     row offers ~/other again;
#   7 help: `:help`: nothing changes;
#   8 home: `:e ~/third/notes.md`: the row goes, notes.md is selected.
# Before the change: in 2 the tree keeps README.md highlighted and shows no
# row; nothing jumps.
#   tests/e2e/box scene <item> tests/e2e/scenes/tree-follows-outside-file.sh --run after
set -euo pipefail
# What the Files panel shows, from the frame (1280x820 window, panel x 973-1272):
blue() { # blue <png> <w>x<h>+<x>+<y>: 1 when the box holds accent-blue ink (links, the hint's ↗, the ↩ crumb)
  convert "$1" -crop "$2" +repage -fx '(b>0.59 && b-r>0.2)?1:0' -format '%[fx:mean>0.02?1:0]' info:
}
hint() { blue "$1" 18x16+982+96; }            # the row under the header: `↗ <file>  in <root>`
crumb() { blue "$1" 150x18+1060+62; }         # `↩ demo` (the root is not the tab's folder)
selected() { # 1 when a tree row has the selection's background (hover's grey or, with the keyboard, a lighter one)
  convert "$1" -crop 4x300+983+96 +repage -fx '(r>0.13 && r<0.19)?1:0' -format '%[fx:mean>0.05?1:0]' info:
}
rows() { # the tree's rows with text (28 px apart, below the hint row when it shows)
  local n=0 y top=$((102 + 24 * $(hint "$1")))
  for y in 0 28 56 84 112; do
    [ "$(convert "$1" -crop 200x18+1005+$((top + y)) +repage -colorspace gray -threshold 50% -format '%[fx:mean>0?1:0]' info:)" = 1 ] && n=$((n + 1))
  done
  echo "$n"
}
nvim_cmd() { # an Ex command typed in the tab's nvim
  app click 700 400; sleep 0.3
  app key Escape
  app type "$1"; app key Return
}
shell() { # a command typed in the tab's shell
  app click 300 400; sleep 0.3
  app type "$1"; app key Return
}
showing() { # until nvim's buffer is <tail> (by its name's end), then a moment to draw
  app until "[ \"\$(app eval 'expand(\"%:p\")' | tail -c ${#1})\" = '$1' ]" 10 || true
  sleep 2
}
tree_rows() { app shot /tmp/rows.png >/dev/null && rows /tmp/rows.png; }
redrawn() { # until the tree shows rows other than <n> (the old root's): the new root,
  # past its "Loading files…"; at most 10 s, check judges what shows
  local i n
  for i in $(seq 20); do
    n=$(tree_rows || echo 0)
    [ "$n" -gt 0 ] && [ "$n" != "$1" ] && return 0
    sleep 0.5
  done
}
step() { # the frame and what nvim and the tree root say, for check
  app shot "$SCENE_OUT/$1.png" >/dev/null
  { app eval 'expand("%:p")' || echo '?'; echo; app eval 'getcwd(-1, -1)' || echo '?'; echo; } >"$SCENE_OUT/$1.nvim"
}
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other/src && printf 'fn main() {}\n' >~/other/src/main.rs
    mkdir -p ~/third && printf '# notes\n' >~/third/notes.md
    for r in ~/other ~/third; do
      git -C "$r" init -q && git -C "$r" add -A && git -C "$r" -c user.name=box -c user.email=box@box commit -qm init
    done
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null           # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app open README.md >/dev/null
    app until '[ "$(app eval "expand(\"%:t\")")" = README.md ]' 10
    sleep 1.5
    ;;
  play)
    step inside
    nvim_cmd ':e ~/other/src/main.rs'; showing other/src/main.rs; step away
    app click 1040 104; sleep 2; step jumped                  # the hint row
    app click 1145 71; sleep 2; step back                     # the `↩ demo` crumb
    app click 700 400; sleep 0.3
    app key e Super_L Shift_L; sleep 2.5; step keyed         # cmd-shift-e
    app key Escape; sleep 0.5
    shell 'cd ~/third'; sleep 1.5; step stays
    before=$(tree_rows || echo 0)
    app key e Super_L; app until '! app nvim' 10; sleep 0.5     # cmd-e twice, from the shell
    app key e Super_L; app until 'app nvim' 10
    redrawn "$before"; sleep 0.5; step cd
    nvim_cmd ':help'; sleep 2; step help
    nvim_cmd ':only'; nvim_cmd ':e ~/third/notes.md'; showing third/notes.md; step home
    ;;
  check)
    fail=0
    # want <step> <hint> <crumb> <selected> <rows> <nvim's file, a pattern under ~> <tab folder> <what the user should see>
    want() {
      local png="$SCENE_OUT/$1.png" h c sel n file folder
      h=$(hint "$png") c=$(crumb "$png") sel=$(selected "$png") n=$(rows "$png")
      file=$(sed -n 1p "$SCENE_OUT/$1.nvim") folder=$(sed -n 2p "$SCENE_OUT/$1.nvim")
      echo "$1: hint $h, crumb $c, selected $sel, rows $n; nvim on $file, tab folder $folder"
      [[ $file == $HOME/$6 || ($6 = help && $file == */doc/help.txt) ]] && [ "$folder" = "$HOME/$7" ] || { echo "the run broke at $1: nvim on $file in $folder" >&2; exit 3; }
      [ "$h $c $sel $n" = "$2 $3 $4 $5" ] || { echo "FAIL $1: $8 (hint $h, crumb $c, selected $sel, rows $n)"; fail=1; }
    }
    want inside 0 0 1 3 demo/README.md demo "README.md in the tab's repo is not selected"
    want away 1 0 0 3 other/src/main.rs demo "nvim shows another repo's file: the tree must stay on demo, highlight nothing and show the ↗ row"
    want jumped 0 1 1 2 other/src/main.rs demo "a click on the ↗ row does not show ~/other with main.rs selected and a ↩ crumb"
    want back 1 0 0 3 other/src/main.rs demo "the ↩ crumb does not go back to demo with the ↗ row"
    want keyed 0 1 1 2 other/src/main.rs demo "cmd-shift-e does not jump to ~/other with main.rs selected"
    want stays 0 1 1 2 other/src/main.rs demo "a cd in the shell moved nvim or the tree while nvim was open"
    want cd 1 0 0 1 other/src/main.rs third "cmd-e twice from the shell in ~/third does not show ~/third with the ↗ row"
    want help 1 0 0 1 help third "a :help buffer changed the tree"
    want home 0 0 1 1 third/notes.md third "back on a file in the tree's root: the ↗ row stays or the file is not selected"
    exit "$fail"
    ;;
  crop) echo '660:780:620:40' ;;
esac
