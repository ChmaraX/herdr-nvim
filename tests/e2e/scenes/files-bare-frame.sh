#!/usr/bin/env bash
# side: app
# Scene (#109): the layout's Files block can ask for a frameless panel with
# `bare` (Herdr app 0.1.20's `main` gives it one); herdr-nvim replaced that
# block and keeps it in `props.replaces`. With the bug the tree always draws
# its rounded, bordered card - the only framed thing in the flat layout.
# Fixed, a bare tree draws like the shipped `files` mod: no card, no
# separator lines, a 32px header - and, while it has the keyboard, a 1px
# accent focus line (the check covers both states).
# The box's app (0.1.18) predates the `bare` layout, so setup writes the prop
# where the tree reads it (the replaced block's props) into the live layout,
# exactly as 0.1.20's layout has it; the rest is the person's steps.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-bare-frame.sh --run before
set -euo pipefail
APP_HOME=/home/box/app   # the box's private app home (`app up` made it)
case ${1:?setup, play, check or crop} in
  setup)
    # What 0.1.20's `main` gives the Files block: bare. The install put
    # herdr-nvim in its place and kept the old block in `props.replaces`;
    # layouts are live, the app follows the file within a second.
    HERDR_APP_HOME=$APP_HOME/home python3 - <<'PY'
import json, os
path = os.path.join(os.environ["HERDR_APP_HOME"], "layouts", "main-copy.json")
layout = json.load(open(path))
def visit(node):
    if isinstance(node, dict):
        props = node.get("props")
        if node.get("mod") == "herdr-nvim" and isinstance(props, dict) and "replaces" in props:
            props["replaces"].setdefault("props", {})["bare"] = True
            return True
        return any(visit(v) for v in node.values())
    return isinstance(node, list) and any(visit(v) for v in node)
assert visit(layout), "no herdr-nvim files block in the layout"
json.dump(layout, open(path, "w"), indent=2)
PY
    printf 'one\n' >a.txt && mkdir -p sub && printf 'two\n' >sub/b.txt
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null          # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app until '[ "$(app panel)" = files ]' 10
    ;;
  play) # the person looks down the tree: the header, then the rows
    app sequence '[["move",1000,70,1000,420,35],["sleep",1.5]]'
    ;;
  check)
    app shot "$SCENE_OUT/panel.png" >/dev/null
    # The tree's left edge, down its rows (the panel's card starts at x 972):
    # framed, a 1px border line runs down it; bare, only the panel background
    # shows there, one flat color.
    k=$(convert "$SCENE_OUT/panel.png" -crop 3x160+972+120 +repage -format '%k' info:)
    echo "tree's left edge: ${k} colors"
    [ "$k" -lt 2 ] ||
      { echo "FAIL the Files tree draws a framed card (a border down its edge), not the frameless panel the layout's bare asks for"; exit 1; }
    # Focused (cmd-shift-e hands the tree the keyboard): the tree needs its
    # focus cue - a 1px accent line where the card's border was. Its color
    # against the panel surface just left of it (which never changes).
    app do herdr-nvim.reveal >/dev/null
    sleep 1
    app shot "$SCENE_OUT/focused.png" >/dev/null
    edge=$(convert "$SCENE_OUT/focused.png" -crop 1x1+972+200 -format '%[pixel:p{0,0}]' info:)
    side=$(convert "$SCENE_OUT/focused.png" -crop 1x1+966+200 -format '%[pixel:p{0,0}]' info:)
    echo "focused tree's edge: $edge (beside it: $side)"
    [ "$edge" != "$side" ] ||
      { echo "FAIL the focused tree shows no accent focus line at its edge"; exit 1; }
    echo "ok: the tree draws no frame, and a focus line while it has the keyboard"
    ;;
  crop) echo '310:600:965:40' ;;  # the panel: the tree and, left of it, nvim's pane
esac
