-- File operations for the Herdr app's native tree, done by the tab's nvim so
-- its buffers and language servers stay in step, as with LazyVim's explorer:
-- Snacks' own rename (LSP `workspace/willRenameFiles` / `didRenameFiles`),
-- trash and buffer delete when Snacks is there; the same steps done here
-- otherwise. `herdr-nvim fs '<request>'` calls run() with a JSON request
-- `{op, root, ...}` and gets a JSON answer, `{ok = true, ...}` or `{error}`.
--
-- Every path must be inside `root` (the tab's folder) unless the request says
-- `outside = true`, which the app sends only after the person confirmed.
-- `follow` is no file operation: the tab's folder moved (see `ops.follow`).
local M = {}
local uv = vim.uv or vim.loop
local WIN = vim.fn.has("win32") == 1

local function snacks()
  local ok, s = pcall(require, "snacks")
  return ok and type(s) == "table" and s.rename and s or nil
end

-- Absolute, with "/" between names on Windows too; a root keeps its "/"
-- (`C:` alone is the current folder on drive C).
local function norm(path)
  return vim.fs.normalize(vim.fn.fnamemodify(path, ":p"), { expand_env = false })
end

-- `dir` with a "/" after it to put a name on: a root has one already.
local function slash(dir)
  return dir:sub(-1) == "/" and dir or dir .. "/"
end

local function exists(path)
  return uv.fs_stat(path) ~= nil
end

-- `to` is `from` itself named in other case, on a volume that ignores case
-- (Windows; macOS by default). vim.fn.rename goes through a temp name then.
local function case_only(from, to)
  local a, b = uv.fs_lstat(from), uv.fs_lstat(to)
  return from ~= to and vim.fn.tolower(from) == vim.fn.tolower(to)
    and a ~= nil and b ~= nil and a.dev == b.dev and a.ino == b.ino
end

-- A path as compared: Windows names ignore case. A macOS or Linux volume
-- may not, so there a name is only ever its own.
local function key(path)
  return WIN and vim.fn.tolower(path) or path
end

local function under(path, dir)
  path, dir = key(path), key(dir)
  return path == dir or vim.startswith(path, slash(dir))
end

-- libuv answers C:\x on Windows; compared with paths from norm().
local function realpath(path)
  local resolved = uv.fs_realpath(path)
  return resolved and vim.fs.normalize(resolved, { expand_env = false })
end

-- Where `path` really is, symlinks resolved: a folder all the way, else its
-- deepest existing folder, with the rest appended (a file, or one still to
-- be made; a link itself is the link, not what it points to).
local function real(path)
  -- A symlink is itself, where its folder is: renaming or deleting it
  -- touches only the link, wherever it points.
  local stat = uv.fs_lstat(path)
  if stat and stat.type == "link" then
    return slash(realpath(vim.fs.dirname(path)) or vim.fs.dirname(path)) .. vim.fs.basename(path)
  end
  if vim.fn.isdirectory(path) == 1 then return realpath(path) or path end
  local dir, rest = vim.fs.dirname(path), { vim.fs.basename(path) }
  while not realpath(dir) and dir ~= vim.fs.dirname(dir) do
    table.insert(rest, 1, vim.fs.basename(dir))
    dir = vim.fs.dirname(dir)
  end
  return slash(realpath(dir) or dir) .. table.concat(rest, "/")
end

-- Every path inside the root, as the file system resolves them (a symlink in
-- the root to elsewhere is elsewhere), unless the person confirmed.
local function check_inside(req, ...)
  if req.outside then return end
  local root = real(norm(req.root or error("no root")))
  for _, path in ipairs({ ... }) do
    if not under(real(norm(path)), root) then
      -- Not an error the person can only read: the tree asks them instead.
      error({ outside = path, message = ("%s is outside %s"):format(path, root) })
    end
  end
end

-- Buffers whose file is `path` or inside it.
local function buffers_under(path)
  local out = {}
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    local name = vim.api.nvim_buf_get_name(buf)
    if name ~= "" and under(norm(name), path) then table.insert(out, buf) end
  end
  return out
end

-- The buffer named exactly `path`, if any.
local function buffer_named(path)
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if key(norm(vim.api.nvim_buf_get_name(buf))) == key(path) then return buf end
  end
end

-- Point every buffer of `from` (a file, or files inside a folder) at `to`.
-- The buffer itself is renamed, so its windows, unsaved edits, modified flag
-- and undo stay. A renamed buffer is marked "not edited" (`:w` would then say
-- E13 and want `:w!`), so it is reloaded from its new name and any unsaved
-- lines are put back on top: one more undo step, nothing written to disk.
local function move_buffers(from, to)
  for _, buf in ipairs(buffers_under(from)) do
    local old = norm(vim.api.nvim_buf_get_name(buf))
    local new = to .. old:sub(#from + 1)
    local lines = vim.bo[buf].modified and vim.api.nvim_buf_get_lines(buf, 0, -1, false)
    vim.api.nvim_buf_set_name(buf, new)
    -- Renaming leaves an unlisted buffer under the old name; nothing is there now.
    local left = buffer_named(old)
    if left and left ~= buf then pcall(vim.api.nvim_buf_delete, left, { force = true }) end
    vim.api.nvim_buf_call(buf, function()
      vim.cmd("silent keepalt edit!")
      if lines then
        vim.o.undolevels = vim.o.undolevels -- its own undo step
        vim.api.nvim_buf_set_lines(buf, 0, -1, false, lines)
      end
    end)
  end
end

-- `client:name(...)` on nvim 0.11+ (the `client.name(...)` calls are
-- deprecated there and gone in 0.13); 0.10 has only the dot calls.
local METHOD_CALLS = vim.fn.has("nvim-0.11") == 1
local function call(client, name, ...)
  if METHOD_CALLS then return client[name](client, ...) end
  return client[name](...)
end

-- The language servers' part of a rename (what Snacks.rename does).
local function lsp_rename(from, to, rename)
  local changes = { files = { { oldUri = vim.uri_from_fname(from), newUri = vim.uri_from_fname(to) } } }
  local clients = (vim.lsp.get_clients or vim.lsp.get_active_clients)()
  for _, client in ipairs(clients) do
    if call(client, "supports_method", "workspace/willRenameFiles") then
      local resp = call(client, "request_sync", "workspace/willRenameFiles", changes, 1000, 0)
      if resp and resp.result ~= nil then
        vim.lsp.util.apply_workspace_edit(resp.result, client.offset_encoding)
      end
    end
  end
  rename()
  for _, client in ipairs(clients) do
    if call(client, "supports_method", "workspace/didRenameFiles") then
      call(client, "notify", "workspace/didRenameFiles", changes)
    end
  end
end

-- `from` made again at `to`: a file, a folder with all in it, or a link as a
-- link to the same place. Not Snacks' copy, which follows links and reports
-- a failure only as a notification.
local function copy_path(from, to)
  local stat = assert(uv.fs_lstat(from))
  if stat.type == "link" then
    local dir = vim.fn.isdirectory(from) == 1
    local ok, err = uv.fs_symlink(assert(uv.fs_readlink(from)), to, { dir = dir })
    -- A folder link needs a privilege on Windows that a junction doesn't.
    if not ok and WIN and dir then ok, err = uv.fs_symlink(uv.fs_realpath(from), to, { junction = true }) end
    assert(ok, err)
  elseif stat.type == "directory" then
    -- The whole listing is read here, before the copy exists: a folder
    -- copied into itself gets itself as it was.
    local listing = assert(uv.fs_scandir(from))
    -- Writable while it fills; the source's mode once full (a read-only
    -- folder would refuse its own contents).
    assert(uv.fs_mkdir(to, 448))
    for name in uv.fs_scandir_next, listing do copy_path(from .. "/" .. name, to .. "/" .. name) end
    assert(uv.fs_chmod(to, stat.mode % 512))
  else
    assert(uv.fs_copyfile(from, to, { excl = true, ficlone = true }))
  end
end

-- Whether the folder `from` is a folder above `to` other than its parent:
-- then the copy's own folders are on its way down and it would never end
-- (into its direct child it ends: the listing is read before the child
-- exists). By identity, so a volume that ignores case can't hide it.
local function into_itself(from, to)
  local f = uv.fs_stat(from)
  if not f or f.type ~= "directory" then return false end
  local dir, parent = vim.fs.dirname(to), true
  while true do
    local s = uv.fs_stat(dir)
    if s and s.dev == f.dev and s.ino == f.ino then return not parent end
    local up = vim.fs.dirname(dir)
    if up == dir then return false end
    dir, parent = up, false
  end
end

local function copy(from, to)
  if into_itself(from, to) then error("cannot copy a folder into a folder inside it: " .. to) end
  copy_path(from, to)
end

local ops = {}

-- The explorer defaults of the person's nvim (Snacks' `hidden` / `ignored`).
function ops.defaults()
  local s = snacks()
  local ok, opts = pcall(function() return s.picker.config.get({ source = "explorer" }) end)
  opts = ok and type(opts) == "table" and opts or {}
  return { ok = true, hidden = opts.hidden == true, ignored = opts.ignored == true, snacks = s ~= nil }
