-- Re-aiming the tab's nvim (src/aim.rs, "Where nvim opens"). It starts in
-- the folder it was opened for, kept as `g:herdr_nvim_folder` (the daemon
-- gets it with `--cmd`). Opened again from another place, the binary aims it
-- there: its cwd moves only while it is still the last aim with no `:lcd`
-- or `:tcd` here, so a folder the person chose with `:cd` stays.
local M = {}

local function real(path)
  local resolved = path and path ~= "" and (vim.uv or vim.loop).fs_realpath(path)
  return resolved and vim.fs.normalize(resolved, { expand_env = false }) or nil
end

-- Windows names ignore case.
local function same(a, b)
  if not a or not b then return false end
  if vim.fn.has("win32") == 1 then return vim.fn.tolower(a) == vim.fn.tolower(b) end
  return a == b
end

-- Aim at `path`, a folder. Returns {folder, cd}: `cd`, nvim's cwd moved.
function M.aim(path)
  local to = real(path)
  if not to or vim.fn.isdirectory(to) ~= 1 then error("not a folder: " .. tostring(path)) end
  local cwd = real(vim.fn.getcwd(-1, -1))
  local last = real(vim.g.herdr_nvim_folder) or cwd
  vim.g.herdr_nvim_folder = to
  local cd = not same(cwd, to) and same(cwd, last)
    and vim.fn.haslocaldir(0) == 0 and vim.fn.haslocaldir(-1, 0) == 0
  if cd then vim.cmd.cd(vim.fn.fnameescape(to)) end
  return { folder = to, cd = cd }
end

return M
