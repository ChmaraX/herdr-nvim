#!/usr/bin/env bash
# side: app
# Scene (#91): the app's own nvim (cmd-e) sends comments to this space's agent
# only. This space has one pi, in another tab; another space has a pi too.
# `\aS` submits a comment, then `\as` pastes another and `\ai` a reference,
# which neither may submit. Expected: no agent list, this space's pi answers
# once and its input holds the paste and the reference; the other space's pi
# gets nothing. main passes it too (through the binary's app-agents/app-send):
# it pins that moving the own pane onto hc.lua changes nothing a person sees.
#   tests/e2e/box scene <item> tests/e2e/scenes/comments-app-pane.sh --run after
set -euo pipefail
# The pi terminal whose folder is $1.
pi_in() {
  app hc ls --json | python3 -c 'import json,sys
print(next(t["address"] for t in json.load(sys.stdin)["terminals"] if t.get("agent") == "pi" and t["cwd"].endswith(sys.argv[1])))' "$1"
}
# pi's input box: the text between its two rules, the last ones on screen.
input_of() { awk '/^─/ { n++; next } n == 1' <<<"$(tac <<<"$1")" | tac | tr -d '\n'; }
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/other
    app space ~/demo >/dev/null
    app do tab.new '{"argv":["pi"],"focus":false}' >/dev/null
    app do space.new '{"folder":"'"$HOME"'/other","argv":["pi"],"focus":false}' >/dev/null
    app until '[ "$(app hc ls --json | grep -o "\"status\":\"idle\"" | wc -l)" = 2 ]' 30
    app do mod.open:herdr-nvim >/dev/null          # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app do pane.focus "{\"terminal\":\"$(app nvim)\"}" >/dev/null
    app type ':e src/greet.js'; app key Return
    app until '[ "$(app eval "expand(\"%:t\")")" = greet.js ]' 10
    app move 900 400 900 400
    sleep 1
    ;;
  play)
    app type '2G\ac'; sleep 1; app type 'submit me'; app key Return; sleep 0.5
    app type '\aS'; sleep 4; app key Return      # submitted: pi answers (Return: past a wrapped notice)
    app type '3G\ac'; sleep 1; app type 'paste me'; app key Return; sleep 0.5
    app type '\as'; sleep 2; app key Return      # pasted, not submitted
    app type '1G\ai'; sleep 4                     # a reference, not submitted
    ;;
  check)
    nvim_screen=$(app screen "$(app nvim)")
    ! grep -q 'Send to agent' <<<"$nvim_screen" ||
      { echo "FAIL nvim asked which agent: it lists agents of other spaces"; exit 1; }
    other=$(app screen "$(pi_in other)")
    ! grep -qE 'submit me|paste me|greet\.js' <<<"$other" ||
      { echo "FAIL the other space's pi got this space's comments"; exit 1; }
    screen=$(app screen "$(pi_in demo)")
    grep -q 'submit me' <<<"$screen" || { echo "FAIL \\aS: the submitted comment never reached this space's pi"; exit 1; }
    replies=$(grep -c "mock LLM" <<<"$screen" || true)
    [ "$replies" = 1 ] || { echo "FAIL pi answered $replies times: the paste or the reference was submitted"; exit 1; }
    input=$(input_of "$screen")
    grep -q 'Comment: paste me' <<<"$input" || { echo "FAIL \\as: pi's input has no pasted comments ($input)"; exit 1; }
    grep -q 'src/greet.js:1' <<<"$input" || { echo "FAIL \\ai: pi's input has no src/greet.js:1 ($input)"; exit 1; }
    echo "ok: no agent list; \\aS submitted once to this space's pi; \\as and \\ai wait in its input: $input"
    ;;
esac
