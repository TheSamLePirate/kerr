"""Disponibilité des ressources de l'ancien jeu à la révision gelée. Lecture seule.

    python3 outils/ressources.py ../black-hole-gpu

Vérifie l'empreinte SHA-256 de chaque objet Git LFS présent dans le magasin local.
"""
import collections, hashlib, pathlib, re, subprocess, sys

GEL = "f38338a4e5891f6877e8a7b2fa0b1c4dde2173bf"
jeu = pathlib.Path(sys.argv[1])
git = lambda *a, **k: subprocess.run(["git", "-C", str(jeu), *a], capture_output=True, check=True, **k).stdout

familles = collections.defaultdict(lambda: dict(chemins=0, git=0, lfs=0, sains=0, octets_lfs=0))
petits = []
for l in git("ls-tree", "-r", "-l", "-z", GEL, "assets").decode().split("\0")[:-1]:
    meta, chemin = l.split("\t")
    _, _, objet, taille = meta.split()
    parties = chemin.split("/")
    if len(parties) < 3 or parties[1] == "obc":
        continue
    f = familles[parties[1]]
    f["chemins"] += 1
    f["git"] += int(taille)
    if int(taille) < 180:
        petits.append((objet, chemin, f))

flux, i, fautes = git("cat-file", "--batch", input="".join(o + "\n" for o, _, _ in petits).encode()), 0, []
for _, chemin, f in petits:
    fin = flux.index(b"\n", i)
    n = int(flux[i:fin].split()[2])
    corps, i = flux[fin + 1 : fin + 1 + n], fin + n + 2
    if not corps.startswith(b"version https://git-lfs"):
        continue
    oid = re.search(rb"sha256:(\w+)", corps)[1].decode()
    f["lfs"] += 1
    f["octets_lfs"] += int(re.search(rb"size (\d+)", corps)[1])
    objet = jeu / ".git/lfs/objects" / oid[:2] / oid[2:4] / oid
    if objet.exists() and hashlib.sha256(objet.read_bytes()).hexdigest() == oid:
        f["sains"] += 1
    else:
        fautes.append(chemin)

mio = lambda n: f"{n / 2**20:.1f}"
total = collections.Counter()
print("| Famille | Chemins | Git (Mio) | LFS | LFS intacts | LFS (Mio) |\n|---|---:|---:|---:|---:|---:|")
for nom, f in sorted(familles.items()):
    total.update(f)
    print(f"| {nom} | {f['chemins']} | {mio(f['git'])} | {f['lfs']} | {f['sains']} | {mio(f['octets_lfs'])} |")
print(f"| **Total, {len(familles)}** | {total['chemins']} | {mio(total['git'])} | {total['lfs']} | {total['sains']} | {mio(total['octets_lfs'])} |")
for c in fautes:
    print("✗", c, file=sys.stderr)
sys.exit(bool(fautes))
