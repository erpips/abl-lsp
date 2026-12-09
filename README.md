# abl-lsp

Serveur LSP (Language Server Protocol) pour OpenEdge ABL, écrit en Rust.
Il analyse le code avec la grammaire tree-sitter
[`usagi-coffee/tree-sitter-abl`](https://github.com/usagi-coffee/tree-sitter-abl)
et se branche sur VS Code comme sur Neovim (même binaire).

## État : jalon 1 (prototype)

| Fonction | État |
|---|---|
| Diagnostics de syntaxe (ERROR / MISSING de tree-sitter) | ✅ |
| Symboles du document (plan : classes, méthodes, procédures, fonctions, variables, temp-tables et champs, buffers, propriétés, événements…) | ✅ |
| Go-to-definition dans un fichier (portées, insensible à la casse, `RUN`, appels de fonctions/méthodes, `table.champ`, buffers) | ✅ |
| Synchronisation incrémentale (reparse tree-sitter incrémental) | ✅ |
| Encodage des positions UTF-16 ou UTF-8 (négocié) | ✅ |
| Préprocesseur : includes `{…}`, `&GLOBAL-DEFINE`, `&IF` | ❌ jalon 2 |
| PROPATH, index de symboles multi-fichiers | ❌ jalon 2-3 |

Limite connue : tant que le préprocesseur n'est pas là, une référence
d'include avec arguments au milieu d'une instruction (`x = {fn getValue}.`,
`{set DataSource h}.`) n'est pas analysable ; ces lignes sont signalées en
**avertissement** et non en erreur.

## Construire

Prérequis : Rust (édition 2024, testé avec 1.97), Node.js (pour
`tree-sitter generate`), un compilateur C.

```sh
# 1. CLI tree-sitter, compilée depuis les sources (pas de binaire précompilé)
cargo install tree-sitter-cli --version 0.27.2 --locked

# 2. Grammaire épinglée au commit audité, parser.c régénéré localement
./scripts/generate-grammar.sh      # ~2-3 min, produit vendor/tree-sitter-abl

# 3. Serveur
cargo build --release              # binaire : target/release/abl-lsp
cargo test
```

### Sous Windows (PowerShell)

Prérequis : [rustup](https://rustup.rs) avec la chaîne MSVC (installe les
Build Tools de Visual Studio, compilateur C compris), Git pour Windows,
Node.js.

```powershell
cargo install tree-sitter-cli --version 0.27.2 --locked
powershell -ExecutionPolicy Bypass -File scripts\generate-grammar.ps1
cargo build --release              # binaire : target\release\abl-lsp.exe
cargo test
```

Sans cette étape, `cargo build` échoue avec « no matching package named
`tree-sitter-abl` found » : le dossier `vendor/` n'est pas versionné.

Le `src/parser.c` généré pèse ~150 Mo : la première compilation du serveur
prend une à deux minutes, les suivantes sont rapides.

### Pourquoi régénérer `parser.c` ?

L'audit de sécurité de la grammaire (commit
`0caa50726a3006eba419eabc30892d0d7944cd86`) n'a rien trouvé de malveillant,
mais le `parser.c` committé en amont est minifié (illisible) et périmé par
rapport à `grammar.js`. On le régénère donc nous-mêmes, et on n'utilise pas
les binaires des releases GitHub.

## Ligne de commande

```sh
abl-lsp                    # serveur LSP sur stdin/stdout
abl-lsp check a.p b.cls    # diagnostics de syntaxe, code 1 s'il y a des erreurs
abl-lsp --version
```

Journaux du serveur sur stderr, niveau réglable par `ABL_LSP_LOG`
(`info` par défaut, `debug`, `trace`).

## Neovim (0.11+)

Voir [`editors/neovim/abl_lsp.lua`](editors/neovim/abl_lsp.lua) :

```lua
vim.filetype.add({ extension = { p = "abl", cls = "abl", i = "abl", w = "abl" } })
vim.lsp.config("abl_lsp", {
  cmd = { "abl-lsp" },
  filetypes = { "abl" },
  root_markers = { "openedge-project.json", ".propath", ".git" },
})
vim.lsp.enable("abl_lsp")
```

## VS Code

Une petite extension cliente se trouve dans [`editors/vscode`](editors/vscode) :

```sh
cd editors/vscode
npm install
npm run compile
npm run package          # produit abl-lsp-client-0.1.0.vsix
code --install-extension abl-lsp-client-0.1.0.vsix
```

Réglage `ablLsp.serverPath` : chemin du binaire si `abl-lsp` n'est pas dans
le PATH. Commande « ABL LSP : redémarrer le serveur ».

Attention : si l'extension « OpenEdge ABL » de Riverside est installée, elle
déclare aussi le langage `abl` et démarre son propre serveur ; désactivez-la
dans l'espace de travail pour essayer abl-lsp seul.

## Organisation du code

```
src/
  main.rs               point d'entrée (serveur stdio, sous-commande check)
  server.rs             implémentation LSP (tower-lsp-server)
  document.rs           texte + arbre tree-sitter + reparse incrémental
  line_index.rs         conversions octets <-> positions LSP (UTF-8/UTF-16)
  analysis/
    diagnostics.rs      erreurs de syntaxe
    symbols.rs          plan du document
    definition.rs       go-to-definition par portées
tests/                  tests sur des fichiers ABL d'exemple
editors/                configurations Neovim et VS Code
scripts/                génération de la grammaire
```

## Essai sur un vrai code

Sur le dépôt public [progress/ADE](https://github.com/progress/ADE)
(4 736 fichiers .p/.cls/.w/.i), l'analyse complète des 1 131 classes prend
environ 1,3 s en mode release. Fichiers sans aucune erreur (avertissements
d'include exclus) : 94 % des `.cls`, 73 % des `.p`, 48 % des `.w`, 68 % des
`.i`. Les erreurs restantes viennent surtout de constructions que la grammaire
ne couvre pas encore (`VAR STATIC PRIVATE`, `APPLY expr TO`, `EXTENT` dans
une signature d'événement…) et des fichiers `.w`/`.i` qui dépendent du
préprocesseur.
