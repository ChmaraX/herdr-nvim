-- Re-aiming the tab's nvim as it opens again (lua/herdr-nvim/aim.lua): its
-- cwd moves to the new place only while the person didn't move it.
local aim = require("herdr-nvim.aim")

local function tmpdir()
  local dir = vim.fn.tempname()
  vim.fn.mkdir(dir .. "/src", "p")
  return vim.fs.normalize(vim.uv.fs_realpath(dir))
end

local function real(path) return vim.fs.normalize(vim.uv.fs_realpath(path)) end
local function cwd() return real(vim.fn.getcwd()) end

T.test("aim: nvim's cwd moves to the new place unless the person moved it", function()
  local a, b, c = tmpdir(), tmpdir(), tmpdir()
  local before, kept = vim.fn.getcwd(), vim.g.herdr_nvim_folder
  local ok, err = pcall(function()
    -- Started in A (the daemon's --cmd), opened again from B: it goes there.
    vim.cmd.cd(a)
    vim.g.herdr_nvim_folder = a
    T.eq(aim.aim(b), { folder = b, cd = true })
    T.eq(cwd(), b)
    -- The same place again (a trailing slash is the same place): nothing.
    T.eq(aim.aim(b .. "/"), { folder = b, cd = false })
    -- The person's own :cd stays, however often it is opened elsewhere.
    vim.cmd.cd(c .. "/src")
    T.eq(aim.aim(a), { folder = a, cd = false })
    T.eq(aim.aim(b), { folder = b, cd = false })
    T.eq(cwd(), c .. "/src")
    -- Back in the last aim by hand: it moves again.
    vim.cmd.cd(b)
    T.eq(aim.aim(a).cd, true)
    -- A window's :lcd stays, and the global cwd under it too.
    vim.cmd.lcd(c)
    T.eq(aim.aim(b), { folder = b, cd = false })
    T.eq(cwd(), c)
    T.eq(real(vim.fn.getcwd(-1, -1)), a)
    T.ok(not pcall(aim.aim, a .. "/src/missing"))
  end)
  vim.cmd.cd(vim.fn.fnameescape(before))
  vim.g.herdr_nvim_folder = kept
  assert(ok, err)
end)

T.test("aim: a :cd made before the first re-aim stays", function()
  local a, b, c = tmpdir(), tmpdir(), tmpdir()
  local before, kept = vim.fn.getcwd(), vim.g.herdr_nvim_folder
  local ok, err = pcall(function()
    vim.g.herdr_nvim_folder = a -- where the daemon started
    vim.cmd.cd(c)
    T.eq(aim.aim(b), { folder = b, cd = false })
    T.eq(cwd(), c)
  end)
  vim.cmd.cd(vim.fn.fnameescape(before))
  vim.g.herdr_nvim_folder = kept
  assert(ok, err)
end)
