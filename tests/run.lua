-- Minimal test harness. Run: nvim --headless --noplugin -u NONE -l tests/run.lua
local root = vim.fs.dirname(vim.fs.dirname(debug.getinfo(1, "S").source:sub(2)))
package.path = root .. "/lua/?.lua;" .. root .. "/lua/?/init.lua;" .. package.path

-- The tests choose their host themselves: nothing of the Herdr (TUI, app or
-- herdr-core terminal) this suite happens to run in may pick it for them.
for name in pairs(vim.fn.environ()) do
  if name:match("^HERDR_") or name:match("^HC_") then vim.env[name] = nil end
end

_G.T = { _tests = {} }
function T.test(name, fn) table.insert(T._tests, { name = name, fn = fn }) end
function T.eq(actual, expected, msg)
  if not vim.deep_equal(actual, expected) then
    error(string.format("%s\nexpected: %s\ngot:      %s",
      msg or "not equal", vim.inspect(expected), vim.inspect(actual)), 2)
  end
end
function T.ok(cond, msg) if not cond then error(msg or "expected truthy", 2) end end
-- Runs fn with these env vars set (false: unset), then puts them back, also
-- when an assertion in fn fails.
function T.with_env(vars, fn)
  local saved = {}
  for k, v in pairs(vars) do saved[k] = vim.env[k] or false; vim.env[k] = v or nil end
  local ok, err = pcall(fn)
  for k, v in pairs(saved) do vim.env[k] = v or nil end
  if not ok then error(err, 0) end
end

local files = vim.fn.glob(root .. "/tests/test_*.lua", false, true)
for _, f in ipairs(files) do dofile(f) end

local failed = 0
for _, t in ipairs(T._tests) do
  local t0 = vim.uv.hrtime()
  local ok, err = pcall(t.fn)
  local ms = string.format("%.1fms", (vim.uv.hrtime() - t0) / 1e6)
  if ok then print("PASS " .. t.name .. " (" .. ms .. ")")
  else failed = failed + 1; print("FAIL " .. t.name .. " (" .. ms .. ")\n  " .. tostring(err)) end
end
print(string.format("%d/%d passed", #T._tests - failed, #T._tests))
os.exit(failed == 0 and 0 or 1)
