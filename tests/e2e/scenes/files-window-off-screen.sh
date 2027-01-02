#!/usr/bin/env bash
# side: app
# Scene: cmd-e's command on a tab that never had an nvim opens the tree and
# the tab's nvim together while the app's window draws no frames. Only that
# case: #117 reports the same symptom on app 0.1.21, its steps with the window
# on screen work on the box's 0.1.18 with and without the fix, so a pass here
# does not show #117 is fixed (files-right-after-new-tab.sh: Files with no wait,
# window on screen). The
# layout is a personal clone of `terminals` (no Files slot, so the install
# adds the side panel). The window is off screen (unmapped); a new tab on a
# folder with one README.md, and 2 s later `mod.open:herdr-nvim` from a shell.
# The press is in setup, not play: filming takes `herdr-app shot`s, each makes
# the app draw a frame, and a frame alone made nvim open. Setup notes what is
# open up to 8 s after the press, before any shot; play brings the window back.
# Before: the panel is set to show, and nvim opens only once the window draws.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-window-off-screen.sh --run after
set -euo pipefail
export DISPLAY=:9
T=/tmp/scene-off-screen
files() { app do mod.open '{"name":"herdr-nvim"}' >/dev/null; }
case ${1:?setup, play, check or crop} in
  setup)
    . /home/box/app/env
    mkdir -p "$T" ~/one && printf '# one\n' >~/one/README.md
    app space ~/demo >/dev/null
    app until 'app hc ls --json | grep -q live' 10
    app do layout.switch '{"name":"terminals"}' >/dev/null
    sleep 1
    /opt/herdr-nvim/herdr-app/install.sh --binary /opt/herdr-nvim/bin/herdr-nvim \
      --app-bin "$(command -v herdr-app)" --home "$HERDR_APP_HOME" </dev/null
    grep -q '"added"' "$HERDR_APP_HOME/layouts/terminals-copy.json"
    sleep 2
    # On screen first: opens both, and closes both.
    files; app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    sleep 1; [ "$(app panel)" = files ]
    files; app until '! app nvim' 10; app until '[ "$(app panel)" = hidden ]' 5
    sleep 1
    win=$(xwininfo -root -tree | grep '1280x820' | grep -oE '0x[0-9a-f]+' | head -1)
    [ -n "$win" ]; echo "$win" >"$T/win"
    xdotool windowunmap "$win"; sleep 1
    app do tab.new "{\"name\":\"t\",\"folder\":\"$HOME/one\"}" >/dev/null
    sleep 2
    files
    app until '[ "$(app panel)" = files ] && app nvim' 8 || true
    { app panel; app nvim || echo none; } >"$T/seen"
    ;;
  play)
    sleep 1
    xdotool windowmap "$(cat "$T/win")"
    sleep 3
    ;;
  check)
    panel=$(sed -n 1p "$T/seen") nvim=$(sed -n 2p "$T/seen")
    echo "up to 8 s after Files, window off screen: panel=$panel nvim=$nvim"
    now=$(app panel) now_nvim=$(app nvim || echo none)
    echo "now, window back: panel=$now nvim=$now_nvim"
    [ "$panel" = files ] && [ "$nvim" != none ] ||
      { echo "FAIL Files on a new tab, with the window off screen, did not open the tree and the tab's nvim together"; exit 1; }
    [ "$now" = files ] && [ "$now_nvim" = "$nvim" ] ||
      { echo "FAIL the tree and nvim did not stay open once the window was back"; exit 1; }
    ;;
esac
