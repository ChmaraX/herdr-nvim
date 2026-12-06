#!/usr/bin/env bash
# side: tui
# Scene: prefix+o lists what the agent really did. pi reads src/greet.js,
# tries an edit of notes/failed.md whose text isn't there (it fails), and
# runs a codemode script that edits ~/plans/script.md (outside the repo:
# only pi's log knows it, on the script's result). The person changes
# notes/mine.md themself. The list must show ~/plans/script.md (edited),
# src/greet.js (read), notes/mine.md under git, and no notes/failed.md.
# Before: the failed edit was listed and the script's edit was not.
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-what-worked-tui.sh --run after
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf ~/plans; mkdir -p ~/demo/notes ~/plans
    printf 'mine\n' >notes/mine.md; printf 'draft\n' >notes/failed.md; printf 'old\n' >~/plans/script.md
    git add -A && git -c user.email=box@x -c user.name=box commit -qm 'notes' >/dev/null
    # The person's own change (in nvim, say): no agent's log names it.
    printf 'mine, edited\n' >notes/mine.md
    python3 - <<'PY'
import json
json.dump({"turns": [
  {"text": "Reading.", "tools": [{"name": "read", "args": {"path": "src/greet.js"}}]},
  {"text": "Editing.", "tools": [{"name": "edit", "args": {"path": "notes/failed.md",
      "edits": [{"oldText": "not there", "newText": "x"}]}}]},
  {"text": "Script.", "tools": [{"name": "codemode", "args": {"code":
      "await tools.edit({path: '~/plans/script.md', edits: [{oldText: 'old', newText: 'new by a script'}]}); return 1"}}]},
  {"text": "All done."}]}, open("/proof/scenario.json", "w"))
PY
    ;;
  play)
    cat <<'TAPE'
Type "pi --tools +codemode"
Enter
Wait+Screen /mock-1/
Type "go"
Enter
Wait+Screen /All done/
Sleep 500ms
Ctrl+B
Type "o"
Wait+Screen /[0-9]+ files/
Sleep 2s
TAPE
    ;;
  check)
    # The popup only: the columns from its frame's left edge (pi's own
    # transcript beside it names the files too).
    screen=$(python3 - "$SCENE_SCREEN" <<'PY'
import sys
lines = open(sys.argv[1]).read().splitlines()
col = next((l.index("┌open file") for l in lines if "┌open file" in l), 0)
print("\n".join(l[col:] for l in lines))
PY
)
    printf '%s\n' "$screen" | grep -E 'files|greet|notes|plans' | head -12
    row() { printf '%s\n' "$screen" | grep "$1" || true; }
    fail=
    row 'plans/script\.md' | grep -q . || fail="$fail; ~/plans/script.md, edited by a codemode script, is not listed"
    row 'greet\.js' | grep -q . || fail="$fail; src/greet.js, which pi read, is not listed"
    [ -z "$(row 'notes/failed\.md')" ] || fail="$fail; notes/failed.md is listed though pi's edit of it failed"
    row 'notes/mine\.md' | grep -q 'git' || fail="$fail; the person's notes/mine.md is not under git"
    [ -z "$fail" ] || { echo "FAIL${fail#;}"; exit 1; }
    echo "ok: the script's edit and the read are listed, the failed edit is not, the person's change is under git"
    ;;
esac
