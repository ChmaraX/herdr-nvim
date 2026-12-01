local dispatch = require("herdr-nvim.dispatch")

local function recorder(fail_on)
  local calls = {}
  return calls, function(argv)
    table.insert(calls, argv)
    if fail_on and #calls == fail_on then return { code = 1, stdout = "", stderr = "boom" } end
    return { code = 0, stdout = "", stderr = "" }
  end
end

T.test("dispatch: paste mode sends text only, no Enter", function()
  local calls, exec = recorder()
  local ok = dispatch.send("wA:p1", "line1\nline2", { submit = false }, exec)
  T.ok(ok)
  T.eq(#calls, 1)
  T.eq(calls[1], { "herdr", "pane", "send-text", "wA:p1", "line1\nline2" })
end)

T.test("dispatch: send mode uses agent prompt (auto-submits)", function()
  local calls, exec = recorder()
  local ok = dispatch.send("wA:p1", "hi", { submit = true }, exec)
  T.ok(ok)
  T.eq(#calls, 1)
  T.eq(calls[1], { "herdr", "agent", "prompt", "wA:p1", "hi" })
end)

T.test("dispatch: failed agent prompt returns err", function()
  local calls, exec = recorder(1)
  local ok, err = dispatch.send("wA:p1", "hi", { submit = true }, exec)
  T.eq(ok, false)
  T.ok(err:match("boom"))
  T.eq(#calls, 1)
end)

T.test("dispatch: failed pane send-text returns err", function()
  local calls, exec = recorder(1)
  local ok, err = dispatch.send("wA:p1", "hi", { submit = false }, exec)
  T.eq(ok, false)
  T.ok(err:match("boom"))
  T.eq(#calls, 1)
end)

-- The Herdr app host: the daemon has HERDR_NVIM_HOST=app and the wrapper's
-- path in HERDR_NVIM_SELF; both modes go through `herdr-nvim app-send`.
local function as_app(fn)
  local host, self = vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF
  vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF = "app", "/opt/herdr-nvim/bin/herdr-nvim"
  local ok, err = pcall(fn)
  vim.env.HERDR_NVIM_HOST, vim.env.HERDR_NVIM_SELF = host, self
  if not ok then error(err, 0) end
end

-- (That a submit is really submitted, and a paste only pasted, the app e2e
-- checks on a real agent.)
T.test("dispatch (app): paste mode never submits", function()
  as_app(function()
    local calls, exec = recorder()
    T.ok(dispatch.send("t5", "line1\nline2", { submit = false }, exec))
    T.ok(not vim.tbl_contains(calls[1], "--submit"))
  end)
end)

T.test("dispatch (app): a failed send names the app command", function()
  as_app(function()
    local _, exec = recorder(1)
    local ok, err = dispatch.send("t5", "hi", { submit = true }, exec)
    T.eq(ok, false)
    T.ok(err:match("app%-send") and err:match("boom"))
  end)
end)

T.test("dispatch (hc): submit is hc send", function()
  local id = vim.env.HC_TERMINAL_ID
  vim.env.HC_TERMINAL_ID = "t1"
  local calls, exec = recorder()
  local ok = dispatch.send("t2", "hi", { submit = true }, exec)
  vim.env.HC_TERMINAL_ID = id
  T.ok(ok)
  T.eq(calls, { { "hc", "send", "t2", "hi" } })
end)

T.test("dispatch (hc): a paste is bracketed only when the agent asked for it", function()
  local hc = require("herdr-nvim.hc")
  T.eq(hc.paste_bytes("a\nb", "\27[?1049h\27[?2004h> "), "\27[200~a\nb\27[201~")
  T.eq(hc.paste_bytes("a\nb", "\27[?2004h..\27[?2004l$ "), "a\rb", "unbracketed newlines would submit, as CR they type")
  T.eq(hc.paste_bytes("x\27[201~y", "\27[?2004h"), "\27[200~xy\27[201~", "a payload can't end the paste early")
  local frames, rest = hc.read_frames(hc.frame(7, 0, "hello") .. hc.frame(300, 2, "") .. "\0\0")
  T.eq(frames, { { channel = 7, kind = 0, payload = "hello" }, { channel = 300, kind = 2, payload = "" } })
  T.eq(rest, "\0\0")
end)

T.test("dispatch: a TUI pane inside a core terminal still sends through herdr", function()
  local id, pane = vim.env.HC_TERMINAL_ID, vim.env.HERDR_PANE_ID
  vim.env.HC_TERMINAL_ID, vim.env.HERDR_PANE_ID = "t1", "wA:p1"
  local calls, exec = recorder()
  dispatch.send("wA:p2", "hi", { submit = true }, exec)
  vim.env.HC_TERMINAL_ID, vim.env.HERDR_PANE_ID = id, pane
  T.eq(calls[1][1], "herdr")
end)
