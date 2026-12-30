#!/bin/sh
# Tous les contrôles, depuis la racine. S'arrête en échec si l'un d'eux échoue.
# Les constructions indépendantes tournent ensemble, chacune dans son répertoire.
set -u
cd "$(dirname "$0")" || exit 1
j=$(mktemp -d) || exit 1
trap 'rm -rf "$j"' EXIT

lancer() {
  nom=$1; shift
  ( if "$@" >"$j/$nom.log" 2>&1; then echo "✓ $nom"; else echo "✗ $nom"; cat "$j/$nom.log"; : >"$j/$nom.echec"; fi ) &
}

lancer format cargo fmt --all --check
lancer essais cargo test -q --locked --workspace
lancer clippy cargo clippy -q --locked --workspace --all-targets --target-dir target/clippy -- -D warnings
lancer frontieres cargo run -q --locked -p kerr-controle -- frontieres
if [ "$(uname -s)" = Darwin ]; then
  lancer essais-x86_64 cargo test -q --locked --workspace --target x86_64-apple-darwin --target-dir target/x86
fi
if command -v x86_64-w64-mingw32-gcc >/dev/null; then
  lancer construction-windows cargo build -q --locked --workspace --target x86_64-pc-windows-gnu --target-dir target/win
else
  echo "– construction-windows : non faite, mingw-w64 absent"
fi
if [ -d ../black-hole-gpu ]; then
  lancer registre cargo run -q --locked -p kerr-controle -- verifier --jeu ../black-hole-gpu
else
  echo "– registre contre le jeu gelé : non fait, ../black-hole-gpu absent"
fi
wait
ls "$j"/*.echec >/dev/null 2>&1 && exit 1
echo "Tout est conforme."
