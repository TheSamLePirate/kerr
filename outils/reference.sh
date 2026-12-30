#!/bin/sh
# Mesure de référence de J03 : un trajet fixe de 100 s, en 1 920 × 1 080, bilan par phase.
#   sh outils/reference.sh <programme kerr> <dossier de sortie>
# À lancer sur une machine calme, écran allumé. Ne construit rien. La fenêtre doit rester devant.
set -eu
programme=$1
sortie=$2
mkdir -p "$sortie"
# Gestes continus, soixante par seconde : phase, début, durée, geste.
glisser() { awk -v t="$1" -v d="$2" -v g="$3" 'BEGIN { for (i = 0; i < d * 60; i++) printf "%.4f %s\n", t + i / 60, g }'; }
{
  echo "0 date 2026-06-21T11:00:00Z"
  echo "0 aller kerr:terre"
  echo "5 mesurer"
  glisser 5 20 "orbite 0.004 0"
  echo "25 bilan terre-entière"
  glisser 25 3 "approcher 0.1"
  glisser 28 17 "orbite 0.004 0.001"
  echo "45 bilan terre-proche"
  echo "45 date 2027-01-17T01:00:00Z"
  echo "45 aller kerr:lune"
  glisser 50 5 "approcher 0.1"
  echo "55 bilan voyage"
  glisser 55 25 "orbite 0.003 0.0005"
  echo "80 bilan lune-rasante"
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
  "$programme" terre-lune taille=1920x1080 sauvegardes="$sortie/parties" releve="$sortie/images.tsv" parcours="$sortie/parcours.txt"
  uptime
  pmset -g therm 2>/dev/null | tail -3 || true
} 2>&1 | tee "$sortie/rapport.txt"
