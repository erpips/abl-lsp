# Récupère tree-sitter-abl au commit audité et régénère src/parser.c avec
# `tree-sitter generate` (équivalent Windows de generate-grammar.sh).
# On n'utilise ni le parser.c committé en amont (minifié et périmé) ni les
# binaires des releases.
#
# Usage (PowerShell, depuis la racine du dépôt) :
#   powershell -ExecutionPolicy Bypass -File scripts\generate-grammar.ps1
$ErrorActionPreference = "Stop"

$Repo = "https://github.com/usagi-coffee/tree-sitter-abl.git"
$Commit = "0caa50726a3006eba419eabc30892d0d7944cd86"
$TsCliVersion = "0.27.2"

$Root = Split-Path -Parent $PSScriptRoot
$Dest = Join-Path $Root "vendor\tree-sitter-abl"

function Require($cmd, $hint) {
    if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) {
        Write-Error "$cmd introuvable. $hint"
    }
}
Require git "Installez Git pour Windows."
Require node "Installez Node.js (requis par tree-sitter generate)."
Require tree-sitter "Installez la CLI : cargo install tree-sitter-cli --version $TsCliVersion --locked"
$version = (& tree-sitter --version) -join " "
if ($version -notmatch [regex]::Escape($TsCliVersion)) {
    Write-Error "tree-sitter $TsCliVersion attendu, trouvé : $version. Lancez : cargo install tree-sitter-cli --version $TsCliVersion --locked --force"
}

if (-not (Test-Path (Join-Path $Dest ".git"))) {
    New-Item -ItemType Directory -Force -Path (Split-Path $Dest) | Out-Null
    git clone --quiet $Repo $Dest
    if ($LASTEXITCODE -ne 0) { Write-Error "git clone a échoué" }
}
git -C $Dest checkout --quiet --force $Commit
if ($LASTEXITCODE -ne 0) { Write-Error "commit $Commit introuvable" }
$head = (git -C $Dest rev-parse HEAD).Trim()
if ($head -ne $Commit) { Write-Error "HEAD = $head, attendu $Commit" }

Push-Location $Dest
try {
    Remove-Item -Force -ErrorAction SilentlyContinue "src\parser.c"
    Write-Host "Génération de src\parser.c (2 à 5 minutes)..."
    tree-sitter generate
    if ($LASTEXITCODE -ne 0) { Write-Error "tree-sitter generate a échoué" }
    $size = (Get-Item "src\parser.c").Length
    Write-Host "OK : src\parser.c = $size octets"
} finally {
    Pop-Location
}
