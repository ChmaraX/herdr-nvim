#!/usr/bin/env bash
# side: tui
# Scene: a version manager's python3 (a shim in /opt/box/bin, which herdr's
# PATH lists ahead of /usr/bin) must be the one the sidebar's nvim runs (#115).
# With the bug, herdr-nvim puts /usr/local/bin:/usr/bin:/bin in front of the
# PATH it inherits, so `:!command -v python3` in the sidebar prints
# /usr/bin/python3; fixed, it prints the shim, as the shell in the tab does.
#   tests/e2e/box scene <item> tests/e2e/scenes/sidebar-path-order.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play
# (prints VHS keys, filmed after herdr starts in ~/demo), check (prints
# FAIL <what is wrong> and exits 1), crop (optional).
set -euo pipefail
SHIM=/opt/box/bin/python3
case ${1:?setup, play, check or crop} in
  setup)
    # Stands in for a mise/pyenv shim: runs the real python3, from a dir
    # ahead of /usr/bin on herdr's PATH. Not ~/.local/bin: herdr lives there,
    # and its folder (HERDR_BIN_PATH) was put first even with the bug.
    printf '#!/bin/sh\nexec /usr/bin/python3 "$@"\n' >"$SHIM"
    chmod +x "$SHIM" ;;
  play)
    cat <<TAPE
Type "command -v python3"
Enter
Sleep 1s
Ctrl+B
Type "e"
Wait+Screen /\[No Name\]/
Sleep 1s
Type ":!command -v python3"
Enter
Wait+Screen /Press ENTER/
Sleep 1.5s
TAPE
    ;;
  check)
    # The sidebar's `:!` output sits above its hit-enter prompt.
    got=$(grep -B3 'Press ENTER' "$SCENE_SCREEN" | grep -o '/[^ ]*/python3' | tail -1 || true)
    echo "sidebar python3: ${got:-<none>}"
    [ "$got" = "$SHIM" ] ||
      { echo "FAIL the sidebar's nvim runs ${got:-no python3}, not the one first on PATH ($SHIM)"; exit 1; }
    echo "ok: the sidebar's nvim runs the python3 first on herdr's PATH" ;;
  crop) echo "1400:800:0:0" ;;
esac
