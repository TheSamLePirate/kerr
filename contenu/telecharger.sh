#!/bin/sh
# Télécharge les tuiles fines de FINES.tsv dans contenu/fin. Facultatif : sans elles, les scènes gardent leurs cartes.
# Reprend un transfert coupé. Un fichier n'est en place qu'une fois son SHA-256 vérifié. Relancer ne refait rien.
#   sh contenu/telecharger.sh [nom…]
set -eu
cd "$(dirname "$0")"
depot=${KERR_TUILES:-https://github.com/TheSamLePirate/kerr/releases/download}
somme() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
mkdir -p fin
echec=0
tab=$(printf '\t')
tail -n +2 FINES.tsv | {
  while IFS="$tab" read -r nom octets attendu _ _ _ _ publication; do
    if [ $# -gt 0 ]; then case " $* " in *" $nom "*) ;; *) continue ;; esac; fi
    if [ -f "fin/$nom" ] && [ "$(somme "fin/$nom")" = "$attendu" ]; then echo "✓ $nom déjà là"; continue; fi
    if [ "$publication" = "à publier" ]; then echo "· $nom : pas encore publié, la scène garde ses cartes"; continue; fi
    echo "↓ $nom, $((octets / 1048576)) Mio"
    if ! curl -fL --retry 3 --progress-bar -C - -o "fin/.$nom.partiel" "$depot/$publication/$nom"; then
      echo "✗ $nom : transfert interrompu, relancer pour reprendre" >&2; echec=1; continue
    fi
    if [ "$(somme "fin/.$nom.partiel")" = "$attendu" ]; then mv "fin/.$nom.partiel" "fin/$nom"; echo "✓ $nom"
    else rm -f "fin/.$nom.partiel"; echo "✗ $nom : contenu altéré, supprimé" >&2; echec=1; fi
  done
  exit $echec
}
