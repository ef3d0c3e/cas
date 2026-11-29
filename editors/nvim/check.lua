-- The headless Neovim check of cas-lsp (CAS-DOC-61 §23), run by CI's `neovim` job:
--   nvim --clean --headless -l editors/nvim/check.lua <cas-lsp binary> <fixture.cas>
-- Eight checks in order; the first that fails writes "check <name> failed: <what it saw>"
-- to stderr and exits 1. Every wait is bounded at 20 s.

local server = vim.fn.fnamemodify(assert(arg[1], 'usage: check.lua <server> <fixture>'), ':p')
local fixture = vim.fn.fnamemodify(assert(arg[2], 'usage: check.lua <server> <fixture>'), ':p')

local function fail(name, saw)
  io.stderr:write(('check %s failed: %s\n'):format(name, saw))
  os.exit(1)
end

local function wait(condition)
  return vim.wait(20000, condition, 50)
end

-- A JSON null: Neovim decodes it as vim.NIL (rpc.lua:374).
local function null(v)
  return v == nil or v == vim.NIL
end

-- The fixture in the current window: Neovim refreshes inlay hints only for shown buffers
-- (inlay_hint.lua on_refresh). Without 'eol' the server's text ends at `z := 1 +`
-- (lsp.lua _buf_get_full_text), so the parse error sits on that line, not past it.
vim.cmd.edit(vim.fn.fnameescape(fixture))
local buf = vim.api.nvim_get_current_buf()
vim.bo[buf].eol = false
local uri = vim.uri_from_bufnr(buf)

vim.lsp.inlay_hint.enable(true, { bufnr = buf })
local client_id = vim.lsp.start({
  name = 'cas-lsp',
  cmd = { server },
  root_dir = vim.fn.getcwd(),
}, { bufnr = buf })
if not client_id then
  fail('start', 'vim.lsp.start returned nil')
end
local client = assert(vim.lsp.get_client_by_id(client_id))

-- `method` on `bufnr`, waited for: the answer's (err, result), or fails `name`.
local function request(name, method, params, bufnr)
  local done, err, result = false, nil, nil
  local ok, id = client:request(method, params, function(e, r)
    done, err, result = true, e, r
  end, bufnr)
  if not ok then
    fail(name, method .. ' was not sent')
  end
  if not wait(function()
    return done
  end) then
    fail(name, ('no answer to %s (id %s)'):format(method, tostring(id)))
  end
  return err, result
end

-- 1. start
if not wait(function()
  return client.initialized == true
end) then
  fail('start', 'the client did not initialize')
end
if client.offset_encoding ~= 'utf-8' then
  fail('start', 'offset_encoding ' .. tostring(client.offset_encoding))
end
local experimental = client.server_capabilities.experimental
local cas = type(experimental) == 'table' and experimental.cas or nil
if type(cas) ~= 'table' or cas.version ~= 1 then
  fail('start', 'experimental ' .. vim.inspect(experimental))
end

-- 2. diagnostics: one Error, on `z := 1 +` (0-based line 3).
if not wait(function()
  return #vim.diagnostic.get(buf) > 0
end) then
  fail('diagnostics', 'no diagnostics')
end
local errors = vim.diagnostic.get(buf, { severity = vim.diagnostic.severity.ERROR })
if #errors ~= 1 or errors[1].lnum ~= 3 then
  fail('diagnostics', vim.inspect(vim.diagnostic.get(buf)))
end

-- 3. completion: just after the `f` of `f(y) - 1`, a name, so the builtins are offered.
local err, result = request('completion', 'textDocument/completion', {
  textDocument = { uri = uri },
  position = { line = 2, character = 1 },
}, buf)
local items = (type(result) == 'table' and (result.items or result)) or {}
local sin = false
for _, item in ipairs(items) do
  sin = sin or item.label == 'sin'
