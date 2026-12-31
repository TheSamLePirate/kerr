#!/bin/sh
# Coût d'une image au sol quand la tête tourne, sans fenêtre : immobile, lentement, puis vite (36° par seconde).
#   sh outils/tour.sh <programme kerr-capture> [maille des nuages] [surcoût permis en ms, 6 : la mesure échoue au-delà]
# Tourner vite découvre du sol : ce qui se prépare à l'arrivée d'une tuile se voit ici, pas sur une image fixe.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "coût d'un tour au sol" 4 -- sh "$0" "$@"
fi
programme=$1
maille=${2:-4}
permis=${3:-6}
image=$(mktemp) || exit 1
releve=$(mktemp) || exit 1
trap 'rm -f "$image" "$releve"' EXIT
mesurer() {
  nom=$1; shift
  printf '%s : ' "$nom"
  "$programme" terre-lune "$image" taille=1920x1080 bornes=non solidaire=oui longitude=6.87 latitude=45.7305 distance=6370000 \
    sol=1.7 haut=93 champ=38 date=2026-10-02T08:30:50Z maille-nuages="$maille" film=90 "$@" | grep "film de" | tee -a "$releve"
}
mesurer "immobile" cap=20
mesurer "lentement" cap=0 fin-cap=5
mesurer "vite" cap=0 fin-cap=54
mesurer "vite, sans nuages" cap=0 fin-cap=54 sans=nuages
mesurer "immobile, sans nuages" cap=20 sans=nuages
# Médianes, dans l'ordre des cinq mesures.
sed 's/.*images, \([0-9.]*\) ms.*/\1/' "$releve" | awk -v permis="$permis" '
  { m[NR] = $1 }
  END {
    if (NR != 5) { print "mesures incomplètes"; exit 1 }
    printf "surcoût du tour rapide : %.2f ms avec nuages, %.2f sans, %s permis\n", m[3] - m[1], m[4] - m[5], permis
    exit (m[3] - m[1] > permis || m[4] - m[5] > permis)
  }'
