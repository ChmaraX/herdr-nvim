#!/usr/bin/env bash
# side: tui
# Scene (#91): comments from the herdr TUI's sidebar still go through the
# `herdr` CLI. pi runs beside the shell; in the sidebar `\aS` submits a
# comment, then `\as` pastes another and `\ai` a reference, which neither may
# submit. Expected: pi answers once and its input holds the paste and the
# reference. main passes it too: it pins that the app's backend change leaves
# the TUI's alone.
#   tests/e2e/box scene <item> tests/e2e/scenes/comments-tui.sh --run after
set -euo pipefail
pi_pane() { herdr pane list | jq -r '.result.panes[] | select(.agent == "pi") | .pane_id' | head -1; }
case ${1:?setup, play, check or crop} in
  setup) ;;
  play)
    cat <<'TAPE'
Type "herdr pane split --current --direction down --no-focus >/dev/null && herdr pane run w1:p2 pi >/dev/null && clear"
Enter
Sleep 4s
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 500ms
Type ":e src/greet.js"
Enter
Wait+Screen /export function greet/
Type "2G\ac"
Wait+Screen /Comment:/
Type "submit me"
Enter
Sleep 500ms
Type "\aS"
Wait+Screen@20s /sent 1 comment/
Sleep 4s
Type "3G\ac"
Wait+Screen /Comment:/
Type "paste me"
Enter
Sleep 500ms
Type "\as"
Wait+Screen@20s /sent 1 comment/
Sleep 2s
Type "1G\ai"
Wait+Screen@20s /referenced/
Sleep 3s
TAPE
    ;;
  check)
    screen=$(herdr pane read "$(pi_pane)" --source visible)
    grep -q 'submit me' <<<"$screen" || { echo "FAIL \\aS: the submitted comment never reached pi"; exit 1; }
    replies=$(grep -c "mock LLM" <<<"$screen" || true)
    [ "$replies" = 1 ] || { echo "FAIL pi answered $replies times: the paste or the reference was submitted"; exit 1; }
    input=$(awk '/^─/ { n++; next } n == 1' <<<"$(tac <<<"$screen")" | tac | tr -d '\n')
    grep -qE 'Comment: paste me|\[paste #' <<<"$input" || { echo "FAIL \\as: pi's input has no pasted comments ($input)"; exit 1; }
    grep -q 'src/greet.js:1' <<<"$input" || { echo "FAIL \\ai: pi's input has no src/greet.js:1 ($input)"; exit 1; }
    echo "ok: \\aS submitted once; \\as and \\ai wait in pi's input: $input"
    ;;
esac
