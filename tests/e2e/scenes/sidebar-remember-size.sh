#!/usr/bin/env bash
# side: tui
# Scene: open the sidebar, make it narrower, toggle it off and on again (#82).
# With the bug it comes back at herdr's default ~50%; fixed, it comes back at
# the width it had when it was closed (within 2 columns).
#   tests/e2e/box scene <item> tests/e2e/scenes/sidebar-remember-size.sh --run before
# Parts (tests/e2e/README.md#scenes): setup, play (prints VHS keys), check, crop.
set -euo pipefail
RESIZED=/tmp/hnv-82-resized.json
REOPEN=/tmp/hnv-82-reopen.json
case ${1:?setup, play, check or crop} in
  setup) rm -f "$RESIZED" "$REOPEN" ;;
  play)
    # The user narrows the open sidebar (herdr's pane resize, run from nvim),
    # closes it, opens it again. nvim saves the layout each time for check.
    cat <<TAPE
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 1s
Type ":silent !herdr pane resize --pane w1:p2 --direction right --amount 0.2"
Enter
Sleep 1.5s
Type ":silent !herdr pane layout --pane w1:p1 > $RESIZED"
Enter
Sleep 1s
Ctrl+B
Type "e"
Sleep 2s
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 1s
Type ":silent !herdr pane layout --pane w1:p1 > $REOPEN"
Enter
Sleep 1.5s
TAPE
    ;;
  check)
    [ -s "$RESIZED" ] || { echo "FAIL the layout after the resize was not saved"; exit 1; }
    [ -s "$REOPEN" ] || { echo "FAIL the layout after reopening was not saved"; exit 1; }
    # The sidebar is the rightmost pane: its width and the tab's.
    side() { jq -r '.result.layout | (.panes | max_by(.rect.x)) as $p | [$p.pane_id, $p.rect.width, .area.width] | @tsv' "$1"; }
    read -r P1 W1 A1 < <(side "$RESIZED")
    read -r P2 W2 A2 < <(side "$REOPEN")
    echo "resized: $P1 ${W1}/${A1} cols; reopened: $P2 ${W2}/${A2} cols"
    cp "$RESIZED" "$REOPEN" "$SCENE_OUT/" 2>/dev/null || true
    [ "$P1" != w1:p1 ] && [ "$P2" != w1:p1 ] ||
      { echo "FAIL the sidebar was not open on the right (rightmost panes: $P1, $P2)"; exit 1; }
    # The resize must have moved the border, or the scene proves nothing.
    [ $((W1 * 100)) -le $((A1 * 40)) ] || [ $((W1 * 100)) -ge $((A1 * 60)) ] ||
      { echo "BROKEN the resize did not change the sidebar's width (${W1}/${A1})" >&2; exit 3; }
    d=$((W2 - W1)); d=${d#-}
    [ "$d" -le 2 ] ||
      { echo "FAIL the sidebar reopened at ${W2} of ${A2} columns, not the ${W1} it was resized to"; exit 1; }
    echo "ok: the sidebar reopened at ${W2} columns, the width it was resized to" ;;
  crop) echo "1400:800:0:0" ;;
esac
