#!/bin/sh
# Preuve d'autonomie d'une scène sur Mac (J03) : paquet neuf, lancé réseau coupé et sans accès au dépôt.
#   sh outils/autonomie.sh [scène,scène…] [changements de scène] [finesse]
# La première est celle du parcours. Une seconde aux contenus différents fait voir ce qu'une scène laisserait à l'autre.
# Ouvre une vraie fenêtre pendant quelques minutes.
set -eu
cd "$(dirname "$0")/.."
depot=$PWD
scenes=${1:-terre-lune,lune-seule}
scene=${scenes%%,*}
tours=${2:-100}
finesse=${3:-basse}
t=$(cd "$(mktemp -d)" && pwd -P)
trap 'rm -rf "$t"' EXIT
echec=0
dire() { if [ "$1" = 0 ]; then echo "✓ $2"; else echo "✗ $2"; echec=1; fi; }

cargo build -q --release --locked -p kerr
cargo build -q --locked -p kerr-controle
# Une fois construit, attendre son tour pour ouvrir la fenêtre. Le script reprend alors du début.
if [ -z "${KERR_LAB_RUN:-}" ] && [ -x "$HOME/.kerr-lab/bin/file-labo" ]; then
  rm -rf "$t"
  exec sh "$depot/outils/file.sh" "autonomie" 20 -- sh "$depot/outils/autonomie.sh" "$@"
fi
cargo run -q --locked -p kerr-controle -- paquet "$scenes" target/release/kerr "$t/paquet"

# 1. Le programme : bibliothèques du système seulement, aucun appel de réseau.
echo "— programme"
otool -L "$t/paquet/kerr" | tail -n +2 | awk '{print "  " $1}'
hors=$(otool -L "$t/paquet/kerr" | tail -n +2 | awk '{print $1}' | grep -vc -e '^/usr/lib/' -e '^/System/Library/' || true)
dire "$hors" "bibliothèques du système seulement"
reseau=$(nm -u "$t/paquet/kerr" | grep -E '_(socket|connect|getaddrinfo|send|sendto|recvfrom|bind|listen)$' | tr -d ' ' | tr '\n' ' ' || true)
[ -z "$reseau" ] && dire 0 "aucune fonction de réseau importée" || dire 1 "réseau importé : $reseau"

# 2. Le parcours de J03, puis les changements de scène, dans un bac à sable qui interdit réseau et dépôt.
cat >"$t/bac.sb" <<FIN
(version 1)
(allow default)
(deny network*)
(deny file-read* file-write* (subpath "$depot"))
FIN
cat >"$t/parcours.txt" <<FIN
titre Autonomie de la scène, sans réseau ni dépôt
duree $((32 + tours * 4))
0 etape Changement de date, 12 août 2026 | Une tache sombre sur la Terre : l'ombre de l'éclipse.
0.5 date 2026-08-12T17:46:00Z
4 etape Voyage vers la Lune | La Lune approche sans écran noir.
4 aller kerr:lune
8 etape Regard vers la Terre, depuis la Lune | La caméra se tourne vers la Terre.
8 viser kerr:terre
11 sauver
11.5 etape Retour vers la Terre, puis voyage vers le Soleil | Le Soleil finit en disque net, pas en écran blanc.
11.5 aller kerr:terre
14 aller kerr:soleil
18 etape Réouverture de la sauvegarde | On revient d'un coup à la Terre vue de la Lune.
18 ouvrir
21 photo $t/retour.png
22 etape Perte du GPU, provoquée | L'image disparaît un instant, la scène se recharge seule et revient.
22 perdre
23 etape Changements de scène répétés | La scène se recharge sans arrêt. Un changement sur quatre coupe le chargement. C'est normal que l'image saute.
23 endurance $tours
24 note fin
25 quitter
FIN
mkdir "$t/parties"
(
  cd "$t"
  exec nice -n 5 sandbox-exec -f "$t/bac.sb" "$t/paquet/kerr" "$scene" finesse="$finesse" taille=1280x720 sauvegardes="$t/parties" parcours="$t/parcours.txt"
) >"$t/sortie.txt" 2>&1 &
pid=$!
sleep 8
echo "— fichiers ouverts"
lsof -p $pid -Fn 2>/dev/null | sed -n 's/^n//p' | sort -u >"$t/ouverts.txt" || true
grep -E '^/' "$t/ouverts.txt" | grep -v -e '^/System/' -e '^/usr/' -e '^/dev/' -e '^/Library/' -e '^/private/var/' -e '^/$' | sed 's/^/  /' || true
grep -q "^$depot" "$t/ouverts.txt" && dire 1 "un fichier du dépôt est ouvert" || dire 0 "aucun fichier du dépôt"
ports=$(lsof -a -i -p $pid 2>/dev/null | wc -l | tr -d ' ')
dire "$ports" "aucune connexion"
# La mémoire se juge pendant les changements de scène, pas depuis le lancement.
while kill -0 $pid 2>/dev/null && ! grep -q "Changements de scène répétés" "$t/sortie.txt"; do sleep 1; done
sleep 5
: >"$t/memoire.txt"
while kill -0 $pid 2>/dev/null; do
  footprint -p $pid 2>/dev/null | sed -n 's/.*Footprint: \([0-9]*\) \([KMG]B\).*/\1 \2/p' >>"$t/memoire.txt" || true
  sleep 3
done
code=0; wait $pid || code=$?
sed 's/^/  /' "$t/sortie.txt"
dire $code "parcours, sauvegarde rouverte à l'identique et $tours changements de scène"
grep -q "reprise après perte du GPU : scène revenue" "$t/sortie.txt" && dire 0 "reprise après perte du GPU" || dire 1 "pas de reprise après perte du GPU"
grep -q " 0 tâches abandonnées" "$t/sortie.txt" && dire 0 "aucune tâche orpheline" || dire 1 "tâches orphelines"
[ -s "$t/retour.png" ] && [ -s "$t/parties/partie.kerr" ] && dire 0 "partie écrite et image rendue" || dire 1 "partie ou image absente"

# 3. Mémoire du processus, réserve de l'allocateur comprise : la seconde moitié ne dépasse pas la première.
awk '{m = $1 * ($2 == "GB" ? 1024 : $2 == "KB" ? 1/1024 : 1); v[NR] = m}
  END { h = int(NR / 2); for (i = 1; i <= h; i++) if (v[i] > a) a = v[i]; for (i = h + 1; i <= NR; i++) if (v[i] > b) b = v[i]
    printf "  mémoire du processus pendant les changements : pic %d Mio dans la première moitié, %d dans la seconde, %d relevés [", a, b, NR; for (i = 1; i <= NR; i++) printf " %d", v[i]; print " ]"; exit !(NR > 8 && b <= a * 1.05) }' "$t/memoire.txt" \
  && dire 0 "mémoire stable" || dire 1 "mémoire croissante ou trop peu de relevés"

# 4. Après la fermeture : plus aucun processus, rien d'écrit hors du dossier de sauvegarde.
reste=$(pgrep -f "$t/paquet/kerr" | wc -l | tr -d ' ')
dire "$reste" "aucun processus après la fermeture, donc aucune consommation"
ecrits=$(find "$t/paquet" -newer "$t/parcours.txt" -type f | wc -l | tr -d ' ')
dire "$ecrits" "paquet intact"
if [ $echec = 0 ]; then echo "Scène autonome."; else exit 1; fi
