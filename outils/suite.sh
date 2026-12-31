#!/bin/sh
# Le trajet de J03 en suite d'images : la Terre entière, le massif du Mont-Blanc, puis la Lune jusqu'au sol de Tycho. 60 s de jeu.
#   sh outils/suite.sh trajet <fichier>                       écrit le trajet
#   sh outils/suite.sh filmer <kerr-capture> <dossier> [clé=valeur…]
#   sh outils/suite.sh film <dossier> [cadence]               monte vues/ en vues.mp4, si ffmpeg est là
# Un moment noté par le joueur : kerr-capture vue-007-moment.txt <dossier> canaux=non, puis « film ».
# Une suite entière en 960x540 pèse une vingtaine de Go : de=… a=… n'en garde qu'une partie.
set -eu
if [ "${1:-}" = filmer ] && [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "suite d'images" 8 -- sh "$0" "$@"
fi
glisser() { awk -v t="$1" -v d="$2" -v g="$3" 'BEGIN { for (i = 0; i < d * 60; i++) printf "%.4f %s\n", t + i / 60, g }'; }
trajet() {
  {
    echo "titre De la Terre au sol de la Lune"
    echo "0 etape La Terre entière, puis le massif du Mont-Blanc | Aucun saut de lumière ni de forme."
    echo "0 date 2026-10-02T08:30:00Z"
    echo "0 aller kerr:terre"
    echo "2 lieu 6.87 45.923"
    glisser 6 12 "approcher 0.03"
    echo "18 etape À travers les nuages jusqu'au sol | On passe à travers la couche, le sol se précise au-dessous."
    glisser 18 8 "approcher 0.03"
    glisser 24 4 "regard 0 0.0068"
    echo "28 etape Un quart de tour au sol, puis le départ | Horizon droit, montagnes en place."
    glisser 28 4 "regard 0.0068 0"
    glisser 32 4 "regard 0 -0.0068"
    glisser 32 6 "approcher -0.12"
    echo "38 etape Vers la Lune | La Lune grandit sans saut."
    echo "38 date 2027-01-17T01:00:00Z"
    echo "38 aller kerr:lune"
    echo "42 lieu -11.36 -43.31"
    echo "46 etape Descente sur Tycho | Les petits cratères apparaissent sans surgir."
    glisser 46 10 "approcher 0.03"
    glisser 52 4 "regard 0 0.0068"
    echo "56 etape Un regard autour, au sol | Horizon droit, ombres fixes."
    glisser 56 4 "regard 0.0068 0"
    echo "60 quitter"
  } | LC_ALL=C sort -s -n -k 1,1 >"$1"
}
case ${1:-} in
trajet) trajet "$2" ;;
filmer)
  programme=$2
  sortie=$3
  shift 3
  mkdir -p "$sortie"
  trajet "$sortie/trajet.txt"
  exec "$programme" terre-lune "$sortie" parcours="$sortie/trajet.txt" "$@"
  ;;
film)
  if grep -q '^cadence vraie$' "$2/suite.txt"; then
    # Un moment refilmé : chaque image dure ce qu'elle a duré, jusqu'à l'arrivée de la suivante. 705 600 000 flicks par seconde.
    awk -F'\t' 'BEGIN { print "ffconcat version 1.0" } NR > 2 { printf "duration %.9f\n", $3 / 705600000 } NR > 1 { printf "file vues/%06d.png\noption framerate 10000\n", $1 }' \
      "$2/images.tsv" >"$2/vues.ffconcat"
    exec ffmpeg -loglevel error -y -f concat -safe 0 -i "$2/vues.ffconcat" -fps_mode vfr -enc_time_base 1:10000 -c:v libx264 -crf 16 -pix_fmt yuv420p \
      -color_primaries bt709 -color_trc iec61966-2-1 -colorspace bt709 "$2/vues.mp4"
  fi
  exec ffmpeg -loglevel error -y -framerate "${3:-60}" -i "$2/vues/%06d.png" -c:v libx264 -crf 16 -pix_fmt yuv420p \
    -color_primaries bt709 -color_trc iec61966-2-1 -colorspace bt709 "$2/vues.mp4"
  ;;
*)
  echo "usage : suite.sh trajet|filmer|film …" >&2
  exit 2
  ;;
esac