end

-- {path, folder}: a new file (opened in nvim), or a folder when `folder`.
function ops.create(req)
  local path = norm(req.path)
  check_inside(req, path)
  if exists(path) then error("already exists: " .. path) end
  vim.fn.mkdir(req.folder and path or vim.fs.dirname(path), "p")
  if not req.folder then
    vim.fn.writefile({}, path)
    vim.cmd.edit(vim.fn.fnameescape(path))
  end
  return { ok = true, path = path }
end

-- {path, to}: rename or move, telling the language servers.
function ops.rename(req)
  local from, to = norm(req.path), norm(req.to)
  check_inside(req, from, to)
  if not exists(from) then error("no such file: " .. from) end
  if exists(to) and not case_only(from, to) then error("already exists: " .. to) end
  -- Snacks' own rename swaps in a fresh buffer and force-deletes the old one,
  -- losing unsaved edits, so the buffers are always moved here; Snacks, when
  -- it is there, only tells the language servers.
  local s = snacks()
  local tell = s and s.rename.on_rename_file or lsp_rename
  tell(from, to, function()
    vim.fn.mkdir(vim.fs.dirname(to), "p")
    if vim.fn.rename(from, to) ~= 0 then error("could not rename " .. from) end
    move_buffers(from, to)
  end)
  if not exists(to) then error("could not rename " .. from) end
  return { ok = true, path = to, lsp = true }
