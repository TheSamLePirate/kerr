#!/bin/sh
# De l'orbite au sol et retour, dans la vraie fenêtre : un seul trajet, sans coupure, mesuré par altitude. 80 s.
#   sh outils/descente.sh <programme kerr> <dossier de sortie> [longitude latitude] [date] [terre|lune] [taille] [définition]
#   Tycho, sur la Lune : … -11.36 -43.31 2027-01-17T01:00:00Z lune
# Avec les archives du Mont-Blanc (contenu/telecharger.sh), le sol y va jusqu'au mètre. Ailleurs, jusqu'à la carte.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "descente jusqu'au sol" 4 -- sh "$0" "$@"
fi
programme=$1
sortie=$2
longitude=${3:-6.87}
latitude=${4:-45.923}
date=${5:-2026-10-02T08:30:00Z}
astre=${6:-terre}
# La vraie fenêtre d'un MacBook Pro 14 pouces : 3024x1890.
taille=${7:-1920x1080}
# Part du côté de l'image réellement calculée, de 0.5 à 1. Le reste est agrandi. Par défaut, celle du premier lancement.
definition=${8:-0.66}
if [ "$astre" = lune ]; then
  haut="Le relief et ses ombres se précisent. Aucun saut de lumière ni de forme."
  milieu="Les petits cratères apparaissent sans surgir."
  tour="Horizon droit, ombres et cratères en place, aucun trou."
else
  haut="Les nuages prennent du relief. Aucun saut de lumière ni de forme."
  milieu="On passe à travers la couche, le sol se précise au-dessous."
  tour="Horizon droit, montagnes et nuages en place, aucun trou."
fi
mkdir -p "$sortie"
# Gestes continus, soixante par seconde : début, durée, geste.
glisser() { awk -v t="$1" -v d="$2" -v g="$3" 'BEGIN { for (i = 0; i < d * 60; i++) printf "%.4f %s\n", t + i / 60, g }'; }
{
  echo "titre Descente de l'orbite jusqu'au sol, puis retour"
  echo "0 etape On se place au-dessus du lieu | L'astre tourne sans à-coup jusqu'au lieu."
  echo "0 effet definition $definition"
  echo "0 date $date"
  echo "0 aller kerr:$astre"
  echo "5 lieu $longitude $latitude"
  echo "10 mesurer"
  echo "10 etape Descente depuis l'orbite | $haut"
  glisser 10 16 "approcher 0.03"
  echo "26 ecran $sortie/1-cent-km.png"
  echo "27 bilan orbite"
  echo "27 etape Approche du sol | $milieu"
  glisser 27 14 "approcher 0.026"
  echo "41 ecran $sortie/2-sous-les-nuages.png"
  echo "42 bilan nuages"
  echo "42 etape Arrivée au sol, le regard se lève vers l'horizon | On s'arrête à hauteur d'homme, sans traverser le sol."
  glisser 42 10 "approcher 0.06"
  glisser 46 6 "regard 0 0.0068"
  echo "54 ecran $sortie/3-au-sol.png"
  echo "55 bilan arrivée"
  echo "55 etape Un tour sur soi-même, au sol | $tour"
  glisser 55 10 "regard 0.0158 0"
  echo "57.5 ecran $sortie/4a-quart.png"
  echo "60 ecran $sortie/4b-demi.png"
  echo "65 ecran $sortie/4-tour.png"
  echo "66 bilan au-sol"
  echo "66 etape Remontée jusqu'à l'orbite | Le même chemin à l'envers, sans coupure."
  glisser 66 4 "regard 0 -0.0102"
  glisser 66 12 "approcher -0.12"
  echo "79 ecran $sortie/5-retour.png"
  echo "79.5 bilan remontée"
  echo "80 quitter"
} | LC_ALL=C sort -s -n -k 1,1 >"$sortie/parcours.txt"
# Dans un tube, le code de sortie de `tee` cacherait celui du programme.
{
  "$programme" terre-lune taille="$taille" devant=oui sauvegardes="$sortie/parties" releve="$sortie/images.tsv" parcours="$sortie/parcours.txt" && code=0 || code=$?
  echo "code de sortie : $code"
} 2>&1 | tee "$sortie/rapport.txt"
grep -q "^code de sortie : 0$" "$sortie/rapport.txt"
