#!/usr/bin/env bash
# side: app
# Scene (#104): cmd-e on a tab whose nvim is behind another pane's zoom. A tab
# in ~/demo: its shell and, after cmd-e, its nvim beside it. In each tree mode
# (the native Files tree, then `tree = "nvim"`):
#   - no zoom: cmd-e opens, cmd-e closes (native: with the Files panel);
#   - the shell zoomed over nvim: cmd-e ends the zoom and nvim gets the
#     keyboard, nothing closes (native: the Files panel stays);
#   - nvim itself zoomed: cmd-e closes it, as without a zoom.
# Bug: behind the zoom, cmd-e closes the nvim the person can't see; nothing
# visible changes.
#   tests/e2e/box scene <item> tests/e2e/scenes/nvim-behind-zoom.sh --run before
set -euo pipefail
cmde() { app key e Super_L; }
shell() { cat "$SCENE_OUT/shell"; }
cols() { app hc get "$1" --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["cols"])'; }
pane_of() {
  app ls | python3 -c 'import json,sys
print(next(x["pane"] for s in json.load(sys.stdin)["spaces"] for t in s["tabs"] for x in t["terminals"] if x["terminal"] == sys.argv[1]))' "$1"
}
# A zoomed pane draws the tab's width; the one behind it keeps its split width.
zoomed() { # zoomed <terminal> <other>
  [ $(($(cols "$1") - $(cols "$2"))) -gt 10 ]
}
# The tab's nvim on screen: a pane shows it, nothing is zoomed over it, it has the keyboard.
nvim_shown() {
  local nv; nv=$(app nvim) || return 1
  ! zoomed "$(shell)" "$nv" && [ "$(app status | python3 -c 'import json,sys; print(json.load(sys.stdin)["focused_pane"])')" = "$(pane_of "$nv")" ]
}
zoom() { # zoom <terminal> <other>: the person zooms that pane
  app do pane.focus "{\"terminal\":\"$1\"}" >/dev/null
  app do pane.zoom >/dev/null
  app until "zoomed $1 $2" 5
}
open_nvim() { app nvim >/dev/null || { cmde; app until 'app nvim' 10; }; }
# want <step> <condition> <what the user should see>: waits for it, then notes
# whether it held (check reads the notes).
want() {
  if app until "$2" 6; then echo "ok $1" >>"$SCENE_OUT/steps"; else echo "FAIL $1: $3" >>"$SCENE_OUT/steps"; fi
  app shot "$SCENE_OUT/$1.png" >/dev/null
}
export -f cols shell pane_of zoomed nvim_shown
case ${1:?setup, play, check or crop} in
  setup)
    app space ~/demo >/dev/null
    app until '[ "$(app hc ls --json | grep -c "\"state\":\"live\"")" -ge 1 ]' 10
    app hc ls --json | python3 -c 'import json,sys
print(next(t["address"] for t in json.load(sys.stdin)["terminals"] if t.get("state") == "live"))' >"$SCENE_OUT/shell"
    cmde; app until 'app nvim' 20                 # the first nvim brings the welcome card
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    cmde; app until '! app nvim' 10
    : >"$SCENE_OUT/steps"
    ;;
  play)
    # The native Files tree.
    cmde; want native-open 'app nvim && [ "$(app panel)" = files ]' "cmd-e did not open nvim and the Files panel"
    cmde; want native-close '! app nvim && [ "$(app panel)" = hidden ]' "cmd-e did not close nvim and the Files panel"
    open_nvim; zoom "$(shell)" "$(app nvim)" || true
    cmde; want native-behind-zoom 'nvim_shown && [ "$(app panel)" = files ]' \
      "native tree: cmd-e on nvim behind the shell's zoom did not show nvim with the keyboard and the Files panel"
    open_nvim; zoom "$(app nvim)" "$(shell)" || true
    cmde; want native-nvim-zoomed '! app nvim' "native tree: cmd-e on a zoomed nvim did not close it"
    # tree = "nvim": cmd-e is nvim alone (the mod reads the config on each press).
    mkdir -p ~/app/config/herdr-nvim && printf '[app]\ntree = "nvim"\n' >~/app/config/herdr-nvim/config.toml
    cmde; want nvim-open 'app nvim && [ "$(app panel)" = hidden ]' "tree = nvim: cmd-e did not open nvim alone"
    zoom "$(shell)" "$(app nvim)" || true
    cmde; want nvim-behind-zoom 'nvim_shown' "tree = nvim: cmd-e on nvim behind the shell's zoom did not show nvim with the keyboard"
    cmde; want nvim-close '! app nvim' "tree = nvim: cmd-e did not close nvim"
    open_nvim; zoom "$(app nvim)" "$(shell)" || true
    cmde; want nvim-nvim-zoomed '! app nvim' "tree = nvim: cmd-e on a zoomed nvim did not close it"
    ;;
  check)
    cat "$SCENE_OUT/steps"
    [ "$(grep -c '^ok ' "$SCENE_OUT/steps")" = 8 ] || { grep -q '^FAIL ' "$SCENE_OUT/steps" || echo "FAIL play did not reach every step"; exit 1; }
    ;;
esac