end

-- {path, to}: copy a file or folder.
function ops.copy(req)
  local from, to = norm(req.path), norm(req.to)
  check_inside(req, from, to)
  if exists(to) then error("already exists: " .. to) end
  copy(from, to)
  return { ok = true, path = to }
end

-- Runs `op` ({root, outside, path, to}) for each of `req.paths`, to the same
-- name in `req.dir`; the paths it made.
local function each_into(req, op)
  local done = {}
  for _, path in ipairs(req.paths or {}) do
    local to = slash(norm(req.dir)) .. vim.fn.fnamemodify(norm(path), ":t")
    table.insert(done, op({ root = req.root, outside = req.outside, path = path, to = to }).path)
  end
  return { ok = true, paths = done }
end

-- {paths, dir}: move each into `dir` (a rename each, language servers told).
function ops.move(req) return each_into(req, ops.rename) end

-- {paths, dir}: copy each into `dir`.
function ops.copy_into(req) return each_into(req, ops.copy) end

-- {paths}: to the trash when the person's Snacks says so, else deleted; their
-- buffers go too.
function ops.delete(req)
  local s = snacks()
  for _, raw in ipairs(req.paths or {}) do
    local path = norm(raw)
    check_inside(req, path)
    local trashed = false
    if s then
      local ok, err = require("snacks.explorer.actions").trash(path)
      if not ok then error(err or ("could not delete " .. path)) end
      trashed = true
    elseif vim.fn.delete(path, "rf") ~= 0 then
      error("could not delete " .. path)
    end
    for _, buf in ipairs(buffers_under(path)) do
      if s then s.bufdelete({ buf = buf, force = true }) else vim.api.nvim_buf_delete(buf, { force = true }) end
    end
    if exists(path) and not trashed then error("could not delete " .. path) end
  end
  return { ok = true }
