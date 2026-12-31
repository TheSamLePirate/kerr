#!/bin/sh
# Coût d'une image au sol quand la tête tourne, sans fenêtre : immobile, lentement, puis vite (36° par seconde).
#   sh outils/tour.sh <programme kerr-capture> [maille des nuages]
# Tourner vite découvre du sol : ce qui se prépare à l'arrivée d'une tuile se voit ici, pas sur une image fixe.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "coût d'un tour au sol" 4 -- sh "$0" "$@"
fi
programme=$1
maille=${2:-4}
image=$(mktemp) || exit 1
trap 'rm -f "$image"' EXIT
mesurer() {
  nom=$1; shift
  printf '%s : ' "$nom"
  "$programme" terre-lune "$image" taille=1920x1080 bornes=non solidaire=oui longitude=6.87 latitude=45.7305 distance=6370000 \
    sol=1.7 haut=93 champ=38 date=2026-10-02T08:30:50Z maille-nuages="$maille" film=90 "$@" | grep "film de"
}
mesurer "immobile" cap=20
mesurer "lentement" cap=0 fin-cap=5
mesurer "vite" cap=0 fin-cap=54
mesurer "vite, sans nuages" cap=0 fin-cap=54 sans=nuages
mesurer "immobile, sans nuages" cap=20 sans=nuages
