#!/usr/bin/env bash
# side: app
# Scene: an agent's sub-agent started with `hc run`. pi A (the parent) reads
# src/greet.js and starts a child pi ("helper") that writes notes/c.md. A's
# own log names only src/greet.js and the `hc run` command. cmd-o in A's tab
# must list notes/c.md marked ↳helper, the helper's file, as new. Before,
# only A's own files (from the newest log in the folder) could show. Also in
# the same tab: an edit a codemode script made (`tools.edit` inside the
# script, which pi records on the script's result) to ~/plans/script.md,
# outside the repo so only the log knows it; an edit that failed (its text
# wasn't there), not listed; and a file the person changed themself, under
# git, not as the agent's.
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-hc-child.sh --run after
set -euo pipefail
T=/tmp/scene-hc-child
picker_term() {
  local t
  for t in $(app hc ls --json | python3 -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"] if t["state"]=="live"]'); do
    app hc get "$t" --json | grep -q '"picker"' && { echo "$t"; return 0; }
  done
  return 1
}
export -f picker_term
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf "$T" ~/plans; mkdir -p "$T" ~/demo/notes ~/plans
    printf 'mine\n' >notes/mine.md; printf 'draft\n' >notes/failed.md; printf 'old\n' >~/plans/script.md
    git add -A && git -c user.email=box@x -c user.name=box commit -qm 'notes' >/dev/null
    made=$(app space ~/demo)
    space=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    read -r tab term < <(app do tab.new "{\"name\":\"agent A\",\"space\":\"$space\",\"folder\":\"$HOME/demo\",\"argv\":[\"pi\",\"--tools\",\"+codemode\"]}" |
      python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["tab"], d["terminal"])')
    app do tab.close "{\"id\":\"$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')\",\"confirmed\":true}" >/dev/null || true
    app until "app screen $term | grep -q mock-1" 30
    # A's turns: read greet.js; a failed edit; a codemode edit of ~/plans/script.md;
    # start the helper (hc run, from A's bash: the helper's parent is A).
    python3 - "$HOME" <<'PY'
import json, sys
helper = ("hc run --bg --name helper -- pi --tools read,write "
          "'Write notes/c.md' >/dev/null && echo started")
json.dump({"turns": [
  {"text": "Reading.", "tools": [{"name": "read", "args": {"path": "src/greet.js"}}]},
  {"text": "Editing.", "tools": [{"name": "edit", "args": {"path": "notes/failed.md",
      "edits": [{"oldText": "not there", "newText": "x"}]}}]},
  {"text": "Script.", "tools": [{"name": "codemode", "args": {"code":
      "await tools.edit({path: '~/plans/script.md', edits: [{oldText: 'old', newText: 'new by a script'}]}); return 1"}}]},
  {"text": "Starting a helper.", "tools": [{"name": "bash", "args": {"command": helper}}]},
  {"text": "The helper is on it."}]}, open("/proof/scenario.json", "w"))
PY
    app hc send "$term" "Get a helper to write notes/c.md" >/dev/null
    app hc wait "$term" --timeout 90 >/dev/null
    # The helper's session starts at turn 0 again: its own script.
    python3 - <<'PY'
import json
json.dump({"turns": [
  {"text": "Writing.", "tools": [{"name": "write", "args": {"path": "notes/c.md", "content": "by the helper\n"}}]},
  {"text": "Wrote notes/c.md."}]}, open("/proof/scenario.json", "w"))
PY
    app until "app hc get helper --json | grep -q '\"parent\"'" 30
    app until "[ -f notes/c.md ]" 60
    app hc wait helper --timeout 60 >/dev/null || true
    # The person's own edit, in nvim (here: the shell), not the agent's.
    printf 'mine, edited\n' >notes/mine.md
    app hc get helper --json | python3 -c 'import json,sys; d=json.load(sys.stdin); print("helper", d["address"], "parent", d["parent"])'
    git status --short
    app do tab.select "{\"id\":\"$tab\"}" >/dev/null
    app do pane.focus "{\"terminal\":\"$term\"}" >/dev/null
    sleep 1
    ;;
  play) # cmd-o (Super+o on Linux) in agent A's tab
    app sequence '[["move",900,500,640,400,10],["sleep",0.5]]'
    app key o Super_L
    sleep 3
    ;;
  check)
    picker=
    for _ in $(seq 50); do picker=$(picker_term) && break; sleep 0.2; done
    [ -n "$picker" ] || { echo "FAIL cmd-o opened no picker in agent A's tab"; exit 1; }
    for _ in $(seq 25); do app screen "$picker" | grep -q 'notes/mine\.md' && break; sleep 0.2; done
    screen=$(app screen "$picker")
    printf '%s\n' "$screen" >"$SCENE_OUT/picker.txt"
    printf '%s\n' "$screen" | sed -n '1,12p'
    row() { printf '%s\n' "$screen" | grep "$1" || true; }
    fail=
    row 'notes/c\.md' | grep -q '↳helper' || fail="$fail; the helper's notes/c.md is not listed marked ↳helper"
    row 'notes/c\.md' | grep -q 'new' || fail="$fail; notes/c.md has no new badge"
    row 'plans/script\.md' | grep -q . || fail="$fail; ~/plans/script.md, edited by a codemode script, is not listed"
    row 'plans/script\.md' | grep -q 'git' && fail="$fail; ~/plans/script.md is listed under git"
    [ -z "$(row 'notes/failed\.md')" ] || fail="$fail; notes/failed.md, an edit that failed, is listed"
    row 'notes/mine\.md' | grep -q 'git' || fail="$fail; the person's own notes/mine.md is not under git"
    row 'src/greet\.js' | grep -q . || fail="$fail; A's read of src/greet.js is not listed"
    # The agent's files come before git's.
    order=$(printf '%s\n' "$screen" | grep -oE 'notes/c\.md|plans/script\.md|greet\.js|notes/mine\.md' | tr '\n' ' ')
    [ "$order" = "notes/c.md plans/script.md greet.js notes/mine.md " ] || fail="$fail; rows out of order: $order"
    [ -z "$fail" ] || { echo "FAIL${fail#;}"; exit 1; }
    echo "ok: notes/c.md (new, ↳helper), the codemode edit of ~/plans/script.md, no failed edit, src/greet.js read, the person's notes/mine.md under git"
    ;;
esac
