#!/usr/bin/env bash
# Récupère tree-sitter-abl au commit audité et régénère src/parser.c avec
# `tree-sitter generate`. On n'utilise ni le parser.c committé en amont
# (minifié et périmé) ni les binaires des releases.
set -euo pipefail

REPO=https://github.com/usagi-coffee/tree-sitter-abl.git
COMMIT=0caa50726a3006eba419eabc30892d0d7944cd86
TS_CLI_VERSION=0.27.2

root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/vendor/tree-sitter-abl"

if ! command -v tree-sitter >/dev/null || ! tree-sitter --version | grep -q "$TS_CLI_VERSION"; then
  echo "tree-sitter CLI $TS_CLI_VERSION introuvable. Installation depuis les sources :"
  echo "  cargo install tree-sitter-cli --version $TS_CLI_VERSION --locked"
  exit 1
fi
command -v node >/dev/null || { echo "node est requis par tree-sitter generate"; exit 1; }

if [ ! -d "$dest/.git" ]; then
  git clone --quiet "$REPO" "$dest"
fi
git -C "$dest" fetch --quiet origin "$COMMIT" || true
git -C "$dest" checkout --quiet --force "$COMMIT"
test "$(git -C "$dest" rev-parse HEAD)" = "$COMMIT"

cd "$dest"
rm -f src/parser.c
echo "Génération de src/parser.c (environ 2 à 3 minutes)…"
tree-sitter generate
echo "OK : $(wc -c < src/parser.c) octets, $(wc -l < src/parser.c) lignes"
echo "Vérification facultative : (cd $dest && tree-sitter test)"
