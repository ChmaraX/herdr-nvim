local agents = require("herdr-nvim.agents")

local fixture = vim.json.encode({
  id = "cli:agent:list",
  result = { agents = {
    { pane_id = "wA:p1", workspace_id = "wA", agent = "pi",
      agent_status = "idle", cwd = "/tmp/proj-a", terminal_title = "π - proj-a" },
    { pane_id = "wB:p2", workspace_id = "wB", agent = "claude",
      agent_status = "working", cwd = "/tmp/proj-b" },
  } },
})

local function fake_exec(out, code)
  return function(_) return { code = code or 0, stdout = out, stderr = "" } end
end

T.test("agents: parses list and normalizes fields", function()
  local previous = vim.env.HERDR_WORKSPACE_ID
  vim.env.HERDR_WORKSPACE_ID = nil
  local list, err = agents.list(fake_exec(fixture))
  vim.env.HERDR_WORKSPACE_ID = previous
  T.eq(err, nil)
  T.eq(#list, 2)
  local by_pane = {}
  for _, agent in ipairs(list) do by_pane[agent.pane_id] = agent end
  T.eq(by_pane["wA:p1"].kind, "pi")
  T.eq(by_pane["wA:p1"].status, "idle")
  T.eq(by_pane["wA:p1"].title, "π - proj-a")
  T.eq(by_pane["wB:p2"].title, "claude") -- falls back to kind
end)

T.test("agents: no current workspace sorts by title", function()
  vim.env.HERDR_WORKSPACE_ID = nil
  local list = agents.list(fake_exec(fixture))
  T.eq(list[1].pane_id, "wB:p2")
  T.eq(list[1].title, "claude")
  T.eq(list[2].pane_id, "wA:p1")
  T.eq(list[2].title, "π - proj-a")
end)

T.test("agents: current workspace excludes other workspaces", function()
  vim.env.HERDR_WORKSPACE_ID = "wB"
  local list = agents.list(fake_exec(fixture))
  vim.env.HERDR_WORKSPACE_ID = nil
  T.eq(#list, 1)
  T.eq(list[1].pane_id, "wB:p2")
end)

T.test("agents: CLI failure returns err", function()
  local list, err = agents.list(fake_exec("", 1))
  T.eq(list, nil)
  T.ok(err and err:match("herdr"))
end)

T.test("agents: unparseable JSON returns err", function()
  local list, err = agents.list(fake_exec("not json"))
  T.eq(list, nil)
  T.ok(err and err:match("unparseable"))
end)

T.test("agents: resolve returns the lone workspace agent", function()
  local a = agents.resolve({ { pane_id = "wA:p1", tab_id = "wA:t1" } })
  T.eq(a.pane_id, "wA:p1")
end)

T.test("agents: resolve picks the single agent in the current tab", function()
  local previous = vim.env.HERDR_TAB_ID
  vim.env.HERDR_TAB_ID = "wA:t2"
  local a = agents.resolve({
    { pane_id = "wA:p1", tab_id = "wA:t1" },
    { pane_id = "wA:p2", tab_id = "wA:t2" },
  })
  vim.env.HERDR_TAB_ID = previous
  T.eq(a.pane_id, "wA:p2")
end)

T.test("agents: resolve returns nil when the tab is ambiguous", function()
  local previous = vim.env.HERDR_TAB_ID
  vim.env.HERDR_TAB_ID = "wA:t1"
  local a = agents.resolve({
    { pane_id = "wA:p1", tab_id = "wA:t1" },
    { pane_id = "wA:p2", tab_id = "wA:t1" },
  })
  vim.env.HERDR_TAB_ID = previous
  T.eq(a, nil)
end)

T.test("agents: resolve returns nil when no tab context disambiguates", function()
  local previous = vim.env.HERDR_TAB_ID
  vim.env.HERDR_TAB_ID = nil
  local a = agents.resolve({
    { pane_id = "wA:p1", tab_id = "wA:t1" },
    { pane_id = "wB:p2", tab_id = "wB:t1" },
  })
  vim.env.HERDR_TAB_ID = previous
  T.eq(a, nil)
end)

T.test("agents: display row leads with agent kind", function()
  local row = agents.display({ kind = "pi", title = "π - a", status = "idle", cwd = "/x/y/proj" })
  T.eq(row, "pi · idle · proj")
end)

T.test("agents (app): lists through the wrapper's app-agents and scopes by space", function()
  local host, self, ws = vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF, vim.env.HERDR_WORKSPACE_ID
  vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF, vim.env.HERDR_WORKSPACE_ID = "app", "/w/herdr-nvim", "spA"
  local seen
  -- What `herdr-nvim app-agents` prints (src/app/commands.rs).
  local out = vim.json.encode({ result = { agents = {
    { pane_id = "t5", workspace_id = "spA", tab_id = "spA:tbB", agent = "pi", agent_status = "idle", cwd = "/repo" },
    { pane_id = "t9", workspace_id = "spZ", tab_id = "spZ:tbC", agent = "claude", agent_status = "working", cwd = "/other" },
  } } })
  local list, err = agents.list(function(argv) seen = argv; return { code = 0, stdout = out, stderr = "" } end)
  vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF, vim.env.HERDR_WORKSPACE_ID = host, self, ws
  T.eq(err, nil)
  T.eq(seen, { "/w/herdr-nvim", "app-agents" })
  T.eq(#list, 1)
  T.eq(list[1].pane_id, "t5")
  T.eq(list[1].tab_id, "spA:tbB")
  T.eq(list[1].title, "pi")
end)

-- A herdr-core terminal outside the TUI (the person's own nvim in an app
-- space, here or on a remote machine): agents come from `hc connect`.
local function as_hc_terminal(fn) T.with_env({ HC_TERMINAL_ID = "t1" }, fn) end

local function hc_replies(me, terminals)
  local lines = {
    vim.json.encode({ id = 0, result = {} }),
    vim.json.encode({ id = 1, result = me }),
    vim.json.encode({ id = 2, result = { terminals = terminals } }),
  }
  return table.concat(lines, "\n") .. "\n"
end

local function term(address, space, tab, extra)
  return vim.tbl_extend("force", {
    address = address, state = "live", cwd = "/start", title = "",
    labels = { ["herdr.space"] = space, ["herdr.tab"] = tab },
  }, extra or {})
end

T.test("agents (hc): only this space's live agents, the tab marked, facts from status", function()
  as_hc_terminal(function()
    local seen
    local out = hc_replies(term("t1", "spA", "tb1"), {
      term("t1", "spA", "tb1", { status = { app = "pi", state = "idle" } }), -- this nvim's own terminal
      term("t2", "spA", "tb1", { status = { app = "pi", state = "working" }, foreground = { cwd = "/repo" } }),
      term("t3", "spA", "tb2", { status = { app = "claude", state = "idle" }, title = "fix tests" }),
      term("t4", "spA", "tb1", { status = vim.NIL }),                            -- a shell, no status
      term("t5", "spB", "tb9", { status = { app = "codex", state = "idle" } }), -- another space
      term("t6", "spA", "tb1", { state = "finished", status = { app = "pi", state = "idle" } }),
      term("t7", "spA", nil, { status = { app = "pi", state = "idle" } }),          -- no tab: not shown by the app
      term("t8", "spA", "tb2", { status = { app = "pi", state = "idle" }, foreground = { cwd = "" }, cwd = "/t8", title = "other" }),
    })
    local list, err = agents.list(function(argv, opts) seen = { argv, opts.stdin }; return { code = 0, stdout = out, stderr = "" } end)
    T.eq(err, nil)
    T.eq(seen[1], { "hc", "connect" })
    T.ok(seen[2]:match('"terminal.get"') and seen[2]:match('"t1"'), "asks for its own terminal's space")
    T.eq(vim.tbl_map(function(a) return a.pane_id end, list), { "t3", "t8", "t2" })
    T.eq(list[2].cwd, "/t8", "an empty foreground cwd is no cwd")
    table.remove(list, 2)
    T.eq(list[2].kind, "pi")
    T.eq(list[2].status, "working")
    T.eq(list[2].cwd, "/repo")
    T.eq(list[1].cwd, "/start", "no foreground: where it started")
    T.eq(list[1].title, "fix tests")
    T.eq(agents.resolve(list).pane_id, "t2", "the lone agent of this tab is picked")
  end)
end)

T.test("agents (hc): a failure names what failed, and never falls back to the TUI", function()
  as_hc_terminal(function()
    local argvs = {}
    local list, err = agents.list(function(argv)
      table.insert(argvs, argv)
      return { code = 1, stdout = "", stderr = "the core is not running" }
    end)
    T.eq(list, nil)
    T.ok(err:match("hc connect") and err:match("not running"), err)
    T.eq(#argvs, 1)
    T.eq(argvs[1][1], "hc")
  end)
end)

T.test("agents (hc): a terminal of no space says so, also when the core answers null", function()
  as_hc_terminal(function()
    for _, me in ipairs({ term("t1", nil, nil), vim.NIL, { labels = vim.NIL } }) do
      local out = hc_replies(me, vim.NIL)
      local list, err = agents.list(function() return { code = 0, stdout = out, stderr = "" } end)
      T.eq(list, nil)
      T.ok(err:match("no Herdr space"), err)
    end
  end)
end)
