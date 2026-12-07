#!/usr/bin/env bash
# side: tui
# Scene: prefix+e opens the tab's nvim where you are: the focused pane's repo
# top, and opened again from another repo, there. A fresh tab in ~/demo (a
# repo, "A"); ~/other is another repo ("B") with a subfolder lib/.
#   1 b: the shell `cd ~/other/lib`, prefix+e: nvim in ~/other (B's top), not
#     lib/; nvim opens lib/one.txt;
#   2 a: prefix+e closes it; a split pane in ~/demo, prefix+e from it: nvim in
#     ~/demo, its buffer of one.txt kept.
# Before: nvim opens in ~/other/lib, and the second prefix+e keeps it there.
#   tests/e2e/box scene <item> tests/e2e/scenes/sidebar-open-where-you-are.sh --run after
set -euo pipefail
SOCK=/tmp/herdr-nvim/w1_t1.sock
OUT=/tmp/hnv-where
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf "$OUT" ~/other; mkdir -p "$OUT" ~/other/lib
    printf '1\n' >~/other/lib/one.txt
    git -C ~/other init -q
    ;;
  play)
    # While nvim shows, it writes its folder and whether one.txt is loaded.
    cat <<TAPE
Type "cd ~/other/lib"
Enter
Sleep 0.5s
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 1s
Type ":e ~/other/lib/one.txt | call writefile([getcwd(-1, -1)], '$OUT/b')"
Enter
Sleep 1.5s
Ctrl+B
Type "e"
Sleep 1.5s
Type "herdr pane split --current --direction down --cwd ~/demo --focus >/dev/null"
Enter
Sleep 1.5s
Ctrl+B
Type "e"
Wait+Screen /one\.txt/
Sleep 1s
Type ":call writefile([getcwd(-1, -1), bufnr(expand('~/other/lib/one.txt'))], '$OUT/a')"
Enter
Sleep 1.5s
TAPE
    ;;
  check)
    fail=0
    b=$(sed -n 1p "$OUT/b" 2>/dev/null || echo '?')
    a=$(sed -n 1p "$OUT/a" 2>/dev/null || echo '?') buf=$(sed -n 2p "$OUT/a" 2>/dev/null || echo '?')
    echo "b: nvim in $b; a: nvim in $a, one.txt buffer $buf"
    [ "$b" = "$HOME/other" ] || { echo "FAIL prefix+e from ~/other/lib opened nvim in $b, not the repo's top ~/other"; fail=1; }
    [ "$a" = "$HOME/demo" ] || { echo "FAIL prefix+e again from a pane in ~/demo left nvim in $a"; fail=1; }
    [ "$buf" != "-1" ] && [ "$buf" != "?" ] || { echo "FAIL nvim lost the buffer of one.txt"; fail=1; }
    exit "$fail"
    ;;
esac
