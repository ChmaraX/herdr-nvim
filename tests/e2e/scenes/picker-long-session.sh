#!/usr/bin/env bash
# side: app
# Scene: a pi agent with a long session (about 70 MB of log, 6000 tool calls
# over 400 files, compacted 15 times; pi's compactions list the files before
# them) in a large repo (30000 files, 60000 untracked build files). The
# agent's last edit, src/last.js, comes after the last compaction; the first
# files it touched only in the compactions' lists. cmd-o must show the
# agent's files quickly: this scene times `pick-file --list` (what cmd-o
# gathers) to its first rows, and checks both ends of the session are listed.
# Before: the whole log was parsed and git ran over the repo before any row.
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-long-session.sh --run after
set -euo pipefail
T=/tmp/scene-long
# The first rows, as this box times them (its CPU is slower than a Mac's).
LIMIT_MS=400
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
    rm -rf "$T"; mkdir -p "$T" ~/demo/src/gen
    for i in $(seq 0 399); do echo "export const f$i = $i;" >"src/gen/f$i.js"; done
    echo 'export const last = 0;' >src/last.js
    python3 - <<'PY'
import os
for d in range(150):
    os.makedirs(f"vendor/p{d:03}", exist_ok=True)
    for f in range(200):
        open(f"vendor/p{d:03}/m{f:03}.js", "w").write(f"export const v{f} = {d};\n")
PY
    git add -A && git -c user.email=box@x -c user.name=box commit -qm 'gen' >/dev/null
    python3 - <<'PY'
import os
os.makedirs("build", exist_ok=True)
for f in range(60000):
    open(f"build/out{f:05}.js", "w").write("x\n")
for d in range(40):
    for f in range(200):
        open(f"vendor/p{d:03}/m{f:03}.js", "a").write("// fmt\n")
PY
    made=$(app space ~/demo)
    space=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    read -r tab term < <(app do tab.new "{\"name\":\"long\",\"space\":\"$space\",\"folder\":\"$HOME/demo\",\"argv\":[\"pi\"]}" |
      python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["tab"], d["terminal"])')
    app do tab.close "{\"id\":\"$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')\",\"confirmed\":true}" >/dev/null || true
    app until "app screen $term | grep -q mock-1" 30
    # One real turn, so pi has a session file and reports it: edit src/last.js.
    python3 - <<'PY'
import json
json.dump({"turns": [{"text": "Editing.", "tools": [{"name": "edit", "args": {"path": "src/last.js",
  "edits": [{"oldText": "last = 0", "newText": "last = 1"}]}}]}, {"text": "Done."}]},
  open("/proof/scenario.json", "w"))
