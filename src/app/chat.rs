//! herdr-chat's agents, as herdr-nvim sees them. A chat is a mod pane (mod
//! `chat`, props `{chat: <id>}`) in front of a hidden terminal that runs the
//! agent, labelled `herdr-chat.chat=<id>` (herdr-chat's
//! `docs/dev/protocol.md`, "Labels"). The pane has no terminal of its own,
//! so a focused chat counts as the agent behind it. The one place herdr-nvim
//! knows that link.

use serde_json::Value;

use super::{doc, node};

const MOD: &str = "chat";
const LABEL: &str = "herdr-chat.chat";

/// Pure: the live terminal that runs the agent of chat pane `pane` (a block
/// id of the layout document), from `terminal.list`; `None` for any other
/// pane, or a chat whose agent isn't running. Of two hosts of one chat
/// (herdr-chat keeps one; a second may be starting or refusing), the one
/// that reports an agent status.
pub(crate) fn host_of(list: &Value, doc: &doc::Doc, pane: &str) -> Option<String> {
    let block = doc
        .spaces
        .iter()
        .flat_map(|space| &space.tabs)
        .find_map(|tab| node::find(&tab.root, pane))?;
    if block.pointer("/content/mod").and_then(Value::as_str) != Some(MOD) {
        return None;
    }
    let chat = block.pointer("/content/props/chat")?.as_str()?;
    list.get("terminals")?
        .as_array()?
        .iter()
        .filter(|t| t.get("state").and_then(Value::as_str) == Some("live"))
        .filter(|t| {
            t.pointer(&format!("/labels/{LABEL}"))
                .and_then(Value::as_str)
                == Some(chat)
        })
        .max_by_key(|t| t.get("status").is_some_and(Value::is_object))
        .and_then(|t| t.get("address")?.as_str())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Shapes from herdr-core 0.1.23 and herdr-chat 0.7: a tab with a shell
    // and a chat, its host hidden in the same tab and a stale host of the
    // same chat that reports nothing.
    #[test]
    fn a_chat_pane_is_the_agent_behind_it() {
        let doc = doc::parse(&json!({"version": 3, "value": {"spaces": [{"id": "spA", "tabs": [
            {"id": "tbA", "root": {"id": "tbA", "type": "row", "children": [
                {"id": "pShell", "type": "block", "content": {"terminal": "t1"}},
                {"id": "pChat", "type": "block", "content": {"mod": "chat", "props": {"chat": "c-1", "cwd": "/r"}}},
                {"id": "pOther", "type": "block", "content": {"mod": "herdr-nvim", "props": {"chat": "c-1"}}},
                {"id": "pHost", "type": "block", "hidden": true, "content": {"terminal": "t5"}}]}}]}]}}))
        .unwrap();
        let list = json!({"terminals": [
            {"address": "t1", "state": "live", "labels": {}},
            {"address": "t4", "state": "live", "labels": {"herdr-chat.chat": "c-1"}},
            {"address": "t5", "state": "live", "status": {"app": "pi"},
             "labels": {"herdr-chat.chat": "c-1", "herdr-chat.role": "host"}},
            {"address": "t6", "state": "exited", "status": {"app": "pi"},
             "labels": {"herdr-chat.chat": "c-1"}}
        ]});
        assert_eq!(host_of(&list, &doc, "pChat").as_deref(), Some("t5"));
        assert_eq!(host_of(&list, &doc, "pShell"), None);
        assert_eq!(host_of(&list, &doc, "pOther"), None, "another mod's props");
        assert_eq!(host_of(&json!({"terminals": []}), &doc, "pChat"), None);
    }
}
