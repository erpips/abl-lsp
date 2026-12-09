-- Configuration Neovim (0.11+) pour abl-lsp.
-- À placer dans ~/.config/nvim/lsp/abl_lsp.lua (sans les deux dernières
-- sections), ou à charger depuis init.lua tel quel.

-- Les extensions ABL sont associées par défaut à d'autres langages
-- (.p -> pascal, .cls -> tex, .i -> progress/asm…) : on force « abl ».
vim.filetype.add({
  extension = { p = "abl", cls = "abl", i = "abl", w = "abl" },
})

vim.lsp.config("abl_lsp", {
  cmd = { "abl-lsp" }, -- ou un chemin absolu vers le binaire
  filetypes = { "abl" },
  root_markers = { "openedge-project.json", ".propath", ".git" },
  -- Journaux du serveur (stderr) dans :LspLog :
  -- cmd_env = { ABL_LSP_LOG = "debug" },
})

vim.lsp.enable("abl_lsp")
