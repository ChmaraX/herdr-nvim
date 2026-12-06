#!/usr/bin/env bash
# side: app
# Scene (PR #41, app side): the same Claude stand-in as scene.sh (box-claude-setup:
# the parent reads src/greet.js, a sub-agent writes ~/notes/plan.md and edits
# ~/notes/todo.md), run in a tab of the Herdr app. The app finds the session as
# its session by Claude's record for its process (sessions/<pid>.json). cmd-o
# must list both ~/notes files, marked ↳ with the sub-agent's type; with the
# bug only src/greet.js shows.
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup)
    box-claude-setup
    # The app knows an agent by its status report (as #97's stand-in does).
    cat >/tmp/claude-app <<'SH'
#!/usr/bin/env bash
printf '\033]7501;state=idle:app=claude\033\\'
exec "$HOME/.local/bin/claude"
SH
    chmod +x /tmp/claude-app
    made=$(app space ~/demo)
    space=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    first=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')
    read -r tab term < <(app do tab.new "$(python3 -c 'import json,sys; print(json.dumps({"name": "claude",
      "space": sys.argv[1], "folder": sys.argv[2], "argv": [sys.argv[3]]}))' \
      "$space" "$HOME/demo" /tmp/claude-app)" |
      python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["tab"], d["terminal"])')
    app until "app screen $term | grep -q 'sub-agent wrote the plan'" 15
    app do tab.close "{\"id\":\"$first\",\"confirmed\":true}" >/dev/null || true
    app do tab.select "{\"id\":\"$tab\"}" >/dev/null
    app do pane.focus "{\"terminal\":\"$term\"}" >/dev/null
    sleep 1
    ;;
  play) # cmd-o (Super+o on Linux)
    app sequence '[["move",900,500,640,400,10],["sleep",0.5]]'
    app key o Super_L
    sleep 3
    ;;
  check)
    picker=
    for _ in $(seq 50); do
      for t in $(app hc ls --json | python3 -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"]]'); do
        app hc get "$t" --json | grep -q '"picker"' && { picker=$t; break 2; }
      done
      sleep 0.2
    done
    [ -n "$picker" ] || { echo "FAIL cmd-o opened no picker"; exit 1; }
    for _ in $(seq 25); do app screen "$picker" | grep -q 'greet\.js' && break; sleep 0.2; done
    screen=$(app screen "$picker")
    printf '%s\n' "$screen" >"$SCENE_OUT/picker.txt"
    printf '%s\n' "$screen" | sed -n '1,15p'
    missing=
    printf '%s\n' "$screen" | grep -q 'plan\.md' || missing="$missing plan.md"
    printf '%s\n' "$screen" | grep -q 'todo\.md' || missing="$missing todo.md"
    [ -z "$missing" ] ||
      { echo "FAIL cmd-o does not list the files Claude's sub-agent touched (~/notes/:${missing})"; exit 1; }
    printf '%s\n' "$screen" | grep 'plan\.md' | grep -q 'new' ||
      { echo "FAIL ~/notes/plan.md, written by the sub-agent, has no new badge"; exit 1; }
    for f in plan todo; do
      printf '%s\n' "$screen" | grep "$f\.md" | grep -q '↳general-purpose' ||
        { echo "FAIL ~/notes/$f.md is not marked ↳general-purpose, the sub-agent that touched it"; exit 1; }
    done
    echo "ok: cmd-o lists the sub-agent's ~/notes/plan.md (new) and ~/notes/todo.md, both ↳general-purpose"
    ;;
esac
