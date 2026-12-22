-- The language server of rt in Neovim 0.11.1 or later. Copy this file to `lua/rt.lua` of the configuration of Neovim and
-- write `require('rt')` in its `init.lua`. The server starts only for a file under a folder with an `rt.toml`.
vim.lsp.config('rt', {
  cmd = { 'rt', 'lsp', '--stdio' },
  filetypes = { 'typescript', 'typescriptreact', 'toml' },
  root_markers = { 'rt.toml' },
  workspace_required = true,
})

-- What the lenses of the server run: a command of rt and its arguments, in a terminal in the folder of the project.
vim.lsp.commands['rt.run'] = function(command, context)
  local client = assert(vim.lsp.get_client_by_id(context.client_id))
  vim.cmd.new()
  vim.fn.jobstart(vim.list_extend({ 'rt' }, command.arguments), { cwd = client.root_dir, term = true })
end

vim.lsp.enable('rt')
