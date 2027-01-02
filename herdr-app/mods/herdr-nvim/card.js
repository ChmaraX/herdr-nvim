// herdr-nvim's two cards, a dialog of this mod with props {card}:
// - "nvim": Neovim isn't there (or too old) when a tab's nvim has to start.
//   herdr-nvim says so (exit 3, `nvim_missing`, lib.js). Install opens a
//   terminal tab running `herdr-nvim app-install-nvim`, so the person sees
//   what runs; nothing installs without that press.
// - "welcome": once, the first time the tab's nvim opens (`welcome`): just
//   the keys, as the person's keys.json binds them, and where they live.
//   `herdr-nvim.welcome` shows it again (`welcome({ again: true })`).
// Both name keys as keys.json binds them: they differ by OS and person.
// Enter does the main button, Esc closes.

import { div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { appHome, closeOverlay, home, openOverlay, props, readTextFile, run, setShared, shared, theme } from "herdr";
import { appConfig } from "./ops.js";
import { bin, canonical, child, tilde, windows } from "./path.js";

// The last time the "Neovim is needed" card opened: several requests failing
// at once (the tree and the controller) open one.
const OPENED = "herdr-nvim.card-at";
const SEEN = "herdr-nvim.welcomed";

export function openCard(card) {
  if (card.kind === "nvim") {
    if (Date.now() - (shared(OPENED) || 0) < 3000) return;
    setShared(OPENED, Date.now());
  }
  openOverlay({ mod: "herdr-nvim", kind: "dialog", width: 520, props: { card } });
}

// The key bound to `command` in the person's keys.json (any section), or null.
function keyFor(keys, command) {
  for (const section of Object.values(keys ?? {})) {
    if (!section || typeof section !== "object") continue;
    const hit = Object.entries(section).find(([, bound]) => bound === command);
    if (hit) return hit[0];
  }
  return null;
}

// Pure: the welcome's rows, [key, what], from keys.json and the settings.
export function welcomeRows(keys, config) {
  const nvimTree = config.tree === "nvim";
  const rows = [
    [keyFor(keys, "mod.open:herdr-nvim"), nvimTree ? "open or close nvim" : "open or close the tree and nvim"],
    [keyFor(keys, "herdr-nvim.pick"), "open a file the agent touched"],
    [keyFor(keys, "herdr-nvim.preview"), "preview nvim's file, or back to nvim"],
  ];
  if (!nvimTree) {
    rows.push([keyFor(keys, "herdr-nvim.reveal"), "jump into the tree"]);
    if (config.tree_key) rows.push([config.tree_key, "show or hide the tree"]);
    rows.push(["?", "all tree keys"]);
  }
  return rows.filter(([key]) => key);
}

const keysFile = () => child(canonical(appHome()), "keys.json");

// The person's keys.json ({} without one).
async function readKeys() {
  const text = await readTextFile(keysFile()).catch(() => null);
  try { return JSON.parse(text ?? "{}"); } catch { return {}; }
}

// `path` as the card shows it: the home folder as "~".
const shown = (path) => tilde(canonical(path), canonical(home()));

// Once: the first time a tab's nvim opened; `again`: whenever asked.
export async function welcome({ again = false } = {}) {
  if (shared(SEEN) === true && !again) return;
  setShared(SEEN, true);
  const keys = await readKeys();
  const config = await appConfig().catch(() => ({ tree: "native" }));
  openCard({ kind: "welcome", rows: welcomeRows(keys, config), config: config.path ?? "~/.config/herdr-nvim/config.toml" });
}

// What the "Neovim is needed" card says Install does, and what to press after.
export function installHint(keys) {
  const how = windows()
    ? "Install opens a terminal tab that installs Neovim's own release into ~/.local/share/herdr-nvim/nvim, no admin."
    : "Install opens a terminal tab that installs it: with Homebrew (brew install neovim), else Neovim's own release into ~/.local/share/herdr-nvim/nvim, no sudo.";
  const open = keyFor(keys, "mod.open:herdr-nvim");
  return `${how} ${open ? `Then press ${open} again.` : "Then open nvim again."}`;
}

export class Card {
  constructor(cx) {
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.keys = {};
    if (props().card.kind === "nvim") {
      cx.spawn(async (cx) => {
        this.keys = await readKeys();
        cx.notify();
      });
    }
  }

  close() {
    closeOverlay(props().overlay);
  }

  // The main button: Install, or Got it.
  submit() {
    const card = props().card;
    this.close();
    if (card.kind === "nvim") {
      run("terminal.open", {
        argv: [bin(), "app-install-nvim", "--pause"],
        place: "tab", name: "Install Neovim",
      });
    }
  }

  render() {
    const card = props().card, t = theme();
    const button = (id, label, primary, onClick) => h_flex().id(id).h(32).px(14).items_center().rounded(8)
      .border_1().border_color(primary ? t.solid : t.input).bg(primary ? t.solid : t.raised)
      .text_color(primary ? t.solid_foreground : t.foreground).text_size(12.5).cursor_pointer()
      .hover((s) => s.opacity(0.88)).on_click(onClick).child(label);
    const mono = (text) => div().text_color(t.accent).font_family("JetBrains Mono").child(text);
    const shell = v_flex().id("herdr-nvim-card").track_focus(this.handle)
      .on_key_down((e, cx) => {
        if (e.key === "escape") this.close();
        else if (e.key === "enter") this.submit();
        else return;
        cx.stop_propagation();
      })
      .w_full().p(18).gap(10).bg(t.popover).text_color(t.foreground).text_size(13);
    const title = (text) => h_flex().items_center().child(div().flex_1().text_size(15).font_semibold().child(text))
      .child(div().text_size(11).text_color(t.dim).child("Esc"));
    if (card.kind === "nvim") {
      const what = card.found ? `\`${card.bin}\` is Neovim ${card.found}` : `\`${card.bin}\` was not found`;
      return shell
        .child(title(`Neovim ${card.need ?? "0.10"} or newer is needed`))
        .child(div().text_color(t.muted).child(`herdr-nvim runs each tab's nvim with it, and ${what}.`))
        .child(div().text_size(11.5).text_color(t.dim).child(installHint(this.keys)))
        .child(h_flex().pt(8).gap(8).justify_end()
          .child(button("card-cancel", "Not now", false, () => this.close()))
          .child(button("card-install", "Install Neovim", true, () => this.submit())));
    }
    return shell
      .child(title("nvim is ready"))
      .child(v_flex().gap(6).pt(4).children(card.rows.map(([key, what]) => h_flex().gap(12)
        .child(div().w(110).flex_none().child(mono(key)))
        .child(div().flex_1().min_w(0).child(what)))))
      .child(div().pt(4).text_size(11.5).text_color(t.dim).child(
        `Keys: ${shown(keysFile())} · Settings: ${shown(card.config)}`))
      .child(h_flex().pt(8).justify_end().child(button("card-ok", "Got it", true, () => this.submit())));
  }
}
