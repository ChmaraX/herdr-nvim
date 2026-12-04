#!/usr/bin/env bash
# side: app
# Scene (#87): in a large repo with an agent, cmd-o opens the picker dialog at
# once and gathers the agent's files while it shows. Before, nothing showed
# until `pick-file` had read the agent's session and run git over the whole
# repo (about 2 s here). Also: typing while it loads already finds repo files,
# "loading agent files…" turns into "N files", and a space with no agent
# still says why instead of opening an empty dialog.
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-opens-at-once.sh --run after
set -euo pipefail
REPO=$HOME/big
T=/tmp/scene-pick
# "At once", as this box times it (its own polling and filming add a few
# hundred ms): before 2.0-3.6 s, after 0.6-0.9 s.
LIMIT_MS=1300
# cmd-o's dialog is open: the app lists an overlay (`app dialog` looks for one
# named herdr-nvim; this dialog is listed as "layout").
overlay() { app status | tr -d ' \n' | grep -q '"overlays":\["'; }
picker_term() {
  local t
  for t in $(app hc ls --json | python3 -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"] if t["state"]=="live"]'); do
    app hc get "$t" --json | grep -q '"picker"' && { echo "$t"; return 0; }
  done
  return 1
}
export -f overlay picker_term
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf "$REPO" "$T"; mkdir -p "$REPO" "$T" "$HOME/plain"
    cd "$REPO"
    # 300 packages x 200 files committed, 60000 untracked build files, a
    # formatter's touch on 100 packages, and the agent's own edit.
    python3 - <<'PY'
import os
for d in range(300):
    os.makedirs(f"pkg{d:03}/src", exist_ok=True)
    for f in range(200):
        with open(f"pkg{d:03}/src/mod{f:03}.js", "w") as fh:
            fh.write(f"export const v{f} = {d};\n")
PY
    git init -q && git add -A && git -c user.email=s@x -c user.name=s commit -qm init
    python3 - <<'PY'
import os
os.makedirs("gen", exist_ok=True)
for f in range(60000):
    with open(f"gen/out{f:05}.js", "w") as fh:
        fh.write("x\n")
PY
    for d in $(seq 1 100); do for f in pkg$(printf %03d "$d")/src/*.js; do echo '// fmt' >>"$f"; done; done
    echo 'export const added = 1;' >>pkg042/src/mod007.js
    # A stand-in agent: reports itself to the app as pi (OSC 7501) and names
    # the file it edited, as an agent's summary does.
    cat >"$T/agent.py" <<'PY'
import sys, time
sys.stdout.write("\033]7501;state=idle:app=pi\033\\agent: I edited pkg042/src/mod007.js:2\r\n")
sys.stdout.flush()
while True: time.sleep(60)
PY
    # A space with no agent, for check's no-agent case.
    app space "$HOME/plain" plain >/dev/null
    space=$(app space "$REPO" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    argv=$(python3 -c 'import json,sys; print(json.dumps(sys.argv[1:]))' python3 -u "$T/agent.py")
    made=$(app do tab.new "{\"name\":\"agent\",\"space\":\"$space\",\"folder\":\"$REPO\",\"argv\":$argv}")
    agent=$(echo "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["terminal"])')
    app do tab.select "{\"id\":\"$(echo "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')\"}" >/dev/null
    app until "app screen $agent | grep -q mod007" 20
    echo "$agent" >"$T/agent"
    # Warm the disk caches with one pick, then close it: play times the
    # steady state.
    app do pane.focus "{\"terminal\":\"$agent\"}" >/dev/null
    app do herdr-nvim.pick >/dev/null
    app until overlay 30
    app until 'app screen $(picker_term) | grep -Eq "[0-9]+ files"' 30
    app key Escape; app until '! overlay' 10
    app do pane.focus "{\"terminal\":\"$agent\"}" >/dev/null
    app move 640 600 640 600
    sleep 1
    ;;
  play) # cmd-o; as soon as the dialog shows, type a file name
    app key o Super_L
    date +%s%3N >"$T/pressed"
    for _ in $(seq 300); do overlay && break; sleep 0.02; done
    date +%s%3N >"$T/shown"
    # Type once the picker's prompt is drawn (keys before it are lost).
    for _ in $(seq 100); do term=$(picker_term) && app screen "$term" | grep -q '›' && break; sleep 0.05; done
    app screen "$term" | grep -Eo 'loading agent files…|[0-9]+ files' | head -1 >"$T/typed-at.txt" || true
    app type mod007
    # The first search waits for fff's index of the repo (up to 3 s).
    for _ in $(seq 40); do app screen "$term" | grep -q 'src/mod007\.js' && break; sleep 0.1; done
    app screen "$term" >"$T/typed.txt" || true
    sleep 3
    ;;
  check)
    [ -s "$T/shown" ] || { echo "FAIL the picker dialog never showed after cmd-o"; exit 1; }
    ms=$(( $(cat "$T/shown") - $(cat "$T/pressed") ))
    echo "cmd-o to the picker dialog: ${ms} ms (limit ${LIMIT_MS} ms)"
    [ "$ms" -le "$LIMIT_MS" ] ||
      { echo "FAIL cmd-o showed nothing for over ${LIMIT_MS} ms in a large repo before the picker dialog appeared"; exit 1; }
    echo "typed 'mod007' while the count said: $(cat "$T/typed-at.txt")"; head -6 "$T/typed.txt"
    grep -q 'src/mod007\.js' "$T/typed.txt" ||
      { echo "FAIL typing as the dialog opened found no repo file"; exit 1; }
    term=$(picker_term) || { echo "FAIL no picker behind the dialog"; exit 1; }
    app key u Control_L
    app until "app screen $term | grep -Eq '[1-9][0-9]* files'" 15 ||
      { echo "FAIL the dialog never filled in with the agent's files"; app screen "$term" | head -4; exit 1; }
    echo "filled in: $(app screen "$term" | grep -Eo '[0-9]+ files' | head -1)"
    app key Escape; app until '! overlay' 10
    # No agent: pick-file says so (the mod's toast) and opens no dialog.
    plain=$(app ls | python3 -c 'import json,sys; print([s["id"] for s in json.load(sys.stdin)["spaces"] if s["name"]=="plain"][0])')
    tab=$(app ls | python3 -c 'import json,sys; print([t["id"] for s in json.load(sys.stdin)["spaces"] if s["name"]=="plain" for t in s["tabs"]][0])')
    # What cmd-o runs there (pick.js), in the app's env as `app open` calls it.
    out=$(for v in $(env | grep -oE '^(HERDR_[A-Z_]+|HC_[A-Z_]+)=' | tr -d =); do unset "$v"; done
      export DISPLAY=:9 XDG_RUNTIME_DIR=/tmp/xdg; . /home/box/app/env
      "$HERDR_APP_HOME/mods/herdr-nvim/bin/herdr-nvim" pick-file --ctx "{\"space\":\"$plain\",\"tab\":\"$tab\"}")
    echo "no agent: $out"
    echo "$out" | grep -q 'No agent in this space' ||
      { echo "FAIL cmd-o in a space without an agent does not say there is no agent"; exit 1; }
    echo "ok: the dialog showed in ${ms} ms, typing found repo files while it loaded, and no agent still says so"
    ;;
  crop) echo '1280:820:0:0' ;;
esac
