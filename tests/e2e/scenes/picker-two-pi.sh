#!/usr/bin/env bash
# side: app
# Scene: two pi agents work in the same folder (~/demo), each in its own tab.
# Agent A writes notes/a.md; then agent B writes notes/b.md, so B's session
# log is the newest in the folder. Both files are committed, so git lists
# nothing and the rows come from the logs only. cmd-o in A's tab must list
# A's notes/a.md and not B's notes/b.md. Before, the app took the newest log
# in the folder: B's. Now it reads A's own: the session pi reported to its
# terminal (OSC 7577).
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-two-pi.sh --run after
set -euo pipefail
T=/tmp/scene-two-pi
picker_term() {
  local t
  for t in $(app hc ls --json | python3 -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"] if t["state"]=="live"]'); do
    app hc get "$t" --json | grep -q '"picker"' && { echo "$t"; return 0; }
  done
  return 1
}
# The scripted model's next answers: write $1 (mock-llm/server.mjs re-reads
# its scenario on every request).
script_write() {
  printf '{"turns":[{"text":"Writing %s.","tools":[{"name":"write","args":{"path":"%s","content":"by %s\\n"}}]},{"text":"Wrote %s."}]}\n' \
    "$1" "$1" "$2" "$1" >/proof/scenario.json
}
# An agent tab running pi in ~/demo; prints its tab and terminal.
pi_tab() {
  app do tab.new "{\"name\":\"$1\",\"space\":\"$(cat $T/space)\",\"folder\":\"$HOME/demo\",\"argv\":[\"pi\"]}" |
    python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["tab"], d["terminal"])'
}
export -f picker_term
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf "$T"; mkdir -p "$T" ~/demo/notes
    made=$(app space ~/demo)
    printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])' >"$T/space"
    first=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')
    read -r tab_a term_a < <(pi_tab "agent A")
    read -r tab_b term_b < <(pi_tab "agent B")
    app until "app screen $term_a | grep -q mock-1" 30
    app until "app screen $term_b | grep -q mock-1" 30
    script_write notes/a.md A
    app hc send "$term_a" "Write notes/a.md" >/dev/null
    app hc wait "$term_a" --timeout 60 >/dev/null
    sleep 1.5                                   # B's log is written later: the newest
    script_write notes/b.md B
    app hc send "$term_b" "Write notes/b.md" >/dev/null
    app hc wait "$term_b" --timeout 60 >/dev/null
    cat notes/a.md notes/b.md
    git add -A && git -c user.email=box@x -c user.name=box commit -qm 'agents' >/dev/null
    app do tab.close "{\"id\":\"$first\",\"confirmed\":true}" >/dev/null || true
    app do tab.select "{\"id\":\"$tab_a\"}" >/dev/null
    app do pane.focus "{\"terminal\":\"$term_a\"}" >/dev/null
    echo "$term_a" >"$T/a"
    ls -l --time-style=+%T.%N ~/.pi/agent/sessions/*/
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
    for _ in $(seq 25); do app screen "$picker" | grep -qE 'notes/[ab]\.md' && break; sleep 0.2; done
    screen=$(app screen "$picker")
    printf '%s\n' "$screen" >"$SCENE_OUT/picker.txt"
    printf '%s\n' "$screen" | sed -n '1,10p'
    if printf '%s\n' "$screen" | grep -q 'notes/b\.md'; then
      echo "FAIL cmd-o in agent A's tab lists notes/b.md, agent B's file"; exit 1
    fi
    printf '%s\n' "$screen" | grep 'notes/a\.md' | grep -q new ||
      { echo "FAIL cmd-o in agent A's tab does not list A's own notes/a.md as new"; exit 1; }
    echo "ok: cmd-o in agent A's tab lists A's notes/a.md (new), not B's notes/b.md"
    ;;
esac
