#!/bin/sh
# Flou du sol quand on regarde autour de soi, tuiles servies au rythme du jeu : un tour complet en dix secondes, puis l'arrêt.
#   sh outils/flou.sh <programme kerr-capture> [images par seconde, 30]
# Le nombre à baisser : les niveaux de détail qui manquent encore, en moyenne, là où l'image en veut le plus.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "flou pendant un tour" 4 -- sh "$0" "$@"
fi
programme=$1
rythme=${2:-30}
image=$(mktemp) || exit 1
trap 'rm -f "$image"' EXIT
mesurer() {
  echo "$1"; shift
  "$programme" terre-lune "$image" taille=1920x1080 bornes=non solidaire=oui longitude=6.87 latitude=45.7305 distance=6370000 \
    sol=1.7 haut=93 champ=38 date=2026-10-02T08:30:50Z sans=nuages rythme="$rythme" "$@" | grep -E "tuiles [0-9]+ :|processeur en|film de" | grep -v " 0.00 au pire"
}
mesurer "tour complet en dix secondes" film=$((rythme * 10)) cap=0 fin-cap=360
mesurer "un quart de tour en cinq secondes" film=$((rythme * 5)) cap=0 fin-cap=90
