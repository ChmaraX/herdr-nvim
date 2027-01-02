#!/usr/bin/env bash
# side: app
# Scene (#117): Files right after a new tab opens, coming from a tab with Files
# open, opens that tab's nvim beside the tree. The window is on screen. It is a
# race, so each way is pressed several times:
#   button  the two commands the tab bar's Files button runs, with no wait;
#   soon    the same, 30 ms after the tab opened;
#   cmde    cmd-e's command (`mod.open:herdr-nvim`), with no wait;
#   plain   no press: no nvim opens, and the tree hides.
# Before: the new tab has no nvim, so the controller hides the panel; Files
# shows it again before a look saw it hidden, the controller takes that for its
# own hide not done yet, and the app draws nothing more: the tree stays alone.
# `button` may also end with nothing open: both commands came before the
# controller's hide, where showing a shown panel changes nothing, so no mod can
# see the press (the real button is lit then, and a click closes the panel).
# That is counted and printed, not failed; `soon` must open both every time.
# The presses are in setup, not play: filming makes the app draw frames, and a
# frame more can hide the bug. Play films one press.
# PRESSES (default 10) sets how many `button` and `soon` presses; setup has 120 s.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-right-after-new-tab.sh --run after
set -euo pipefail
PRESSES=${PRESSES:-10}
SEEN=$SCENE_OUT/seen
# Straight `herdr-app` calls, in the private app's env: `app do` takes longer
# to start, which is a wait.
. /home/box/app/env
export DISPLAY=:9
button() {
  herdr-app do layout.select '{"stack":"panel-body","child":"files"}' >/dev/null
  herdr-app do layout.show '{"id":"panel"}' >/dev/null
}
soon() { sleep 0.03; button; }
cmde() { herdr-app do mod.open '{"name":"herdr-nvim"}' >/dev/null; }
plain() { :; }
new_tab() { herdr-app do tab.new "{\"name\":\"t\",\"folder\":\"$HOME/one\"}" >/dev/null; }
# press <way> <times>: each in a new tab, then back to the first tab, whose tree
# and nvim are on screen. Notes what is open 2 s after the press (sooner when
# nvim opened).
press() {
  for _ in $(seq "$2"); do
    new_tab; "$1"
    app until 'app nvim' 2 || true
    echo "$1 panel=$(app panel) nvim=$(app nvim >/dev/null && echo open || echo none)" >>"$SEEN"
    app do tab.close '{"confirmed":true}' >/dev/null
    app do tab.select "{\"id\":\"$first\"}" >/dev/null
    app until '[ "$(app panel)" = files ] && app nvim' 8
    sleep 0.5
  done
}
count() { grep -c "^$1" "$SEEN" || true; }
case ${1:?setup, play, check or crop} in
  setup)
    mkdir -p ~/one && printf '# one\n' >~/one/README.md
    : >"$SEEN"
    app space ~/demo >/dev/null
    app until 'app hc ls --json | grep -q live' 10
    cmde; app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    app until '[ "$(app panel)" = files ]' 5
    sleep 1
    first=$(app tab)
    press button "$PRESSES"
    press soon "$PRESSES"
    press cmde 4
    press plain 2
    ;;
  play)
    sleep 1
    new_tab; soon
    sleep 3
    ;;
  check)
    bad=0
    for how in button soon cmde; do
      n=$(count "$how ") both=$(count "$how panel=files nvim=open") alone=$(count "$how panel=files nvim=none")
      echo "$how: of $n presses, tree and nvim $both, the tree alone $alone, nothing $(count "$how panel=hidden nvim=none")"
      [ "$n" -gt 0 ] && [ "$alone" = 0 ] || bad=1
      [ $how = button ] || [ "$both" = "$n" ] || bad=1
    done
    plain=$(count 'plain panel=hidden nvim=none')
    echo "plain: nothing opened in $plain of $(count 'plain ') new tabs"
    [ $bad = 0 ] || { echo "FAIL Files right after a new tab did not open the tab's nvim beside the tree"; exit 1; }
    [ "$plain" = "$(count 'plain ')" ] || { echo "FAIL a new tab with no press kept the tree or opened an nvim"; exit 1; }
    ;;
esac
