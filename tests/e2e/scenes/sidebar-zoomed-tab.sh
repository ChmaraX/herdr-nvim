#!/usr/bin/env bash
# side: tui
# Scene: toggle the sidebar on a zoomed tab with two panes, then toggle it
# closed (#88). With the bug, nvim lands as a quarter-width pane between the
# two shells; fixed, it opens as the right half with both shells on the left,
# and closing leaves the two shells side by side, unzoomed.
#   tests/e2e/box scene <item> tests/e2e/scenes/sidebar-zoomed-tab.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play
# (prints VHS keys, filmed after herdr starts in ~/demo), check (prints
# FAIL <what is wrong> and exits 1), crop (optional).
set -euo pipefail
OPEN=/tmp/hnv-zoomed-open.json
case ${1:?setup, play, check or crop} in
  setup) rm -f "$OPEN" ;;
  play)
    # While the sidebar is open, nvim saves the tab's layout for check.
    cat <<TAPE
Type "herdr pane split --current --direction right >/dev/null"
Enter
Sleep 1s
Ctrl+B
Type "z"
Sleep 1.5s
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 1s
Type ":silent !herdr pane layout --pane w1:p1 > $OPEN"
Enter
Sleep 1s
Ctrl+B
Type "e"
Sleep 1.5s
TAPE
    ;;
  check)
    [ -s "$OPEN" ] || { echo "FAIL the layout with the sidebar open was not saved"; exit 1; }
    # Panes left to right, one per line: id x width.
    jq -r '.result.layout.panes | sort_by(.rect.x) | .[] | "open: \(.pane_id) x=\(.rect.x) w=\(.rect.width)"' "$OPEN"
    # The rightmost pane must be nvim (not one of the shells), reach the right
    # edge and be about half the tab.
    read -r side SX SW W < <(jq -r '.result.layout | (.panes | max_by(.rect.x)) as $p |
      [$p.pane_id, $p.rect.x, $p.rect.width, .area.width] | @tsv' "$OPEN")
    [ "$side" != w1:p1 ] && [ "$side" != w1:p2 ] && [ $((SX + SW)) -eq "$W" ] && [ $((SW * 100)) -ge $((W * 40)) ] ||
      { echo "FAIL nvim is not the half-width sidebar on the right: the rightmost pane is $side, ${SW} of ${W} columns at x=${SX}"; exit 1; }
    herdr pane layout --pane w1:p1 >"$SCENE_OUT/closed.json"
    jq -r '.result.layout.panes | sort_by(.rect.x) | .[] | "closed: \(.pane_id) x=\(.rect.x) w=\(.rect.width)"' "$SCENE_OUT/closed.json"
    closed=$(jq -r '.result.layout | "\(.zoomed) \(.panes | sort_by(.rect.x) | map(.pane_id) | join(","))"' "$SCENE_OUT/closed.json")
    [ "$closed" = "false w1:p1,w1:p2" ] ||
      { echo "FAIL after closing the sidebar the tab is not the two shells side by side, unzoomed: zoomed panes = $closed"; exit 1; }
    echo "ok: nvim opened as the right half; closing left the two shells, unzoomed" ;;
esac
