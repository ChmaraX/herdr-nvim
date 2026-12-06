#!/usr/bin/env bash
# side: app
# Scene (#97): two Claude Code agents work in the same folder (~/demo), each in
# its own tab of the Herdr app. Agent A edits src/a.md; then agent B edits
# src/b.md, so B's session log is the newest. cmd-o in agent A's tab must list
# A's own file. With the bug it lists B's (the newest log in the folder wins).
# A third Claude, C, has just started: it has its record but no transcript
# yet. cmd-o in C's tab must list neither A's nor B's file.
# The stand-in Claude writes what real Claude Code writes: its transcript in
# ~/.claude/projects/<cwd slug>/<id>.jsonl and ~/.claude/sessions/<pid>.json.
#   tests/e2e/box scene <item> tests/e2e/scenes/claude-session-by-pid.sh --run before
set -euo pipefail
S=/tmp/claude-standin
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p "$S" ~/demo/src
    ln -sf "$(command -v python3)" "$S/claude"   # the process is named claude
    cat >"$S/agent.py" <<'PY'
import json, os, sys, time, uuid, termios, tty
name, edited = sys.argv[1], sys.argv[2]
home, cwd, pid = os.path.expanduser("~"), os.getcwd(), os.getpid()
sid = str(uuid.uuid4())
now_ms = int(time.time() * 1000)
iso = time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime())
claude = os.path.join(home, ".claude")
proj = os.path.join(claude, "projects", cwd.replace("/", "-"))
os.makedirs(proj, exist_ok=True)
os.makedirs(os.path.join(claude, "sessions"), exist_ok=True)
# Claude Code's process record, as it writes it on start.
json.dump({"pid": pid, "sessionId": sid, "cwd": cwd, "startedAt": now_ms, "kind": "interactive"},
          open(os.path.join(claude, "sessions", f"{pid}.json"), "w"))
common = {"sessionId": sid, "cwd": cwd, "version": "2.1.291", "gitBranch": "main", "userType": "external"}
rows = [
    {"parentUuid": None, "isSidechain": False, **common, "type": "user",
     "message": {"role": "user", "content": f"Update {edited}"}, "uuid": "u1", "timestamp": iso},
    {"parentUuid": "u1", "isSidechain": False, **common, "type": "assistant",
     "message": {"role": "assistant", "content": [{"type": "tool_use", "id": "toolu_e", "name": "Edit",
       "input": {"file_path": f"{cwd}/{edited}", "old_string": "draft", "new_string": f"done by {name}"}}]},
     "uuid": "u2", "timestamp": iso},
    {"parentUuid": "u2", "isSidechain": False, **common, "type": "user",
     "message": {"role": "user", "content": [{"type": "tool_result", "tool_use_id": "toolu_e",
       "content": "The file has been updated."}]}, "uuid": "u3", "timestamp": iso},
]
if edited != "-":  # "-": a fresh session, no transcript yet
    with open(os.path.join(proj, f"{sid}.jsonl"), "w") as f:
        f.write("".join(json.dumps(r) + "\n" for r in rows))
out = sys.stdout
out.write("\033]7501;state=idle:app=claude\033\\")
out.write(f"\r\n Claude Code (box stand-in) - agent {name}\r\n Done: one edit.\r\n> ")
out.flush()
fd = sys.stdin.fileno()
tty.setraw(fd)
while os.read(fd, 4096):
    pass