end

-- {paths}: into nvim's register, as Snacks' explorer yanks.
function ops.yank(req)
  local register = vim.v.register ~= "" and vim.v.register or "+"
  vim.fn.setreg(register, table.concat(vim.tbl_map(norm, req.paths or {}), "\n"), "l")
  return { ok = true, register = register, count = #(req.paths or {}) }
end

-- {dir}: copy the files in that register into `dir`.
function ops.paste(req)
  local dir = norm(req.dir)
  check_inside(req, dir)
  local register = vim.v.register ~= "" and vim.v.register or "+"
  local files = vim.tbl_filter(function(f) return f ~= "" and exists(f) end,
    vim.split(vim.fn.getreg(register) or "", "\n", { plain = true }))
  if #files == 0 then error(("the %s register holds no files"):format(register)) end
  local pasted = {}
  for _, from in ipairs(files) do
    local to = slash(dir) .. vim.fn.fnamemodify(from, ":t")
    if exists(to) then error("already exists: " .. to) end
    copy(norm(from), to)
    table.insert(pasted, to)
  end
  return { ok = true, paths = pasted }
end

-- Home or a file system root: never the work, and a costly tree.
local function too_wide(path)
  local home = realpath(uv.os_homedir() or "")
  return (home and key(path) == key(home)) or path:match("^/$") ~= nil or path:match("^%a:/$") ~= nil
end

-- {path}: the tab's folder is now `path` (the binary works it out from the
-- pane the person works in: tree.rs `fs_cmd`). Kept in
-- `g:herdr_nvim_folder` and the state file's `folder`, which the tree roots
-- on. Not for home, `/`, or the same folder. nvim's own cwd follows only
-- while it is still the old folder, with no `:lcd` or `:tcd` here: a folder
-- the person chose stays. `moved`: the folder changed; `cd`: nvim's too.
function ops.follow(req)
  local path = realpath(norm(req.path))
  if not path or vim.fn.isdirectory(path) ~= 1 then error("not a folder: " .. req.path) end
  local old = vim.g.herdr_nvim_folder and realpath(vim.g.herdr_nvim_folder)
  if too_wide(path) or (old and key(old) == key(path)) then
    return { ok = true, folder = old, moved = false, cd = false }
  end
  local cwd = realpath(vim.fn.getcwd(-1, -1))
  local cd = old ~= nil and cwd ~= nil and key(cwd) == key(old)
    and vim.fn.haslocaldir(0) == 0 and vim.fn.haslocaldir(-1, 0) == 0
  -- Before the :cd, whose DirChanged writes the state again: every write
  -- from here on names the new folder, so a tree that reads only one sees it.
  vim.g.herdr_nvim_folder = path
  require("herdr-nvim.app").write_state({ folder = path })
  if cd then vim.cmd.cd(vim.fn.fnameescape(path)) end
  return { ok = true, folder = path, moved = true, cd = cd }
end

function M.run(json)
  local ok, req = pcall(vim.json.decode, json)
  if not ok or type(req) ~= "table" or not ops[req.op] then
    return vim.json.encode({ error = "unknown request" })
  end
  local done, result = pcall(ops[req.op], req)
  if not done and type(result) == "table" and result.outside then
    result = { error = result.message, outside = result.outside }
  elseif not done then
    result = { error = tostring(result):gsub("^[^:]+:%d+: ", "") }
  end
  return vim.json.encode(result)
end

M.ops = ops
return M
