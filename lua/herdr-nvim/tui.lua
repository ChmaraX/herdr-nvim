-- The herdr TUI's comment backend: its `herdr` CLI, from any nvim in a herdr
-- pane (also over SSH) and from the sidebar's daemon.
local exec_mod = require("herdr-nvim.exec")

local M = {}

local function failure(name, r)
  return name .. " failed: " .. (r.stderr ~= "" and r.stderr or ("exit " .. r.code))
end

-- This workspace's agents (HERDR_WORKSPACE_ID; every one without it).
function M.agents(exec)
  exec = exec or exec_mod.default_exec
  local r = exec({ "herdr", "agent", "list" })
  if r.code ~= 0 then return nil, failure("herdr agent list", r) end
  local ok, decoded = pcall(vim.json.decode, r.stdout)
  if not ok or type(decoded) ~= "table" then return nil, "herdr agent list: unparseable JSON" end
  local here, tab = vim.env.HERDR_WORKSPACE_ID, vim.env.HERDR_TAB_ID
  local out = {}
  for _, a in ipairs((decoded.result or {}).agents or {}) do
    if not here or a.workspace_id == here then
      table.insert(out, {
        pane_id = a.pane_id,
        same_tab = tab ~= nil and a.tab_id == tab,
        kind = a.agent or "unknown",
        status = a.agent_status or "unknown",
        cwd = a.cwd or "",
        title = a.terminal_title or a.agent or "agent",
      })
    end
  end
  return out
end

function M.send(pane_id, text, submit, exec)
  exec = exec or exec_mod.default_exec
  local argv, name = { "herdr", "pane", "send-text", pane_id, text }, "herdr pane send-text"
  if submit then argv, name = { "herdr", "agent", "prompt", pane_id, text }, "herdr agent prompt" end
  local r = exec(argv)
  if r.code ~= 0 then return false, failure(name, r) end
  return true
end

return M
