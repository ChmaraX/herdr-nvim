// herdr-nvim for the Herdr app: the tab's nvim (a real nvim terminal, a
// full-height pane of the tab backed by that tab's persistent daemon) and a
// native file tree beside it, opened and closed together.
//
// One mod, five roles, chosen by where it is shown:
// - the side panel's `files` slot (the tab bar's Files button shows it): the
//   file tree (tree-view.js), with the keyboard when `pane.go` or
//   cmd-shift-e gives it (mod.json "focusable");
// - an empty floating block, props {role: "sync"}: the controller that opens
//   and closes the tab's nvim pane with the panel (sync.js);
// - a pane with props {preview, tab}: the file rendered in the tab's nvim's
//   place (preview.js; the controller's swap puts it there, sync.js);
// - a dialog with props {dialog}: the tree's new/rename/copy/delete prompts
//   (dialog.js); with props {help}: its key list (keys-help.js); with props
//   {bar}: the title of cmd-o's picker (pick.js); with props {card}: the
//   welcome and "Neovim is needed" (card.js);
// - an overlay, `mod.open:herdr-nvim` (cmd-e): does exactly what the Files
//   button does, then closes; with `tree = "nvim"` it leaves the panel alone
//   and asks the controller for nvim alone (`herdr-nvim.files`), so no panel
//   shows for a moment; without the slot in this layout, it toggles the
//   tab's nvim alone. On a tab whose nvim is behind another pane's zoom, it
//   shows nvim instead (`unhideNvim`), and the native tree beside it.

import { View, div } from "gpui-kit";
import { closeOverlay, layout, props, run } from "herdr";
import { nvim, place } from "./lib.js";
import { treeMode } from "./ops.js";
import { hidePanel, panelState, showFiles, unhideNvim } from "./panel.js";
import { Card } from "./card.js";
import { Dialog } from "./dialog.js";
import { KeyHelp } from "./keys-help.js";
import { PickBar } from "./pick.js";
import { Preview } from "./preview.js";
import { Sync } from "./sync.js";
import { Tree } from "./tree-view.js";

export default class HerdrNvim extends View {
  init(_props, cx) {
    const { overlay, role, dialog, help, bar, preview, card } = props() ?? {};
    if (preview) this.part = new Preview(props(), cx);
    else if (bar) this.part = new PickBar();
    else if (help) this.part = new KeyHelp(cx);
    else if (dialog) this.part = new Dialog(cx);
    else if (card) this.part = new Card(cx);
    else if (overlay) {
      cx.spawn(async () => {
        // The tab as pressed, before any await.
        const at = place(), p = panelState(layout());
        const unhidden = Boolean(at) && unhideNvim(at.tab);
        // The config as it is now (a file read; the shared value follows it
        // only once the controller reads it).
        const nvimOnly = (await treeMode()) === "nvim";
        if (unhidden) {
          if (!nvimOnly && p && !p.files) showFiles(p);
        } else if (nvimOnly) run("herdr-nvim.files");
        else if (!p) await nvim("toggle", [], at);
        else if (p.files) hidePanel(p);
        else showFiles(p);
        closeOverlay(overlay);
      });
    } else if (role === "sync") this.sync = new Sync(cx);
    else this.part = new Tree(cx);
  }

  // The view is gone: its part's loops end (the tree's and the preview's).
  async close() {
    this.part?.close?.();
  }

  render(cx) {
    if (this.part) return this.part.render(cx);
    this.sync?.look(cx);
    return div();
  }
}
