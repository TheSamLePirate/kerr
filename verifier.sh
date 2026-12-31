#!/bin/sh
# Contrôles locaux, depuis la racine. S'arrête en échec si l'un d'eux échoue.
# Linux et Windows x64 sont essayés par la CI. `sh verifier.sh tout` ajoute macOS x86-64 et Windows GNU.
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
# Les essais du moteur dessinent : ils attendent leur tour dans la file du labo, une fois construits.
dessiner() {
  cargo test -q --locked -p kerr-rendu --no-run "$@" && sh outils/file.sh "essais du moteur" 5 -- cargo test -q --locked -p kerr-rendu "$@"
}
lancer essais cargo test -q --locked --workspace --exclude kerr-rendu
lancer essais-moteur dessiner
lancer clippy cargo clippy -q --locked --workspace --all-targets --target-dir target/clippy -- -D warnings
# Ce que la CI Linux compile : du code propre à un système s'y voit autrement.
if [ -d "$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu" ]; then
  lancer clippy-linux cargo clippy -q --locked --workspace --all-targets --target x86_64-unknown-linux-gnu --target-dir target/linux -- -D warnings
fi
# Construit à part : `cargo test` remplace le même exécutable pendant qu'il sert.
cargo build -q --locked -p kerr-controle --target-dir target/controle || exit 1
lancer frontieres target/controle/debug/kerr-controle frontieres
lancer file target/controle/debug/kerr-controle file
lancer origines target/controle/debug/kerr-controle origines
if [ "${1:-}" = tout ]; then
  lancer essais-x86_64 cargo test -q --locked --workspace --exclude kerr-rendu --target x86_64-apple-darwin --target-dir target/x86
  lancer moteur-x86_64 dessiner --target x86_64-apple-darwin --target-dir target/x86
  lancer construction-windows cargo build -q --locked --workspace --target x86_64-pc-windows-gnu --target-dir target/win
fi
if [ -d ../black-hole-gpu ]; then
  lancer registre target/controle/debug/kerr-controle verifier --jeu ../black-hole-gpu
else
  echo "– registre contre le jeu gelé : non fait, ../black-hole-gpu absent"
fi
wait
ls "$j"/*.echec >/dev/null 2>&1 && exit 1
echo "Tout est conforme."
