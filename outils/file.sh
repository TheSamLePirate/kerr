#!/bin/sh
# Un dessin à la fois sur les Mac du labo : la commande attend son tour dans la file commune, puis s'exécute.
#   sh outils/file.sh <étiquette> <minutes au plus> [--calm] -- <commande…>
# `--calm` : mesure de vitesse, attend aussi une machine peu chargée. Code 75 si elle ne se calme pas, 124 au-delà du temps.
# Sans l'outil du labo (GitHub, Windows, autre machine), ou déjà dans la file : la commande part tout de suite.
# Compiler avant, hors de la file. Mac mini : `outils/mini.sh`, où les copies passent aussi par la file.
set -eu
etiquette=$1
minutes=$2
shift 2
calme=
if [ "$1" = --calm ]; then calme=--calm; shift; fi
[ "$1" = -- ] || { echo "file.sh : « -- » attendu avant la commande" >&2; exit 2; }
shift
labo=$HOME/.kerr-lab/bin/file-labo
if [ -n "${KERR_LAB_RUN:-}" ] || [ ! -x "$labo" ]; then exec "$@"; fi
exec "$labo" --label "kerr-rust: $etiquette" --max "$minutes" $calme -- "$@"
