-- The headless Neovim check of cas-lsp (CAS-DOC-61 §23), run by CI's `neovim` job:
--   nvim --clean --headless -l editors/nvim/check.lua <cas-lsp binary> <fixture.cas> [<corpus dir>]
-- Eleven checks in order, the eleventh (corpus) only with a corpus dir; the first that fails
-- writes "check <name> failed: <what it saw>" to stderr and exits 1. Every wait is bounded
-- at 20 s, except the corpus check's, at 120 s each (a debug build runs the corpus).

local usage = 'usage: check.lua <server> <fixture> [<corpus dir>]'
local server = vim.fn.fnamemodify(assert(arg[1], usage), ':p')
local fixture = vim.fn.fnamemodify(assert(arg[2], usage), ':p')
local corpus = arg[3]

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

-- The uris the server published diagnostics for, an empty list included (check 11).
local published = {}
local on_publish = vim.lsp.handlers['textDocument/publishDiagnostics']
vim.lsp.handlers['textDocument/publishDiagnostics'] = function(err, params, ctx, config)
  if type(params) == 'table' and type(params.uri) == 'string' then
    published[params.uri] = true
  end
  return on_publish(err, params, ctx, config)
end

-- The server's exit, once it exits: { code, signal }.
local exited = nil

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
  on_exit = function(code, signal)
    exited = { code = code, signal = signal }
  end,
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

-- 9. plot (CAS-DOC-63 §6-§7): a run's graphic, no LaTeX or MathML, one curve over x -1..1;
-- cas/plot re-samples it over -2..2; a version no run keeps is stale (-32801).
local plot = vim.api.nvim_create_buf(true, false)
vim.api.nvim_buf_set_name(plot, vim.fs.joinpath(vim.fn.getcwd(), 'plot.cas'))
vim.api.nvim_buf_set_lines(plot, 0, -1, false, { 'plotfunc(x^2, x = -1 .. 1, xstep = 0.5)' })
if not vim.lsp.buf_attach_client(plot, client_id) then
  fail('plot', 'the client did not attach to the plot buffer')
end
local plot_uri = vim.uri_from_bufnr(plot)

-- A graphic with a numeric id whose first item is a curve with a non-empty run of
-- (x, y) pairs and a colour, its view's x being `x`.
local function curve(g, x)
  local item = type(g) == 'table' and type(g.items) == 'table' and g.items[1] or nil
  local run = type(item) == 'table' and type(item.runs) == 'table' and item.runs[1] or nil
  return type(item) == 'table'
    and type(g.id) == 'number'
    and type(g.view) == 'table'
    and type(g.view.x) == 'table'
    and g.view.x[1] == x[1]
    and g.view.x[2] == x[2]
    and #g.items == 1
    and item.kind == 'curve'
    and type(run) == 'table'
    and #run > 0
    and #run % 2 == 0
    and type(item.style) == 'table'
    and type(item.style.color) == 'string'
end

err, result = request('plot', 'cas/run', { textDocument = { uri = plot_uri } }, plot)
local statements = type(result) == 'table' and result.statements or {}
local r = statements[1] and statements[1].result
if
  err
  or #statements ~= 1
  or null(r)
  or not null(r.latex)
  or not null(r.mathml)
  or type(r.graphics) ~= 'table'
  or #r.graphics ~= 1
  or not curve(r.graphics[1], { -1, 1 })
then
  fail('plot', vim.inspect({ err = err, result = result }))
end
local version, graphic = result.version, r.graphics[1].id
err, result = request('plot', 'cas/plot', {
  textDocument = { uri = plot_uri },
  version = version,
  ids = { graphic },
  window = { x = { -2, 2 }, y = vim.NIL },
}, plot)
if
  err
  or type(result) ~= 'table'
  or result.version ~= version
  or type(result.graphics) ~= 'table'
  or #result.graphics ~= 1
  or result.graphics[1].id ~= graphic
  or not curve(result.graphics[1], { -2, 2 })
then
  fail('plot', vim.inspect({ err = err, result = result }))
end
err, result = request('plot', 'cas/run', { textDocument = { uri = plot_uri } }, plot)
if err then
  fail('plot', vim.inspect({ err = err, result = result }))
end
err, result = request('plot', 'cas/plot', {
  textDocument = { uri = plot_uri },
  version = version + 1,
  ids = { graphic },
  window = { x = { -2, 2 }, y = vim.NIL },
}, plot)
if type(err) ~= 'table' or err.code ~= -32801 then
  fail('plot', 'a stale version: ' .. vim.inspect({ err = err, result = result }))
