#!/usr/bin/env bash
# side: app
# Scene: with a 24 px terminal font, open a Markdown file in the tab's nvim and
# click the pane header's Preview (#74, fixed in #75). With the bug the preview
# draws at a fixed 13 px, much smaller than the source; fixed, it draws at the
# terminals' font size.
#   tests/e2e/box scene <item> tests/e2e/scenes/preview-font-size.sh --run before
# Parts (tests/e2e/README.md#scenes): setup (not filmed, in ~/demo), play (real
# clicks in the app, filmed), check (prints FAIL <what is wrong> and exits 1),
# crop (optional). `app help` lists the app side's verbs.
set -euo pipefail
FONT=24
case ${1:?setup, play, check or crop} in
  setup)
    printf 'Agents typing quickly\n' >notes.md
    app settings "{\"font_size\": $FONT}"
    app space ~/demo >/dev/null
    app do mod.open:herdr-nvim >/dev/null          # cmd-e: the tree and the tab's nvim
    app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }  # the first-pane welcome
    app open notes.md >/dev/null                    # a click on notes.md in the tree
    app until '[ "$(app eval "expand(\"%:t\")")" = notes.md ]' 10
    app move 1000 400 1000 400
    sleep 1
    ;;
  play) # the nvim pane's header: Preview at its right end
    app sequence '[["move",1000,400,924,65,20],["sleep",0.4],["click",924,65],["sleep",2]]'
    ;;
  check)
    app until 'app preview' 10 || { echo "FAIL Preview showed no preview in nvim's place"; exit 1; }
    sleep 1
    app shot "$SCENE_OUT/preview.png" >/dev/null
    # The line's ink, top of A to bottom of y: about 0.85 of the font's px.
    h=$(convert "$SCENE_OUT/preview.png" -crop 320x60+635+85 +repage -colorspace gray -threshold 45% -trim -format '%h' info:)
    echo "preview text: ${h} px tall (font ${FONT} px)"
    [ "$h" -ge $((FONT * 7 / 10)) ] ||
      { echo "FAIL the preview's text is ${h} px tall, much smaller than the ${FONT} px font of nvim's source"; exit 1; }
    echo "ok: the preview draws at the terminals' ${FONT} px font"
    ;;
  crop) echo '360:300:615:40' ;;  # the nvim / preview pane, its header included
esac
