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
  local a = agents.resolve({
    { pane_id = "wA:p1", same_tab = false },
    { pane_id = "wA:p2", same_tab = true },
  })
  T.eq(a.pane_id, "wA:p2")
end)

T.test("agents: resolve returns nil when the tab is ambiguous", function()
  T.eq(agents.resolve({ { pane_id = "wA:p1", same_tab = true }, { pane_id = "wA:p2", same_tab = true } }), nil)
  T.eq(agents.resolve({ { pane_id = "wA:p1" }, { pane_id = "wB:p2" } }), nil, "no tab context")
end)

T.test("agents (tui): the agent in this tab is marked", function()
  T.with_env({ HERDR_WORKSPACE_ID = "wA", HERDR_TAB_ID = "wA:t2" }, function()
    local out = vim.json.encode({ result = { agents = {
      { pane_id = "wA:p1", workspace_id = "wA", tab_id = "wA:t1", agent = "pi" },
      { pane_id = "wA:p2", workspace_id = "wA", tab_id = "wA:t2", agent = "claude" },
    } } })
    local list = agents.list(fake_exec(out))
    T.eq(agents.resolve(list).pane_id, "wA:p2")
  end)
end)

T.test("agents: display row leads with agent kind", function()
  local row = agents.display({ kind = "pi", title = "π - a", status = "idle", cwd = "/x/y/proj" })
  T.eq(row, "pi · idle · proj")
end)

-- The Herdr app (every nvim in an app terminal): agents come from `hc connect`.
-- The person's own nvim (here or on a remote machine) has HC_TERMINAL_ID.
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

T.test("agents (app, own nvim): only this space's live agents, the tab marked, facts from status", function()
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

T.test("agents (app, own nvim): a failure names what failed, and never falls back to the TUI", function()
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

T.test("agents (app, own nvim): a terminal of no space says so, also when the core answers null", function()
  as_hc_terminal(function()
    for _, me in ipairs({ term("t1", nil, nil), vim.NIL, { labels = vim.NIL } }) do
      local out = hc_replies(me, vim.NIL)
      local list, err = agents.list(function() return { code = 0, stdout = out, stderr = "" } end)
      T.eq(list, nil)
      T.ok(err:match("no Herdr space"), err)
    end
  end)
end)

-- The app's own nvim is a daemon with no terminal of its own (HC_TERMINAL_ID
-- removed); it knows its tab, `<space>:<tab>`, as HERDR_TAB_ID.
T.test("agents (app, its own nvim): this space from HERDR_TAB_ID, no terminal.get", function()
  T.with_env({ HERDR_NVIM_HOST = "app", HERDR_TAB_ID = "spA:tb2" }, function()
    local stdin
    local out = table.concat({
      vim.json.encode({ id = 0, result = {} }),
      vim.json.encode({ id = 1, result = { terminals = {
        term("t2", "spA", "tb1", { status = { app = "pi", state = "idle" } }),
        term("t3", "spA", "tb2", { status = { app = "claude", state = "idle" } }),
        term("t5", "spB", "tb2", { status = { app = "codex", state = "idle" } }), -- another space
      } } }),
    }, "\n") .. "\n"
    local list, err = agents.list(function(_, opts) stdin = opts.stdin; return { code = 0, stdout = out, stderr = "" } end)
    T.eq(err, nil)
    T.ok(not stdin:match("terminal.get"), "a daemon has no terminal to ask about")
    T.eq(vim.tbl_map(function(a) return a.pane_id end, list), { "t3", "t2" })
    T.eq(agents.resolve(list).pane_id, "t3", "the lone agent of this tab is picked")
  end)
end)

T.test("agents (app): no terminal and no tab says so", function()
  T.with_env({ HERDR_NVIM_HOST = "app", HERDR_TAB_ID = false }, function()
    local list, err = agents.list(function() error("must not call hc") end)
    T.eq(list, nil)
    T.ok(err:match("no Herdr app terminal"), err)
  end)
end)

local function recorder(fail)
  local calls = {}
  return calls, function(argv)
    table.insert(calls, argv)
    return fail and { code = 1, stdout = "", stderr = "boom" } or { code = 0, stdout = "", stderr = "" }
  end
end

T.test("send (tui): submit is agent prompt, paste is send-text", function()
  local calls, exec = recorder()
  T.ok(agents.send("wA:p1", "hi", { submit = true }, exec))
  T.ok(agents.send("wA:p1", "a\nb", { submit = false }, exec))
  T.eq(calls, { { "herdr", "agent", "prompt", "wA:p1", "hi" }, { "herdr", "pane", "send-text", "wA:p1", "a\nb" } })
end)

T.test("send (tui): a failure names the command", function()
  local _, exec = recorder(true)
  local ok, err = agents.send("wA:p1", "hi", { submit = false }, exec)
  T.eq(ok, false)
  T.ok(err:match("send%-text") and err:match("boom"), err)
end)

T.test("send (app): submit is hc send, from the own pane and the own nvim alike", function()
  for _, env in ipairs({ { HERDR_NVIM_HOST = "app" }, { HC_TERMINAL_ID = "t1" } }) do
    T.with_env(env, function()
      local calls, exec = recorder()
      T.ok(agents.send("t2", "hi", { submit = true }, exec))
      T.eq(calls, { { "hc", "send", "t2", "hi" } })
    end)
  end
end)

T.test("send: a TUI pane inside a core terminal still sends through herdr", function()
  T.with_env({ HC_TERMINAL_ID = "t1", HERDR_PANE_ID = "wA:p1" }, function()
    local calls, exec = recorder()
    agents.send("wA:p2", "hi", { submit = true }, exec)
    T.eq(calls[1][1], "herdr")
  end)
end)

T.test("send (app): a paste is bracketed only when the agent asked for it", function()
  local hc = require("herdr-nvim.hc")
  T.eq(hc.paste_bytes("a\nb", "\27[?1049h\27[?2004h> "), "\27[200~a\nb\27[201~")
  T.eq(hc.paste_bytes("a\nb", "\27[?2004h..\27[?2004l$ "), "a\rb", "unbracketed newlines would submit, as CR they type")
  T.eq(hc.paste_bytes("x\27[201~y", "\27[?2004h"), "\27[200~xy\27[201~", "a payload can't end the paste early")
  local frames, rest = hc.read_frames(hc.frame(7, 0, "hello") .. hc.frame(300, 2, "") .. "\0\0")
  T.eq(frames, { { channel = 7, kind = 0, payload = "hello" }, { channel = 300, kind = 2, payload = "" } })
  T.eq(rest, "\0\0")
end)
