#!/usr/bin/env bash
# side: app
# Scene: cmd-e and cmd-o from a herdr-chat agent. The box has no herdr-chat,
# so it builds what herdr-chat makes (its docs/dev/protocol.md): a mod pane
# (a stand-in `chat` mod, props {chat: c-1}) in a tab with another agent in
# ~/demo (a terminal reporting an agent status), and the chat's agent in a terminal of its own, labelled herdr-chat.chat=c-1,
# in ~/other (a repo with far.txt changed), its pane hidden in the tab
# (hostpane.js `hideIn`), reporting an agent status (OSC 7501) as pi does.
# Setup opens and closes the tab's nvim from the ~/demo agent once (the
# welcome card), so it runs in ~/demo.
#   1 opened: a click on the ~/demo agent, then on the chat, cmd-e: nvim and
#     the tree in ~/other;
#   2 picked: a click on the chat, cmd-o: the picker lists ~/other's far.txt.
# Before: cmd-e opens ~/demo (the tab's first terminal); cmd-o lists the
# ~/demo agent's files (the tab's agent focused last), none of ~/other's.
#   tests/e2e/box scene <item> tests/e2e/scenes/files-open-from-chat.sh --run after
set -euo pipefail
T=/tmp/scene-chat
picker_term() {
  local t
  for t in $(app hc ls --json | python3 -c 'import json,sys; [print(t["address"]) for t in json.load(sys.stdin)["terminals"] if t["state"]=="live"]'); do
    app hc get "$t" --json | grep -q '"picker"' && { echo "$t"; return 0; }
  done
  return 1
}
# Hide terminal $2's pane in tab $1 as herdr-chat does: a hidden block in the
# tab's root of the layout document.
hide_host() {
  python3 - "$1" "$2" <<'PY'
import json, secrets, subprocess, sys
tab, term = sys.argv[1], sys.argv[2]
def rpc(method, params):
    lines = [{"jsonrpc": "2.0", "id": 0, "method": "hello", "params": {}},
             {"jsonrpc": "2.0", "id": 1, "method": method, "params": params}]
    out = subprocess.run(["app", "hc", "connect"], input="".join(json.dumps(l) + "\n" for l in lines),
                         capture_output=True, text=True, check=True).stdout
    reply = next(m for m in map(json.loads, out.splitlines()) if m.get("id") == 1)
    if "error" in reply: sys.exit(f"{method}: {reply['error']}")
    return reply["result"]
got = rpc("doc.get", {"name": "herdr-app"})
doc = got["value"]
root = next(t for s in doc["spaces"] for t in s["tabs"] if t["id"] == tab)
if not root["root"].get("children"):
    root["root"] = {"id": "s" + secrets.token_hex(16), "type": "row", "children": [root["root"]]}
root["root"]["children"].append({"id": "p" + secrets.token_hex(16), "type": "block", "hidden": True, "content": {"terminal": term}})
rpc("doc.set", {"name": "herdr-app", "value": doc, "version": got["version"]})
PY
}
case ${1:?setup, play, check or crop} in
  setup)
    rm -rf "$T" ~/other; mkdir -p "$T" ~/other
    git -C ~/other init -q && printf 'a\n' >~/other/far.txt
    git -C ~/other add -A && git -C ~/other -c user.name=box -c user.email=box@box commit -qm init
    printf 'b\n' >~/other/far.txt
    printf 'near\n' >~/demo/near.txt              # the ~/demo agent's change
    . /home/box/app/env
    mkdir -p "$HERDR_APP_HOME/mods/chat"
    echo '{"place":"none","title":"Chat","focusable":true}' >"$HERDR_APP_HOME/mods/chat/mod.json"
    cat >"$HERDR_APP_HOME/mods/chat/main.js" <<'JS'
import { View, div } from "gpui-kit";
import { props } from "herdr";
export default class Chat extends View {
  render() { return div().size_full().p(12).child(`herdr-chat stand-in: chat ${props()?.chat ?? "?"}, its agent in ~/other`); }
}
JS
    agent='printf "\033]7501;state=idle:app=pi\033\\\\"; exec sleep 100000'
    made=$(app do space.new "$(python3 -c 'import json,sys; print(json.dumps({"folder": sys.argv[1], "argv": ["bash", "-c", sys.argv[2]]}))' ~/demo "$agent")")
    space=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["space"])')
    tab=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["tab"])')
    demo=$(printf %s "$made" | python3 -c 'import json,sys; print(json.load(sys.stdin)["terminal"])')
    app until "app ls | grep -q $demo" 10
    pane=$(app ls | python3 -c 'import json,sys
print(next(x["pane"] for s in json.load(sys.stdin)["spaces"] for t in s["tabs"] for x in t["terminals"] if x["terminal"] == sys.argv[1]))' "$demo")
    host=$(app hc run --bg --json --keep --no-parent --cwd ~/other --label herdr-chat.chat=c-1 -- bash -c "$agent" |
      python3 -c 'import json,sys; print(json.load(sys.stdin)["address"])')
    app do pane.split "{\"direction\":\"right\",\"pane\":\"$pane\",\"mod\":\"chat\",\"props\":{\"chat\":\"c-1\"}}" >/dev/null
    sleep 1.5
    hide_host "$tab" "$host"
    sleep 1
    app hc label "$host" "herdr.space=$space" "herdr.tab=$tab" >/dev/null
    app until "[ \$(app ls | grep -c '\"status\": \"idle\"') = 2 ]" 10
    # The first nvim pane brings the welcome card: once, before the scene,
    # from the ~/demo agent (so the tab's nvim runs, in ~/demo).
    app do pane.focus "{\"terminal\":\"$demo\"}" >/dev/null
    app key e Super_L; app until 'app nvim' 20
    app until 'app dialog' 10 && { app key Escape; app until '! app dialog' 5; }
    app key e Super_L; app until '! app nvim' 10
    sleep 1
    ;;
  play)
    app click 450 300; sleep 0.5                   # the ~/demo agent
    app click 1000 300; sleep 0.5                  # the chat
    app key e Super_L; app until 'app nvim' 20; sleep 2
    app eval 'getcwd(-1, -1)' >"$T/opened" || echo '?' >"$T/opened"
    app shot "$SCENE_OUT/opened.png" >/dev/null
    app click 530 300; sleep 0.5                   # the chat, narrower beside nvim
    app key o Super_L
    for _ in $(seq 50); do picker=$(picker_term) && break; sleep 0.2; done
    sleep 2
    [ -n "${picker:-}" ] && app screen "$picker" >"$T/picked" || : >"$T/picked"
    ;;
  check)
    fail=0
    opened=$(cat "$T/opened")
    echo "opened: nvim in $opened"
    [ "$opened" = "$HOME/other" ] || { echo "FAIL cmd-e from the chat opened nvim in $opened, not the chat agent's ~/other"; fail=1; }
    sed -n '1,4p' "$T/picked"
    grep -q 'far\.txt' "$T/picked" && ! grep -q 'near\.txt' "$T/picked" ||
      { echo "FAIL cmd-o from the chat does not list the chat agent's far.txt alone (the ~/demo agent's near.txt is not its)"; fail=1; }
    exit "$fail"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
