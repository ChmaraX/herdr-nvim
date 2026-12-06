#!/usr/bin/env bash
# side: app
# Scene (#91): the person's own `nvim` in a Herdr app terminal (herdr-nvim's
# Lua loaded, no HERDR_NVIM_HOST, no binary: as in a space on a remote
# machine), pi beside it. `\aS` submits a comment; then `\as` pastes another
# and `\ai` a reference into pi's input, which neither may submit. Fixed: pi
# answers once (the submit) and its input holds the paste and the reference.
# With the bug every send fails: "herdr agent list failed".
#   tests/e2e/box scene <item> tests/e2e/scenes/comments-own-nvim-app.sh --run after
set -euo pipefail
pi_term() { app hc ls --json | python3 -c 'import json,sys; print(next(t["address"] for t in json.load(sys.stdin)["terminals"] if t.get("agent") == "pi"))'; }
case ${1:?setup, play, check or crop} in
  setup)
    cat >~/hnv-init.lua <<'LUA'
vim.opt.rtp:prepend("/opt/herdr-nvim")
require("herdr-nvim").setup({})
LUA
    t1=$(app space ~/demo | python3 -c 'import json,sys; print(json.load(sys.stdin)["terminal"])')
    app do pane.split '{"direction":"right","argv":["pi"]}' >/dev/null
    app until '[ -n "$(app hc ls --json | grep "\"status\":\"idle\"")" ]' 30
    app do pane.focus "{\"terminal\":\"$t1\"}" >/dev/null
    app hc send "$t1" "nvim -u ~/hnv-init.lua src/greet.js" >/dev/null
    app until "app screen $t1 | grep -q 'export function greet'" 15
    app move 600 400 600 400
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
    pi=$(pi_term)
    screen=$(app screen "$pi")
    grep -q 'submit me' <<<"$screen" || { echo "FAIL \\aS: the submitted comment never reached pi"; exit 1; }
    replies=$(grep -c "mock LLM" <<<"$screen" || true)
    [ "$replies" = 1 ] || { echo "FAIL pi answered $replies times: the paste or the reference was submitted"; exit 1; }
    # pi's input box: the text between its two rules, the last ones on screen.
    input=$(awk '/^─/ { n++; next } n == 1' <<<"$(tac <<<"$screen")" | tac | tr -d '\n')
    grep -q 'Comment: paste me' <<<"$input" || { echo "FAIL \\as: pi's input has no pasted comments ($input)"; exit 1; }
    grep -q 'src/greet.js:1' <<<"$input" || { echo "FAIL \\ai: pi's input has no src/greet.js:1 ($input)"; exit 1; }
    echo "ok: \\aS submitted once; \\as and \\ai wait in pi's input: $input"
    ;;
  crop) echo '1000:740:275:45' ;;
esac
