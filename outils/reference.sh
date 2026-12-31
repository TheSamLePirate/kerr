#!/bin/sh
# Mesure de référence de J03 : un trajet fixe de 100 s, en 1 920 × 1 080, bilan par phase.
#   sh outils/reference.sh <programme kerr> <dossier de sortie> [images d'avance, 1 ou 2]
# À lancer sur une machine calme, écran allumé. Ne construit rien. La fenêtre doit rester devant.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "mesure de référence" 5 --calm -- sh "$0" "$@"
fi
programme=$1
sortie=$2
avance=${3:-2}
mkdir -p "$sortie"
# Gestes continus, soixante par seconde : phase, début, durée, geste.
glisser() { awk -v t="$1" -v d="$2" -v g="$3" 'BEGIN { for (i = 0; i < d * 60; i++) printf "%.4f %s\n", t + i / 60, g }'; }
{
  echo "titre Mesure de référence de J03, $avance image(s) d'avance, ne pas toucher à la fenêtre"
  echo "0 etape La Terre entière tourne lentement | Mouvement régulier, sans à-coup. Terre nette, nuages blancs, bord bleu."
  echo "0 date 2026-06-21T11:00:00Z"
  echo "0 aller kerr:terre"
  echo "4 ecran $sortie/debut.png"
  echo "5 mesurer"
  glisser 5 20 "orbite 0.004 0"
  echo "25 bilan terre-entière"
  echo "25 etape On descend vers la Terre, puis on la survole | Le sol se précise sans carré ni trou. Les tuiles arrivent en fondu."
  glisser 25 3 "approcher 0.1"
  glisser 28 17 "orbite 0.004 0.001"
  echo "45 bilan terre-proche"
  echo "45 etape Voyage vers la Lune, puis approche | Trajet continu, sans écran noir. La Lune grandit et ses cratères se précisent."
  echo "45 date 2027-01-17T01:00:00Z"
  echo "45 aller kerr:lune"
  glisser 50 5 "approcher 0.1"
  echo "55 bilan voyage"
  echo "55 etape Survol de la Lune | Cratères nets, ombres noires et fixes sur le sol. Aucun scintillement."
  glisser 55 25 "orbite 0.003 0.0005"
  echo "80 bilan lune-rasante"
  echo "80 etape On regarde la Terre depuis la Lune | La caméra se tourne vers une petite Terre, puis le regard glisse."
  echo "80 viser kerr:terre"
  glisser 84 14 "regard 0.001 0"
  echo "98 bilan terre-depuis-la-lune"
  echo "98.5 ecran $sortie/fin.png"
  echo "100 quitter"
} >"$sortie/parcours.txt"
{
  uname -srm
  sysctl -n machdep.cpu.brand_string hw.memsize 2>/dev/null || true
  uptime
  pmset -g therm 2>/dev/null | tail -3 || true
  "$programme" terre-lune taille=1920x1080 devant=oui avance="$avance" sauvegardes="$sortie/parties" releve="$sortie/images.tsv" parcours="$sortie/parcours.txt"
  uptime
  pmset -g therm 2>/dev/null | tail -3 || true
} 2>&1 | tee "$sortie/rapport.txt"
# Un relevé incomplet ne se lit pas.
if grep -q -e "aucune image montrée" -e "fenêtre cachée" "$sortie/rapport.txt" || [ "$(grep -c "par seconde" "$sortie/rapport.txt")" -lt 5 ]; then
  echo "✗ relevé à jeter : fenêtre cachée ou phase sans image" | tee -a "$sortie/rapport.txt"
  exit 1
fi
