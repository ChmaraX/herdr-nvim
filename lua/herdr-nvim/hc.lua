-- The Herdr app's comment backend: `hc`, from every nvim in an app terminal:
-- the app's own nvim (its daemon, HERDR_NVIM_HOST=app) and the person's own
-- nvim (HC_TERMINAL_ID), on this computer or on a remote machine (`hc machine
-- add`), where nothing of herdr-nvim is needed but this Lua. `hc` talks to
-- its machine's core, the one running the space's agents.
--   * agents: the live terminals of this space whose program reports a status;
--   * submit: `hc send` (paste, then Enter once the person pauses typing);
--   * paste without Enter: `terminal.attach` over framed `hc connect` (the hc
--     CLI and `terminal.send` always press Enter).
local exec_mod = require("herdr-nvim.exec")

local M = {}

-- The hc binary, as the binary's `rpc::hc_bin`: HERDR_NVIM_HC, else the one
-- beside the app's `herdr-app` (HERDR_APP_BIN; the macOS bundle has it there),
-- else hc on PATH (where a remote machine's install puts it).
function M.bin()
  local hc = vim.env.HERDR_NVIM_HC
  if hc and hc ~= "" then return hc end
  local app = vim.env.HERDR_APP_BIN
  if app and app ~= "" then
    local beside = vim.fs.joinpath(vim.fs.dirname(app), vim.fn.has("win32") == 1 and "hc.exe" or "hc")
    if vim.fn.executable(beside) == 1 then return beside end
  end
  return "hc"
end

local function failure(name, r)
  return name .. " failed: " .. (r.stderr ~= "" and vim.trim(r.stderr) or ("exit " .. r.code))
end

-- The replies to `calls` ({method, params} each) on one line-mode `hc connect`,
-- by position, or nil and an error.
function M.call(calls, exec)
  exec = exec or exec_mod.default_exec
  local lines = { vim.json.encode({ jsonrpc = "2.0", id = 0, method = "hello", params = vim.empty_dict() }) }
  for i, c in ipairs(calls) do
    table.insert(lines, vim.json.encode({ jsonrpc = "2.0", id = i, method = c[1], params = c[2] or vim.empty_dict() }))
  end
  local r = exec({ M.bin(), "connect" }, { stdin = table.concat(lines, "\n") .. "\n" })
  local by_id = {}
  for line in (r.stdout or ""):gmatch("[^\n]+") do
    local ok, msg = pcall(vim.json.decode, line)
    if ok and type(msg) == "table" and msg.id ~= nil then by_id[msg.id] = msg end
  end
  local out = {}
  for i, c in ipairs(calls) do
    local msg = by_id[i]
    if not msg then
      return nil, r.code ~= 0 and failure("hc connect", r) or ("hc connect: no reply to " .. c[1])
    end
    if msg.error then
      local e = msg.error
      return nil, string.format("hc %s failed: %s", c[1],
        type(e) == "table" and (e.message or vim.inspect(e)) or tostring(e))
    end
    out[i] = msg.result
  end
  return out
end

local function str(v) return type(v) == "string" and v ~= "" and v or nil end
-- A JSON object, or {} for anything else (null decodes to vim.NIL).
local function obj(v) return type(v) == "table" and v or {} end

-- This space's agents: live, reporting a status, in a tab of this space,
-- never this nvim's own terminal. `same_tab` marks this tab's, for the
-- auto-pick. The app's own nvim, a daemon with no terminal, knows its tab as
-- HERDR_TAB_ID (`<space>:<tab>`); any other nvim asks the core for its
-- terminal's labels.
function M.agents(exec)
  local me = str(vim.env.HC_TERMINAL_ID)
  local space, tab = (vim.env.HERDR_TAB_ID or ""):match("^([^:]+):(.+)$")
  local calls = { { "terminal.list", vim.empty_dict() } }
  if me then
    table.insert(calls, 1, { "terminal.get", { terminal = me } })
  elseif not space then
    return nil, "this nvim is in no Herdr app terminal"
  end
  local res, err = M.call(calls, exec)
  if not res then return nil, err end
  if me then
    local labels = obj(obj(res[1]).labels)
    space, tab = str(labels["herdr.space"]), str(labels["herdr.tab"])
    if not space then
      return nil, "this terminal (" .. me .. ") is in no Herdr space: open nvim in a terminal of the space"
    end
  end
  local out = {}
  for _, t in ipairs(obj(obj(res[#res]).terminals)) do
    t = obj(t)
    local l = obj(t.labels)
    local status = type(t.status) == "table" and t.status or nil
    local t_tab = str(l["herdr.tab"])
    if t.state == "live" and status and str(t.address) and t.address ~= me
      and l["herdr.space"] == space and t_tab then
      local kind = str(status.app) or "agent"
      table.insert(out, {
        pane_id = t.address,
        same_tab = t_tab == tab,
        kind = kind,
        status = str(status.state) or "unknown",
        cwd = str(obj(t.foreground).cwd) or str(t.cwd) or "",
        title = str(t.title) or kind,
      })
    end
  end
  return out
end

function M.send(terminal, text, submit, exec)
  if not submit then return M.paste(terminal, text) end
  exec = exec or exec_mod.default_exec
  local r = exec({ M.bin(), "send", terminal, text })
  if r.code ~= 0 then return false, failure("hc send", r) end
  return true
end

-- Framed `hc connect` (after `hello {framed: true}`): u32 LE channel, u8 kind, u32 LE length, payload.
local DATA, CREDIT, CLOSE = 0, 1, 2

local function u32(n)
  return string.char(n % 256, math.floor(n / 256) % 256, math.floor(n / 65536) % 256, math.floor(n / 16777216) % 256)
end

local function get_u32(s, i)
  local a, b, c, d = s:byte(i, i + 3)
  return a + b * 256 + c * 65536 + d * 16777216
end

function M.frame(channel, kind, payload)
  return u32(channel) .. string.char(kind) .. u32(#payload) .. payload
end

-- The whole frames at the front of `buf`, and what is left of it.
function M.read_frames(buf)
  local frames, i = {}, 1
  while #buf - i + 1 >= 9 do
    local len = get_u32(buf, i + 5)
    if #buf - i + 1 < 9 + len then break end
    table.insert(frames, { channel = get_u32(buf, i), kind = buf:byte(i + 4), payload = buf:sub(i + 9, i + 8 + len) })
    i = i + 9 + len
  end
  return frames, buf:sub(i)
end

local function last(s, needle)
  local at, from = nil, 1
  while true do
    local i = s:find(needle, from, true)
    if not i then return at end
    at, from = i, i + 1
  end
end

-- What a paste of `text` sends: wrapped in bracketed paste when the program
-- turned it on last (in the screen replay), else typed with newlines as CR.
function M.paste_bytes(text, replay)
  local on, off = last(replay, "\27[?2004h"), last(replay, "\27[?2004l")
  if on and (not off or on > off) then
    return "\27[200~" .. text:gsub("\27%[201~", "") .. "\27[201~"
  end
  return (text:gsub("\r\n", "\r"):gsub("\n", "\r"))
end

-- Paste without Enter: attach to the terminal as a second viewer at its own
-- size (nothing resizes), read the screen replay for its paste mode, write the
-- bytes, detach.
function M.paste(terminal, text)
  local res, err = M.call({ { "terminal.get", { terminal = terminal } } })
  if not res then return false, err end
  local facts = obj(res[1])
  local cols, rows = tonumber(facts.cols) or 80, tonumber(facts.rows) or 24

  local buf, hello, frames, exited = "", nil, {}, false
  local ok, proc = pcall(vim.system, { M.bin(), "connect" }, {
    stdin = true,
    stdout = function(_, data)
      if not data then return end
      buf = buf .. data
      if not hello then
        local nl = buf:find("\n", 1, true)
        if not nl then return end
        hello, buf = buf:sub(1, nl - 1), buf:sub(nl + 1)
      end
      local got
      got, buf = M.read_frames(buf)
      vim.list_extend(frames, got)
    end,
  }, function() exited = true end)
  if not ok then return false, "cannot run " .. M.bin() .. ": " .. tostring(proc) end

  local function finish(okay, msg)
    pcall(function() proc:write(nil) end)
    if not exited then pcall(function() proc:kill(15) end) end
    return okay, msg
  end
  -- A write to a `hc connect` that already exited is an error message, not a Lua error.
  local function write(data)
    return pcall(function() proc:write(data) end)
  end
  local gone = "hc connect: herdr-core closed the connection"
  local function wait_for(ms, cond)
    vim.wait(ms, function() return exited or cond() end, 10)
    return cond()
  end

  if not write(vim.json.encode({ jsonrpc = "2.0", id = 0, method = "hello", params = { framed = true } }) .. "\n") then
    return finish(false, gone)
  end
  if not wait_for(5000, function() return hello ~= nil end) then
    return finish(false, "hc connect: no reply from herdr-core")
  end
  local hok, hmsg = pcall(vim.json.decode, hello)
  if not hok or type(hmsg) ~= "table" or hmsg.error then
    return finish(false, "hc connect: " .. (hok and type(hmsg) == "table" and vim.inspect(hmsg.error) or "bad hello reply"))
  end

  local attach = vim.json.encode({ jsonrpc = "2.0", id = 1, method = "terminal.attach", params = {
    terminal = terminal, cols = cols, rows = rows, history = 0 } })
  if not write(M.frame(0, DATA, attach)) then return finish(false, gone) end
  local channel, attach_err
  wait_for(5000, function()
    for _, f in ipairs(frames) do
      if f.channel == 0 then
        local dok, msg = pcall(vim.json.decode, f.payload)
        if dok and type(msg) == "table" and msg.id == 1 then
          if msg.error then attach_err = msg.error.message or vim.inspect(msg.error) end
          channel = type(msg.result) == "table" and msg.result.channel or nil
          return true
        end
      end
    end
    return false
  end)
  if attach_err then return finish(false, "hc terminal.attach failed: " .. attach_err) end
  if not channel then return finish(false, "hc terminal.attach: no reply from herdr-core") end
  if not write(M.frame(channel, CREDIT, u32(1048576))) then return finish(false, gone) end

  -- The replay comes right after the attach; a short quiet gap ends it.
  local function replay()
    local parts = {}
    for _, f in ipairs(frames) do
      if f.channel == channel and f.kind == DATA then table.insert(parts, f.payload) end
    end
    return table.concat(parts)
  end
  local deadline, seen = vim.uv.now() + 800, -1
  while vim.uv.now() < deadline and not exited do
    vim.wait(150, function() return exited end, 10)
    if #frames == seen then break end
    seen = #frames
  end

  if not write(M.frame(channel, DATA, M.paste_bytes(text, replay())) .. M.frame(channel, CLOSE, "")) then
    return finish(false, gone)
  end
  -- Let the core take the input before the connection goes.
  vim.wait(200, function() return exited end, 10)
  return finish(true)
end

return M