end

-- 10. plot3d (CAS-DOC-63 §6-§7): a run's graphic, no LaTeX or MathML, one 3 x 3 surface
-- with a view z; cas/plot re-samples it over x, y -2..2 with the view z the window's.
local plot3d = vim.api.nvim_create_buf(true, false)
vim.api.nvim_buf_set_name(plot3d, vim.fs.joinpath(vim.fn.getcwd(), 'plot3d.cas'))
vim.api.nvim_buf_set_lines(
  plot3d,
  0,
  -1,
  false,
  { 'plot3d(x^2 + y^2, x = -1 .. 1, y = -1 .. 1, xstep = 1, ystep = 1)' }
)
if not vim.lsp.buf_attach_client(plot3d, client_id) then
  fail('plot3d', 'the client did not attach to the plot3d buffer')
end
local plot3d_uri = vim.uri_from_bufnr(plot3d)

-- A graphic with a numeric id whose only item is a 3 x 3 surface of 27 coordinates,
-- its view's z a 2-list. A 3D item is checked by its own kind, never as a 2D one.
local function surface(g)
  local item = type(g) == 'table' and type(g.items) == 'table' and g.items[1] or nil
  return type(item) == 'table'
    and type(g.id) == 'number'
    and type(g.view) == 'table'
    and type(g.view.z) == 'table'
    and #g.view.z == 2
    and #g.items == 1
    and item.kind == 'surface'
    and item.rows == 3
    and item.cols == 3
    and type(item.points) == 'table'
    and #item.points == 27
end

err, result = request('plot3d', 'cas/run', { textDocument = { uri = plot3d_uri } }, plot3d)
statements = type(result) == 'table' and result.statements or {}
r = statements[1] and statements[1].result
if
  err
  or #statements ~= 1
  or null(r)
  or not null(r.latex)
  or not null(r.mathml)
  or type(r.graphics) ~= 'table'
  or #r.graphics ~= 1
  or not surface(r.graphics[1])
then
  fail('plot3d', vim.inspect({ err = err, result = result }))
end
version, graphic = result.version, r.graphics[1].id
err, result = request('plot3d', 'cas/plot', {
  textDocument = { uri = plot3d_uri },
  version = version,
  ids = { graphic },
  window = { x = { -2, 2 }, y = { -2, 2 }, z = { 0, 10 } },
}, plot3d)
local g = type(result) == 'table' and type(result.graphics) == 'table' and result.graphics[1] or nil
if
  err
  or not surface(g)
  or result.version ~= version
  or #result.graphics ~= 1
  or g.id ~= graphic
  or type(g.view.x) ~= 'table'
  or g.view.x[1] ~= -2
  or g.view.x[2] ~= 2
  or g.view.z[1] ~= 0
  or g.view.z[2] ~= 10
then
  fail('plot3d', vim.inspect({ err = err, result = result }))
end

