# Helpers of run.sh's checks, and the readers the test box's app side uses
# (tests/e2e/image/bin/app). Functions only: every value they read ($py, $H,
# $app_bin, $here, $tab_a, HERDR_APP_HOME, HERDR_NVIM_RUNTIME_DIR) is the
# caller's, read when called.

H() { "$app_bin" "$@"; }
# jget KEY: the KEY field of the JSON object on stdin.
jget() { "$py" -c 'import json,sys; print(json.load(sys.stdin)[sys.argv[1]])' "$1"; }
pane_of() { # the pane showing a terminal
  H ls | "$py" -c 'import json,sys
for s in json.load(sys.stdin)["spaces"]:
  for t in s["tabs"]:
    for x in t["terminals"]:
      if x["terminal"] == sys.argv[1]: print(x["pane"])' "$1"
}
sidebars_of() { # the live sidebar terminals of a tab id, one a line
  hc ls --json --label "herdr-nvim.sidebar=$1" | "$py" -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"] if t["state"]=="live"]'
}
sidebar_of() { # the tab's nvim pane: its sidebar terminal a pane shows
  local t
  for t in $(sidebars_of "$1"); do [ -n "$(pane_of "$t")" ] && { echo "$t"; return 0; }; done
  return 1
}
# sock_of <space> <tab>: the tab daemon's socket, waited for (up to 15 s:
# a daemon makes it a moment after the pane opens); fails without one.
sock_of() {
  local s i
  for i in $(seq 1 60); do
    s=$(ls "$HERDR_NVIM_RUNTIME_DIR"/app/*"${2:0:12}".sock 2>/dev/null | head -1 || true)
    [ -S "$s" ] && { echo "$s"; return 0; }
    sleep 0.25
  done
  return 1
}
bounded() { perl -e 'alarm shift; exec @ARGV' "$@"; } # bounded <seconds> <command...>
nvim_eval() { bounded 5 nvim --headless --server "$1" --remote-expr "$2" 2>/dev/null; }

probe() { "$py" "$here/probe.py" "$app_bin"; }
panel_is() { [ "$(probe | jget panel)" = "$1" ]; }
files_button_off() { H do layout.hide '{"id":"panel"}' >/dev/null; } # the button's other half
no_sidebar_of() { ! sidebar_of "$1" >/dev/null; }
pair_off() { poll 15 no_sidebar_of "$tab_a"; }
# No file explorer window of nvim's own (netrw, snacks, nvim-tree, neo-tree, oil).
no_explorer() {
  ! nvim_eval "$1" 'join(map(nvim_list_wins(), {_,w -> getbufvar(winbufnr(w), "&filetype")}), ",")' |
    grep -Eq 'netrw|snacks_picker_list|NvimTree|neo-tree|oil|minifiles'
}

# The picker's terminal (cmd-o's dialog).
picker_term() {
  for t in $(hc ls --json | "$py" -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"]]'); do
    hc get "$t" --json | grep -q '"picker"' && { echo "$t"; return 0; }
  done
  return 1
}

# The tree, driven as a person does: what cmd-shift-e runs, then keys.
open_in_nvim() { "$launcher" open "$1" --ctx "$ctx" >/dev/null; }
nvim_on() { [ "$(nvim_eval "$sock_a" 'expand("%:t")')" = "$1" ]; }
dialog_open() { H status | tr -d ' \n' | grep -q '"overlays":\["herdr-nvim"'; }
no_dialog() { ! dialog_open; }
# The terminal of the tab the "Neovim is needed" card's Install opened.
installer_term() {
  H ls | "$py" -c 'import json,sys
t=[x["terminal"] for s in json.load(sys.stdin)["spaces"] for tab in s["tabs"] if tab["name"]=="Install Neovim" for x in tab["terminals"]]
print(t[0]) if t else sys.exit(1)'
}
no_installer() { ! installer_term >/dev/null; }
# A video of the app window from its own frames (`herdr-app shot`: nothing
# else on the screen), about 5 a second, into the proof folder.
record() { # record <name> ... record_end
  rec_name=$1 rec_dir=$root/rec-$1
  mkdir -p "$rec_dir"
  (n=0; while :; do H shot "$(printf '%s/%05d.png' "$rec_dir" "$n")" >/dev/null 2>&1; n=$((n + 1)); sleep 0.12; done) &
  rec_pid=$!
}
record_end() {
  # The recorder ends by its kill: `wait` returns that (143), not a failure.
  kill "$rec_pid" 2>/dev/null; wait "$rec_pid" 2>/dev/null || true; rec_pid=
  command -v ffmpeg >/dev/null || { say "no ffmpeg: frames kept in $rec_dir"; return 0; }
  ffmpeg -loglevel error -y -framerate 5 -i "$rec_dir/%05d.png" \
    -vf "tpad=stop_mode=clone:stop_duration=2,scale=trunc(iw/2)*2:trunc(ih/2)*2,format=yuv420p" \
    -c:v libx264 "$proof/$rec_name.mp4" && say "video $rec_name.mp4 ($(ls "$rec_dir" | wc -l | tr -d ' ') frames)"
}
gone_buffer() { [ "$(nvim_eval "$sock_a" "bufnr('$1')")" = "-1" ]; }
tree_key() { keys "$@"; sleep 0.4; } # paced like a person typing
into_tree() { sleep 0.5; H do herdr-nvim.reveal >/dev/null; sleep 1; } # what cmd-shift-e runs (keys.json)
# What nvim tells the tree and the pane header (app.lua write_state) names $1.
state_names() { grep -q "$1" "$(nvim_eval "$sock_a" '$HERDR_NVIM_CURRENT_FILE')"; }

# Preview / Source: tab A's split tree with sizes, nvim's pane or the
# preview as SLOT; the file the preview shows.
tab_shape() {
  "$py" - "$tab_a" "$(sidebar_of "$tab_a" || true)" <<'PY'
import json, subprocess, sys
out = subprocess.run(["hc", "connect"], capture_output=True, text=True, timeout=5,
    input='{"jsonrpc":"2.0","id":1,"method":"hello","params":{}}\n{"jsonrpc":"2.0","id":2,"method":"doc.get","params":{"name":"herdr-app"}}\n').stdout
doc = next(json.loads(l) for l in out.splitlines() if json.loads(l).get("id") == 2)["result"]["value"]
tab = next(t for s in doc["spaces"] for t in s["tabs"] if t["id"] == sys.argv[1])
def walk(n):
    c = n.get("content") or {}
    # The slot: the preview, or nvim's terminal (argv 2, found by its label).
    slot = c.get("mod") == "herdr-nvim" or (c.get("terminal") and c.get("terminal") == sys.argv[2])
    kids = [walk(k) for k in n.get("children", [])]
    if n.get("type") in ("row", "column") and len(kids) == 1: return kids[0] | {"size": n.get("size")}
    return {"type": n.get("type"), "what": "SLOT" if slot else c.get("terminal"), "size": n.get("size"), "kids": kids}
print(json.dumps(walk(tab["root"]), sort_keys=True))
PY
}
preview_pane() { "$py" - "$tab_a" <<'PY'
import json, subprocess, sys
out = subprocess.run(["hc", "connect"], capture_output=True, text=True, timeout=5,
    input='{"jsonrpc":"2.0","id":1,"method":"hello","params":{}}\n{"jsonrpc":"2.0","id":2,"method":"doc.get","params":{"name":"herdr-app"}}\n').stdout
doc = next(json.loads(l) for l in out.splitlines() if json.loads(l).get("id") == 2)["result"]["value"]
tab = next(t for s in doc["spaces"] for t in s["tabs"] if t["id"] == sys.argv[1])
def walk(n):
    c = n.get("content") or {}
    if c.get("mod") == "herdr-nvim" and c.get("props", {}).get("preview"): return c["props"]["preview"]
    return next((f for f in map(walk, n.get("children", [])) if f), None)
f = walk(tab["root"]); print(f or ""); sys.exit(0 if f else 1)
PY
}
has_preview() { preview_pane >/dev/null; }
no_preview() { ! preview_pane >/dev/null; }
preview_is() { preview_pane | grep -q "$1"; }
enc() { "$py" -c 'import sys, urllib.parse; print(urllib.parse.quote(sys.argv[1], safe="-_.!~*()"))' "$1"; }
