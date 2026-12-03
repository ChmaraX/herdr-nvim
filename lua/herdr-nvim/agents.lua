-- The agents comments go to, and sending to one, through this host's backend:
-- `tui.lua` (the herdr TUI's `herdr` CLI) or `hc.lua` (every nvim in a Herdr
-- app terminal). Each backend lists agents as
--   { pane_id, same_tab, kind, status, cwd, title }
-- and sends with `send(pane_id, text, submit, exec)`.
local exec_mod = require("herdr-nvim.exec")

local M = {}

local backends = { tui = require("herdr-nvim.tui"), app = require("herdr-nvim.hc") }

local function backend() return backends[exec_mod.host()] end

-- This workspace's (app: this space's) agents, sorted by title, or nil and an error.
function M.list(exec)
  local list, err = backend().agents(exec)
  if list then table.sort(list, function(x, y) return x.title < y.title end) end
  return list, err
end

-- Delivers `text` to the agent: submitted (Enter pressed for you), or pasted
-- at its cursor. true, or false and an error.
function M.send(pane_id, text, opts, exec)
  return backend().send(pane_id, text, (opts or {}).submit == true, exec)
end

-- Resolve the one agent to target without a picker, or nil when it's ambiguous.
-- `list` is already workspace-scoped by M.list. Narrowest unambiguous match wins:
--   1. a single agent sharing the current tab (`same_tab`) — the sibling pane,
--      same convention the file picker uses to find "the agent in this tab";
--   2. otherwise, a lone agent in the workspace.
-- Anything ambiguous (2+ candidates) returns nil so the caller shows the picker.
function M.resolve(list)
  if #list == 1 then return list[1] end
  local in_tab = vim.tbl_filter(function(a) return a.same_tab end, list)
  if #in_tab == 1 then return in_tab[1] end
  return nil
end

function M.display(agent)
  local tail = vim.fn.fnamemodify(agent.cwd, ":t")
  -- Lead with the agent kind (pi/claude/codex…) — the actual agent identity —
  -- then its state and where it's running. (The terminal title tended to just
  -- repeat the workspace/repo name shown by the cwd tail.)
  return string.format("%s · %s · %s", agent.kind, agent.status, tail)
end

return M
