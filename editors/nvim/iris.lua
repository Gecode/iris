-- Iris reader specs in Neovim 0.11 or later: the file type, comments,
-- tree-sitter highlighting when the parser is installed, and the language
-- server `iris lsp`. Source this file from init.lua, or copy it there.

vim.filetype.add({ extension = { iris = 'iris' } })

vim.api.nvim_create_autocmd('FileType', {
  pattern = 'iris',
  callback = function(args)
    vim.bo[args.buf].commentstring = '# %s'
    -- Without the tree-sitter-iris parser this does nothing; see README.md.
    pcall(vim.treesitter.start, args.buf, 'iris')
  end,
})

vim.lsp.config('iris', {
  cmd = { 'iris', 'lsp' },
  filetypes = { 'iris' },
  root_markers = { '.git' },
})
vim.lsp.enable('iris')
