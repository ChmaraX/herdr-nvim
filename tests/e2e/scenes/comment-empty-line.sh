#!/usr/bin/env bash
# side: tui
# Scene: in the sidebar, comment on a charwise selection that ends on an empty
# line (#58, fixed in #59). With the bug, nvim shows "Invalid 'end_col'" and
# the comment is lost; fixed, the lines get the comment's rail and callout.
#   tests/e2e/box scene <item> tests/e2e/scenes/comment-empty-line.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play
# (prints VHS keys, filmed after herdr starts in ~/demo), check (prints
# FAIL <what is wrong> and exits 1), crop (optional).
set -euo pipefail
case ${1:?setup, play, check or crop} in
  setup)
    # Line 2 has code, line 3 is empty: the selection is 2-3. Not line 1,
    # where nvim does not draw the callout above the window's top line.
    printf '// notes\nconst a = 1;\n\nconst b = 2;\n' >src/notes.js ;;
  play)
    cat <<'TAPE'
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Type ":e src/notes.js"
Enter
Wait+Screen /const b = 2/
Sleep 500ms
Type "2Gvj\ac"
Wait+Screen /Comment:/
Type "why a constant?"
Sleep 300ms
Enter
Sleep 1.5s
TAPE
    ;;
  check)
    # Screen first: an error leaves nvim at its hit-enter prompt, where it
    # answers no --remote-expr.
    if grep -q "Invalid 'end_col'" "$SCENE_SCREEN"; then
      echo "FAIL the comment was not added: nvim shows Invalid 'end_col'"; exit 1
    fi
    n=$(timeout 5 nvim --server /tmp/herdr-nvim/w1_t1.sock --remote-expr 'luaeval("#require(\"herdr-nvim.comments\").list()")' || echo "?")
    [ "$n" = 1 ] || { echo "FAIL the comment was not added ($n comments)"; exit 1; }
    grep -q "💬 why a constant?" "$SCENE_SCREEN" || { echo "FAIL the comment's callout is not shown"; exit 1; }
    grep -q "▌ const a = 1;" "$SCENE_SCREEN" || { echo "FAIL the commented line has no rail"; exit 1; }
    echo "ok: 1 comment, its callout and rail in the sidebar" ;;
  crop) echo '590:770:810:30' ;;  # the sidebar pane, its message line included
esac
