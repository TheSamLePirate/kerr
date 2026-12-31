#!/bin/sh
# Le Mac mini du labo : rien n'y tourne hors de la file commune, pas même une copie. Une copie à côté fausse les mesures
# des autres (31 décembre 2026, 30 secondes prises sur un relevé en cours). Seule une lecture d'état se fait hors file.
#   sh outils/mini.sh copier <étiquette> <minutes au plus> <fichiers ou dossiers…>
#   sh outils/mini.sh lancer <étiquette> <minutes au plus> [--calm] -- '<commande, depuis ~/kerr-rust/mesure>'
# Copier d'abord, lancer ensuite : deux prises, pour que `--calm` ne compte pas la copie.
set -eu
hote=kerr-mini
dossier=kerr-rust/mesure
labo=$HOME/.kerr-lab/bin/file-labo
geste=$1 etiquette=$2 minutes=$3
shift 3
case $geste in
lancer)
  calme=
  if [ "$1" = --calm ]; then calme=--calm; shift; fi
  [ "$1" = -- ] || { echo "mini.sh : « -- » attendu avant la commande" >&2; exit 2; }
  shift
  exec "$labo" --host $hote --label "kerr-rust: $etiquette" --max "$minutes" $calme -- "cd ~/$dossier && $*"
  ;;
copier)
  # La prise reste ouverte là-bas pendant que les fichiers partent d'ici.
  marque=/tmp/kerr-rust-copie.$$
  "$labo" --host $hote --label "kerr-rust: copie, $etiquette" --max "$minutes" -- \
    "mkdir -p ~/$dossier; touch $marque.tenu; until [ -e $marque.fini ]; do sleep 0.5; done; rm -f $marque.*" &
  prise=$!
  envoi=
  finir() {
    [ -z "$envoi" ] || kill "$envoi" 2>/dev/null || true
    ssh $hote "touch $marque.fini" || true
  }
  trap 'finir; exit 1' INT TERM HUP
  until ssh $hote "test -e $marque.tenu"; do
    kill -0 $prise 2>/dev/null || { echo "mini.sh : la file n'a pas donné son tour" >&2; exit 1; }
    sleep 3
  done
  rsync -a --delete "$@" "$hote:$dossier/" &
  envoi=$!
  # Prise reprise par la file, temps dépassé : la copie s'arrête avec elle.
  while kill -0 $envoi 2>/dev/null; do
    kill -0 $prise 2>/dev/null || { echo "mini.sh : temps dépassé, copie arrêtée" >&2; finir; exit 124; }
    sleep 1
  done
  code=0
  wait $envoi || code=$?
  envoi=
  finir
  wait $prise || true
  exit $code
  ;;
*) echo "mini.sh : copier ou lancer" >&2; exit 2 ;;
esac