-- 11. corpus (CAS-766): each file of <corpus dir>/expected.txt, `<file> <source> [<line>:<status>
-- ...]`, is a byte copy of its source; opened in the current window it gets its diagnostics,
-- runs with the statuses listed (0-based start lines; any other statement `ran`) and none
-- stopped, and gives its symbols. Status mismatches are reported together, for every file.
if corpus then
  local function bytes(path)
    local file = io.open(path, 'rb')
    if not file then
      return nil
    end
    local text = file:read('*a')
    file:close()
    return text
  end

  -- Waits for `condition` on behalf of `file`'s `what`; fails on a timeout or the server's exit.
  local function corpus_wait(file, what, condition)
    vim.wait(120000, function()
      return exited ~= nil or condition()
    end, 50)
    if condition() then
      return
    end
    if exited then
      fail(
        'corpus',
        ('%s: the server exited (%s, %s)'):format(file, tostring(exited.code), tostring(exited.signal))
      )
    end
    fail('corpus', ('%s: no %s within 120 s'):format(file, what))
  end

  local function corpus_request(file, method, params, bufnr)
    local done, e, r = false, nil, nil
    local sent = client:request(method, params, function(e_, r_)
      done, e, r = true, e_, r_
    end, bufnr)
    if not sent then
      fail('corpus', ('%s: %s was not sent'):format(file, method))
    end
    corpus_wait(file, method, function()
      return done
    end)
    return e, r
  end

  local manifest = vim.fs.joinpath(corpus, 'expected.txt')
  local text = bytes(manifest) or fail('corpus', 'no ' .. manifest)
  local entries, listed = {}, {}
  for line in vim.gsplit(text, '\n', { plain = true }) do
    local fields = vim.split(vim.trim(line), '%s+', { trimempty = true })
    if #fields > 0 then
      if #fields < 2 then
        fail('corpus', manifest .. ': no source on `' .. line .. '`')
      end
      local entry = { file = fields[1], source = fields[2], statuses = {}, list = {} }
      for i = 3, #fields do
        local at, status = fields[i]:match('^(%d+):(%a+)$')
        if not at then
          fail('corpus', ('%s: `%s` on the line of %s'):format(manifest, fields[i], entry.file))
        end
        entry.statuses[tonumber(at)] = status
        table.insert(entry.list, fields[i])
      end
      table.insert(entries, entry)
      listed[entry.file] = true
    end
  end
  local present = {}
  for _, path in ipairs(vim.fn.glob(vim.fs.joinpath(corpus, '*.cas'), false, true)) do
    local file = vim.fs.basename(path)
    present[file] = true
    if not listed[file] then
      fail('corpus', ('%s has no line in %s'):format(path, manifest))
    end
  end
  for _, entry in ipairs(entries) do
    if not present[entry.file] then
      fail('corpus', ('%s lists %s, which is not in %s'):format(manifest, entry.file, corpus))
    end
  end

  local wrong = {}
  for _, entry in ipairs(entries) do
    local file = entry.file
    local path = vim.fs.joinpath(corpus, file)
    local copy, source = bytes(path), bytes(entry.source)
    if not copy or not source or copy ~= source then
      fail('corpus', ('%s is not a byte copy of %s'):format(path, entry.source))
    end

    vim.cmd.edit(vim.fn.fnameescape(vim.fn.fnamemodify(path, ':p')))
    local b = vim.api.nvim_get_current_buf()
    local u = vim.uri_from_bufnr(b)
    if not vim.lsp.buf_attach_client(b, client_id) then
      fail('corpus', file .. ': the client did not attach')
    end
    corpus_wait(file, 'textDocument/publishDiagnostics', function()
      return published[u] == true
    end)

    err, result = corpus_request(file, 'cas/run', { textDocument = { uri = u } }, b)
    if err or type(result) ~= 'table' or type(result.statements) ~= 'table' then
      fail('corpus', file .. ': cas/run ' .. vim.inspect({ err = err, result = result }))
    end
    local result_statements = result.statements
    if #result.statements == 0 then
      fail('corpus', file .. ': cas/run gave no statements')
    end
    local seen, got, bad = {}, {}, not null(result.stopped)
    for _, statement in ipairs(result.statements) do
      local at = statement.range.start.line
      seen[at] = true
      if statement.status ~= (entry.statuses[at] or 'ran') then
        bad = true
      end
      if statement.status ~= 'ran' then
        table.insert(got, ('%d:%s'):format(at, tostring(statement.status)))
      end
    end
    for at in pairs(entry.statuses) do
      bad = bad or not seen[at]
    end
    if bad then
      table.insert(
        wrong,
        ('%s: got [%s], expected [%s]%s'):format(
          file,
          table.concat(got, ' '),
          table.concat(entry.list, ' '),
          null(result.stopped) and '' or (', stopped ' .. vim.inspect(result.stopped))
        )
      )
    end

    err, result = corpus_request(file, 'cas/symbols', { textDocument = { uri = u } }, b)
    local definitions = type(result) == 'table' and result.definitions or nil
    local fine = not err and type(definitions) == 'table' and vim.islist(definitions)
    for _, d in ipairs(fine and definitions or {}) do
      fine = fine and type(d) == 'table' and type(d.name) == 'string' and not null(d.range)
    end
    if not fine then
      fail('corpus', file .. ': cas/symbols ' .. vim.inspect({ err = err, result = result }))
    end
    -- The log's evidence that the file ran: its counts (the script is otherwise silent).
    io.stdout:write(
      ('corpus %s: %d statements, %d not ran, %d definitions\n'):format(
        file,
        #result_statements,
        #got,
        #definitions
      )
    )
  end
  if #wrong > 0 then
    fail('corpus', 'statuses differ from expected.txt:\n' .. table.concat(wrong, '\n'))
  end
end

client:stop()
if not wait(function()
  return vim.lsp.get_client_by_id(client_id) == nil
end) then
  io.stderr:write('the client did not exit\n')
  os.exit(1)
end
os.exit(0)