PY
    # Both files exist and are committed: git shows no changes, so what cmd-o
    # lists comes from the session log only.
    printf 'done by A\n' >src/a.md; printf 'done by B\n' >src/b.md
    git add -A && git -c user.email=box@x -c user.name=box commit -qm 'agents' >/dev/null
    made=$(app space ~/demo)
    space=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    first=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')
    tab() { # tab <name> <file>: a tab running the stand-in; prints tab and terminal
      app do tab.new "$(python3 -c 'import json,sys; print(json.dumps({"name": sys.argv[1], "space": sys.argv[2],
        "folder": sys.argv[3], "argv": [sys.argv[4], sys.argv[5], sys.argv[1][-1], sys.argv[6]]}))' \
        "$1" "$space" "$HOME/demo" "$S/claude" "$S/agent.py" "$2")" |
        python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["tab"], d["terminal"])'
    }
    read -r tab_a term_a < <(tab "agent A" src/a.md)
    app until "app screen $term_a | grep -q 'agent A'" 15
    sleep 1.5                                   # B's log is written later: the newest
    read -r tab_b term_b < <(tab "agent B" src/b.md)
    app until "app screen $term_b | grep -q 'agent B'" 15
    read -r tab_c term_c < <(tab "agent C" -)
    app until "app screen $term_c | grep -q 'agent C'" 15
    app do tab.close "{\"id\":\"$first\",\"confirmed\":true}" >/dev/null || true
    app do tab.select "{\"id\":\"$tab_a\"}" >/dev/null
    app do pane.focus "{\"terminal\":\"$term_a\"}" >/dev/null
    echo "$tab_a $term_a $tab_b $term_b $tab_c $term_c" >"$S/ids"
    ls -l --time-style=+%T ~/.claude/sessions ~/.claude/projects/*/
    sleep 1
    ;;
  play) # cmd-o (Super+o on Linux) in agent A's tab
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
    [ -n "$picker" ] || { echo "FAIL cmd-o opened no picker in agent A's tab"; exit 1; }
    for _ in $(seq 25); do app screen "$picker" | grep -qE 'src/[ab]\.md' && break; sleep 0.2; done
    screen=$(app screen "$picker")
    printf '%s\n' "$screen" >"$SCENE_OUT/picker.txt"
    printf '%s\n' "$screen" | sed -n '1,15p'
    if printf '%s\n' "$screen" | grep -q 'src/b\.md' && ! printf '%s\n' "$screen" | grep -q 'src/a\.md'; then
      echo "FAIL cmd-o in agent A's tab lists src/b.md, agent B's file, not A's own src/a.md"; exit 1
    fi
    printf '%s\n' "$screen" | grep -q 'src/a\.md' ||
      { echo "FAIL cmd-o in agent A's tab does not list A's own src/a.md"; exit 1; }
    if printf '%s\n' "$screen" | grep -q 'src/b\.md'; then
      echo "FAIL cmd-o in agent A's tab also lists src/b.md, agent B's file"; exit 1
    fi
    # C, fresh: what pick-file lists for it (as cmd-o in its tab runs it).
    read -r _ _ _ _ tab_c term_c <"$S/ids"
    space=$(app ls | python3 -c 'import json,sys; print([s["id"] for s in json.load(sys.stdin)["spaces"] if s["tabs"]][0])')
    bin=$(ls -d /home/box/app/data/herdr-nvim/app/*/bin/herdr-nvim | head -1)
    c_list=$(env -i HOME="$HOME" PATH="$PATH" HERDR_NVIM_HOST=app XDG_STATE_HOME=/home/box/app/state \
      XDG_RUNTIME_DIR=/tmp/xdg HC_SESSION="$(ls /home/box/app/state/herdr-core)" \
      "$bin" pick-file --list --ctx "{\"space\":\"$space\",\"tab\":\"$tab_c\",\"terminal\":\"$term_c\"}" | tail -1)
    printf '%s\n' "$c_list" >"$SCENE_OUT/agent-c.json"
    # The rows cmd-o lists (not the repo's files, found only by typing).
    c_rows=$(printf '%s' "$c_list" | python3 -c 'import json,sys
for c in json.load(sys.stdin)["candidates"]:
    if c.get("session", True) and c.get("kind") != "repo": print(c["path"])')
    if printf '%s' "$c_rows" | grep -qE 'src/[ab]\.md'; then
      echo "FAIL cmd-o for agent C, fresh with no log yet, lists another agent's file: $c_rows"; exit 1
    fi
    echo "ok: cmd-o in agent A's tab lists A's own src/a.md, not B's src/b.md; fresh agent C lists neither"
    ;;
esac
