#!/bin/sh
# L'outil vidéo jugé sur le vrai moteur : même suite deux fois, partie intacte, défauts mis exprès retrouvés, rien sur le trajet sain.
#   sh outils/preuves-suite.sh <kerr-capture> <kerr-examen> <dossier vide>
# Trois minutes sur M1 Max, 3 Go effacés au fur et à mesure.
set -eu
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  exec sh "$(dirname "$0")/file.sh" "preuves de l'outil vidéo" 8 -- sh "$0" "$@"
fi
programme=$1
examen=$2
t=$3
ici=$(dirname "$0")
mkdir -p "$t"
etat=0
dire() { if [ "$1" = 0 ]; then echo "✓ $2"; else echo "✗ $2"; etat=1; fi; }
filmer() {
  nom=$1
  shift
  sh "$ici/suite.sh" filmer "$programme" "$t/$nom" taille=640x360 definition=1 vues=non "$@" >"$t/$nom.log" 2>&1 || { cat "$t/$nom.log"; exit 1; }
}
partie() { sed -n 's/^partie //p' "$t/$1/suite.txt"; }
# Un constat de ce genre, à cette image à deux près.
trouve() {
  sed -n "s/^$2 : image \([0-9]*\).*/\1/p" "$t/$1/examen/constats.txt" | awk -v n="$3" '{ if ($1 >= n - 2 && $1 <= n + 12) vu = 1 } END { exit !vu }'
}

# Au-dessus de Tycho, le Soleil bas.
filmer sain de=50 a=51.5
filmer encore de=50 a=51.5
"$examen" "$t/sain" "$t/encore" >"$t/aa.log" && grep -q "91 identiques au bit près" "$t/aa.log" && code=0 || code=1
dire $code "le même trajet redonne les mêmes images au bit près"
rm -rf "$t/encore"
"$examen" "$t/sain" >"$t/sain.log" && code=0 || { code=1; cat "$t/sain.log"; }
dire $code "rien à dire du trajet sain"

filmer sans canaux=non de=50 a=51.5
[ "$(partie sans)" = "$(partie sain)" ] && code=0 || code=1
dire $code "filmée ou non, la partie finit au même point, au bit près"
filmer avance defaut=partie:20 canaux=non de=50 a=51.5
[ "$(partie avance)" != "$(partie sain)" ] && code=0 || code=1
dire $code "un film qui avance la partie est vu"

filmer bat defaut=scintillement:40:0.01 de=50 a=51.5
"$examen" "$t/bat" >"$t/bat.log" && code=1 || code=0
trouve bat scintillement 40 || code=1
dire $code "un scintillement de 1 % est vu, à son image"
sed -n 's/^✗/   /p' "$t/bat.log"

# Au-dessus du Mont-Blanc, où chaque kilomètre de descente demande des tuiles.
filmer saute defaut=saut:100 nuages=non de=23.5 a=25.5
"$examen" "$t/saute" >"$t/saute.log" && code=1 || code=0
trouve saute "saut de détail" 100 || code=1
dire $code "des tuiles qui surgissent sont vues, à leur image"
sed -n 's/^✗/   /p' "$t/saute.log"
rm -rf "$t"/*/canaux
exit $etat