PY
    app hc send "$term" "Edit src/last.js" >/dev/null
    app hc wait "$term" --timeout 60 >/dev/null
    log=$(ls -t ~/.pi/agent/sessions/*/*.jsonl | head -1)
    # Grow it to about 80 MB before its last turn, shaped as a real long
    # session is (measured on one of 85 MB): assistant messages with thinking
    # and edit arguments, tool results, and extensions' custom entries, with
    # a compaction every 400 calls.
    python3 - "$log" <<'PY'
import json, sys
log = sys.argv[1]
lines = open(log).read().splitlines()
head, tail = lines[:2], lines[2:]
words = ("the agent reads the file then edits the function and runs the tests again "
         "because the last change broke one of them ").split()
def text(n, seed):
    return " ".join(words[(seed + i) % len(words)] for i in range(n))
out = []
def ts(i): return "2026-12-0%dT%02d:%02d:%02d.000Z" % (1 + i // 40000 % 4, i // 3600 % 24, i // 60 % 60, i % 60)
usage = {"input": 1200, "output": 300, "cacheRead": 90000, "cacheWrite": 0, "totalTokens": 91500,
         "cost": {"input": 0.01, "output": 0.02, "cacheRead": 0.03, "cacheWrite": 0, "total": 0.06}}
for i in range(6000):
    path = f"src/gen/f{i % 400}.js"
    edit = i % 7 == 0
    args = ({"path": path, "edits": [{"oldText": text(150, i), "newText": text(160, i + 1)}]}
            if edit else {"path": path, "offset": 1, "limit": 200})
    out.append(json.dumps({"type": "message", "id": f"a{i}", "parentId": f"u{i}", "timestamp": ts(i),
        "message": {"role": "assistant", "content": [
            {"type": "thinking", "thinking": text(300, i), "thinkingSignature": "sig" * 40},
            {"type": "text", "text": text(40, i + 2)},
            {"type": "toolCall", "id": f"c{i}", "name": "edit" if edit else "read", "arguments": args}],
          "api": "anthropic-messages", "provider": "anthropic", "model": "claude-opus-5-5",
          "usage": usage, "stopReason": "toolUse", "timestamp": 1796000000000 + i}}))
    out.append(json.dumps({"type": "message", "id": f"r{i}", "parentId": f"a{i}", "timestamp": ts(i),
        "message": {"role": "toolResult", "toolCallId": f"c{i}", "toolName": "edit" if edit else "read",
            "content": [{"type": "text", "text": text(700, i + 3)}], "details": {"diff": text(60, i)},
            "isError": False, "timestamp": 1796000000000 + i}}))
    out.append(json.dumps({"type": "custom", "customType": "plan-state", "id": f"x{i}", "parentId": f"r{i}",
        "timestamp": ts(i), "data": {"phase": "work", "items": [{"id": n, "subject": text(12, n),
            "status": "pending", "notes": text(40, n)} for n in range(12)]}}))
    if i % 400 == 399:
        seen = sorted({f"src/gen/f{j % 400}.js" for j in range(i + 1)})
        out.append(json.dumps({"type": "compaction", "id": f"k{i}", "parentId": f"x{i}", "timestamp": ts(i),
            "summary": text(900, i), "firstKeptEntryId": f"x{i}", "tokensBefore": 180000,
            "details": {"readFiles": seen, "modifiedFiles": []}}))
open(log, "w").write("\n".join(head + out + tail) + "\n")
PY
    ls -l "$log"
    echo "$tab $term $space" >"$T/ids"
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
    read -r tab term space <"$T/ids"
    # pick-file --list prints the agent's rows as soon as it has them (then
    # again with git's): timed to its first line, as the app's mod runs it.
    bin=$(ls -d /home/box/app/data/herdr-nvim/app/*/bin/herdr-nvim | head -1)
    status=0
    python3 - "$bin" "$space" "$tab" "$term" "$LIMIT_MS" <<'PY' >"$SCENE_OUT/timing.txt" || status=$?
import json, os, subprocess, sys, time
binary, space, tab, term, limit = sys.argv[1:]
env = {"HOME": os.environ["HOME"], "PATH": os.environ["PATH"], "HERDR_NVIM_HOST": "app",
       "XDG_STATE_HOME": "/home/box/app/state", "XDG_RUNTIME_DIR": "/tmp/xdg",
       "HC_SESSION": os.listdir("/home/box/app/state/herdr-core")[0]}
ctx = json.dumps({"space": space, "tab": tab, "terminal": term})
t0 = time.monotonic()
p = subprocess.Popen([binary, "pick-file", "--list", "--ctx", ctx], stdout=subprocess.PIPE, env=env, text=True)
first = p.stdout.readline()
ms = int((time.monotonic() - t0) * 1000)
rest = p.stdout.read(); p.wait()
last = json.loads((rest.strip().splitlines() or [first])[-1])
# The agent's 401 files lead the list; vendor's 8000 changes follow under git.
listed = [c["path"] for c in last["candidates"] if c.get("session", True) and c.get("kind") != "repo"]
print(f"pick-file to its first rows: {ms} ms (limit {limit} ms); to the last: {int((time.monotonic() - t0) * 1000)} ms; {len(listed)} files listed")
ok = any(p.endswith("src/last.js") for p in listed) and any(p.endswith("src/gen/f0.js") for p in listed)
listed = listed[:401]
print("lists src/last.js (after the last compaction) and src/gen/f0.js (only before it):", ok)
sys.exit(0 if ok and ms <= int(limit) else 1)
PY
    cat "$SCENE_OUT/timing.txt"
    picker=$(picker_term) && app screen "$picker" | sed -n '1,6p'
    [ "$status" = 0 ] || { echo "FAIL $(head -1 "$SCENE_OUT/timing.txt"), or the session's first or last files are missing"; exit 1; }
    echo "ok: $(head -1 "$SCENE_OUT/timing.txt")"
    ;;
esac
