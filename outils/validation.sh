#!/bin/sh
# Validation à l'œil : la Terre puis la Lune, chaque effet éteint puis rallumé. 52 s, dans la vraie fenêtre.
#   sh outils/validation.sh <programme kerr> <dossier de sortie> [taille]
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "scène de validation" 3 -- sh "$0" "$@"
fi
programme=$1
sortie=$2
taille=${3:-1920x1080}
mkdir -p "$sortie"
orbiter() { awk -v t="$1" -v d="$2" 'BEGIN { for (i = 0; i < d * 60; i++) printf "%.4f orbite 0.0012 0\n", t + i / 60 }'; }
{
  echo "titre Scène de validation : Terre et Lune, effet par effet"
  echo "0 etape Tout allumé, on glisse au-dessus des Alpes | Nuages en relief, éclairés de côté, ombres au sol, bord bleu, étoiles. Aucun scintillement."
  orbiter 1 8
  echo "10 ecran $sortie/01-terre.png"
  echo "11 etape Sans les ombres des nuages | Le sol sous les nuages s'éclaircit."
  echo "11 effet ombres-nuages non"
  echo "14 ecran $sortie/02-sans-ombres.png"
  echo "15 effet ombres-nuages oui"
  echo "15 etape Nuages plats, l'ancienne technique | Les nuages perdent leur relief."
  echo "15 effet volume 0"
  echo "18 ecran $sortie/03-plats.png"
  echo "19 effet volume 20"
  echo "19 etape Sans atmosphère | Le voile et le bord bleus disparaissent."
  echo "19 effet air non"
  echo "22 ecran $sortie/04-sans-air.png"
  echo "23 effet air oui"
  echo "23 etape Image neutre, sans contraste ni couleur ajoutés | L'image devient plus pâle."
  echo "23 effet neutre oui"
  echo "26 ecran $sortie/05-neutre.png"
  echo "27 effet neutre non"
  echo "27 etape Tout rallumé : comme au début | La même image qu'à la première étape."
  echo "29 bilan terre"
  echo "30 scene validation-lune"
  echo "30 etape Chargement puis Lune, au-dessus de Tycho | Cratères nets, ombres noires, Voie lactée. Le pic central a son ombre."
  echo "36 mesurer"
  orbiter 37 7
  echo "45 ecran $sortie/06-lune.png"
  echo "46 bilan lune"
  echo "46 etape Lune sans ombres portées | Les ombres noires disparaissent, le relief devient plat."
  echo "46 effet ombres-relief non"
  echo "50 ecran $sortie/07-lune-sans-ombres.png"
  echo "52 quitter"
} >"$sortie/parcours.txt"
"$programme" validation-terre taille="$taille" sauvegardes="$sortie/parties" releve="$sortie/images.tsv" parcours="$sortie/parcours.txt" 2>&1 | tee "$sortie/rapport.txt"
