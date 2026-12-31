"""Catalogue des réponses déjà reçues par le jeu web : relief et photographies, une ligne par tuile. Lecture seule.

    python contenu/fabrique/cataloguer.py <cache> <sortie.tsv>

Sortie : couche, niveau, colonne, ligne, côté [points, zéro si inconnu], octets, fichier sans extension. La lisent `lieu.py` et
`recolter.py`. Le nom d'une couche commence par son service quand l'adresse ne la nomme pas seule.
"""
import collections, concurrent.futures as cf, json, math, os, re, sys

TOUR = 2 * math.pi * 6378137.0
# Service, et ce qui se lit dans l'adresse : couche, puis niveau et place.
TUILES = [
    ("basemap.nationalmap.gov", re.compile(r"services/(USGSImageryOnly)/MapServer/tile/(?P<z>\d+)/(?P<y>\d+)/(?P<x>\d+)")),
    ("wmts.geo.admin.ch", re.compile(r"/(ch\.swisstopo\.swissimage)/.*/3857/(?P<z>\d+)/(?P<x>\d+)/(?P<y>\d+)\.")),
    ("wmts1.geoportail.lu", re.compile(r"/(ortho_latest)/GLOBAL_WEBMERCATOR_4_V3/(?P<z>\d+)/(?P<x>\d+)/(?P<y>\d+)\.")),
    ("tiles.mapterhorn.com", re.compile(r"()/(?P<z>\d+)/(?P<x>\d+)/(?P<y>\d+)\.")),
    ("3d.geo.admin.ch", re.compile(r"/(ch\.swisstopo\.terrain\.3d)/.*/(?P<z>\d+)/(?P<x>\d+)/(?P<y>\d+)\.terrain")),
    ("acts3.geoportail.lu", re.compile(r"/(ACT2024_LiDAR_Terrain)/(?P<z>\d+)/(?P<x>\d+)/(?P<y>\d+)\.terrain")),
]


def lot(a):
    cache, hote, motif, fichiers = a
    o = []
    for f in fichiers:
        try:
            j = json.load(open(f"{cache}/{hote}/{f}"))
        except (OSError, ValueError):
            continue
        if j.get("status", 200) != 200:
            continue
        u, octets, nom = j.get("url", ""), j.get("bytes") or 0, f[:-5]
        if motif is None:
            m = re.search(r"LAYERS?=([^&]+).*BBOX=([^&]+)&WIDTH=(\d+)", u)
            if m and "EPSG:3857" in u:
                x0, _, x1, y1 = map(float, m[2].split(","))
                z = round(math.log2(TOUR / (x1 - x0)))
                q = TOUR / 2 ** z
                o.append((m[1], z, round((x0 + TOUR / 2) / q), round((TOUR / 2 - y1) / q), m[3], octets, nom))
                continue
            m = re.search(r"LAYER=([^&]+).*TILEMATRIX=(\d+)&TILEROW=(\d+)&TILECOL=(\d+)", u)
            if m:
                o.append((m[1], int(m[2]), int(m[4]), int(m[3]), 256, octets, nom))
        else:
            m = motif.search(u)
            if m:
                o.append((m[1] or hote, int(m["z"]), int(m["x"]), int(m["y"]), 0, octets, nom))
    return o


if __name__ == "__main__":
    cache, sortie = sys.argv[1:3]
    travaux = []
    for hote, motif in [("data.geopf.fr", None), *TUILES]:
        if os.path.isdir(f"{cache}/{hote}"):
            fs = sorted(f for f in os.listdir(f"{cache}/{hote}") if f.endswith(".json"))
            travaux += [(cache, hote, motif, fs[i:i + 2000]) for i in range(0, len(fs), 2000)]
    n = collections.Counter()
    with open(sortie + ".essai", "w") as s, cf.ProcessPoolExecutor(int(os.environ.get("KERR_FILS", 6))) as p:
        for r in p.map(lot, travaux):
            for e in r:
                s.write("\t".join(map(str, e)) + "\n")
                n[e[0]] += 1
    os.replace(sortie + ".essai", sortie)
    for c, v in n.most_common():
        print(v, c)
