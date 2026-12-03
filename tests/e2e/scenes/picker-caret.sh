#!/usr/bin/env bash
# side: tui
# Scene: edit the file picker's query in the middle (#86). The user types
# "ñu bb cc greetjs", then fixes it with the caret keys: Left Left "." puts
# the dot before "js", Ctrl+K and "js" retype the end, Alt+B twice goes back
# a word at a time to "greet", Ctrl+W twice deletes "cc " and "bb ", Ctrl+U
# deletes "ñu " and keeps the rest. The query must end as "greet.js".
# (VHS cannot send Alt+Backspace, so the word deletes are Ctrl+W.)
#   tests/e2e/box scene <item> tests/e2e/scenes/picker-caret.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play
# (prints VHS keys, filmed after herdr starts in ~/demo), check (prints
# FAIL <what is wrong> and exits 1), crop (optional).
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup) : ;;
  play)
    # pi makes the pane an agent, so prefix+o opens the picker.
    cat <<'TAPE'
Type "pi"
Enter
Wait+Screen /mock-1/
Sleep 1s
Ctrl+B
Type "o"
Wait+Screen /esc close/
Sleep 1s
Type@100ms "ñu bb cc greetjs"
Sleep 500ms
Left 2
Type "."
Sleep 500ms
Ctrl+K
Sleep 400ms
Type "js"
Sleep 500ms
Alt+b
Sleep 500ms
Alt+b
Sleep 500ms
Ctrl+W
Sleep 600ms
Ctrl+W
Sleep 600ms
Ctrl+U
Sleep 1.5s
TAPE
    ;;
  check)
    line=$(grep -m1 '› ' "$SCENE_SCREEN" || true)
    echo "query line: $line"
    [ -n "$line" ] || { echo "FAIL the picker's query line is not on screen"; exit 1; }
    q=$(sed -E 's/.*› (.*[^ ])? {2,}[0-9]+ (matches|files).*/\1/' <<<"$line")
    [ "$q" = greet.js ] ||
      { echo "FAIL editing the query mid-line gives \"$q\", not \"greet.js\""; exit 1; }
    grep -q '▌ src/greet.js' "$SCENE_SCREEN" || { echo "FAIL src/greet.js is not the selected match"; exit 1; }
    echo "ok: the caret keys edited the query to greet.js, and src/greet.js is matched" ;;
esac