end
if err or not sin then
  fail('completion', ('no `sin` among %d items (err %s)'):format(#items, vim.inspect(err)))
end

-- 4. hover: at the `f` of the first line.
err, result = request('hover', 'textDocument/hover', {
  textDocument = { uri = uri },
  position = { line = 0, character = 0 },
}, buf)
-- MarkupContent, a MarkedString or a list of them: not empty.
local contents = type(result) == 'table' and result.contents or nil
local empty = null(contents)
  or contents == ''
  or (type(contents) == 'table' and (contents.value == '' or (null(contents.value) and #contents == 0)))
if err or empty then
  fail('hover', vim.inspect({ err = err, result = result }))
end

-- 5. run: the statement starting on line 2 (`f(y) - 1`) gives "100".
err, result = request('run', 'cas/run', { textDocument = { uri = uri } }, buf)
if err or type(result) ~= 'table' then
  fail('run', vim.inspect({ err = err, result = result }))
end
local third = {}
for _, statement in ipairs(result.statements or {}) do
  if statement.range.start.line == 2 then
    table.insert(third, statement)
  end
end
local s = third[1]
if
  #third ~= 1
  or s.status ~= 'ran'
  or null(s.result)
  or s.result.input ~= '100'
  or not null(result.stopped)
then
  fail('run', vim.inspect(result))
end

-- 6. symbols: f (a rule) and y (a value), both with ranges.
err, result = request('symbols', 'cas/symbols', { textDocument = { uri = uri } }, buf)
local found = {}
for _, d in ipairs(type(result) == 'table' and result.definitions or {}) do
  found[d.name] = d
end
local f, y = found.f, found.y
if
  err
  or not f
  or f.kind ~= 'rule'
  or f.text ~= 'f(x) := x^2 + 1'
  or null(f.range)
  or not y
  or y.kind ~= 'value'
  or y.text ~= '10'
  or null(y.range)
then
  fail('symbols', vim.inspect({ err = err, result = result }))
end

-- 7. inlay hints: after the run's refresh, exactly one, `= 100` on line 2. `y := f(3);` is
-- quiet, a rule shows nothing, and the broken `z := 1 +` is skipped (lower.rs, inlay_hints.rs).
local hints = {}
wait(function()
  hints = vim.lsp.inlay_hint.get({ bufnr = buf })
  return #hints > 0
end)
local hint = hints[1] and hints[1].inlay_hint
if #hints ~= 1 or hint.position.line ~= 2 or hint.label ~= '= 100' then
  fail('inlay hints', vim.inspect(hints))
end

-- 8. cancel: a spin that never ends on its own; the cancel's answer clears the request
-- (client.lua notify-reply), though Neovim drops its -32800 callback (rpc.lua). Then the
-- same document runs again.
local spin = vim.api.nvim_create_buf(true, false)
vim.api.nvim_buf_set_name(spin, vim.fs.joinpath(vim.fn.getcwd(), 'spin.cas'))
vim.api.nvim_buf_set_lines(spin, 0, -1, false, {
  'begin k := 0; while true do k := k + 1 end; k end',
})
if not vim.lsp.buf_attach_client(spin, client_id) then
  fail('cancel', 'the client did not attach to the spin buffer')
end
local spin_uri = vim.uri_from_bufnr(spin)
local ok, id = client:request('cas/run', { textDocument = { uri = spin_uri } }, function() end, spin)
if not ok then
  fail('cancel', 'cas/run was not sent')
end
vim.wait(1000)
client:cancel_request(id)
if not wait(function()
  return client.requests[id] == nil
end) then
  fail('cancel', 'no answer to the cancelled request: ' .. vim.inspect(client.requests[id]))
end
vim.api.nvim_buf_set_lines(spin, 0, -1, false, { '1 + 1' })
err, result = request('cancel', 'cas/run', { textDocument = { uri = spin_uri } }, spin)
local shown = {}
for _, statement in ipairs(type(result) == 'table' and result.statements or {}) do
  if not null(statement.result) then
    table.insert(shown, statement.result.input)
  end
end
if err or #shown ~= 1 or shown[1] ~= '2' then
  fail('cancel', vim.inspect({ err = err, result = result }))
end

client:stop()
if not wait(function()
  return vim.lsp.get_client_by_id(client_id) == nil
end) then
  io.stderr:write('the client did not exit\n')
  os.exit(1)
end
os.exit(0)
