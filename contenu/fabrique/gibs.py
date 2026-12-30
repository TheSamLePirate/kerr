"""Télécharge les tuiles GIBS de la NASA.

    uv run contenu/fabrique/gibs.py <dossier de cache> [niveau] [couches…]

Niveau 5 par défaut : 20 480 × 10 240, 1,96 km par point à l'équateur. Chaque niveau double la finesse. Le 7, à 489 m,
est le niveau natif de Blue Marble : 12 800 tuiles.

Relancer reprend où il s'était arrêté. Couches : Blue Marble Next Generation, Black Marble 2016, masque d'eau MODIS.
"""
import concurrent.futures as cf, pathlib, sys, time, urllib.request

COUCHES = {"jour": ("BlueMarble_NextGeneration", "", "jpeg"), "nuit": ("VIIRS_Black_Marble", "2016-01-01/", "png"),
           "eau": ("MODIS_Water_Mask", "", "png")}
JEUX = {"jour": "500m", "nuit": "500m", "eau": "250m"}
cache = pathlib.Path(sys.argv[1])
niveau = int(sys.argv[2]) if len(sys.argv) > 2 else 5
choix = sys.argv[3:] or list(COUCHES)
lignes = 20 << (niveau - 5)


def prendre(t):
    nom, y, x = t
    couche, date, ext = COUCHES[nom]
    f = cache / nom / f"{y:02}-{x:02}.{ext}"
    if f.exists():
        return True
    u = f"https://gibs.earthdata.nasa.gov/wmts/epsg4326/best/{couche}/default/{date}{JEUX[nom]}/{niveau}/{y}/{x}.{ext}"
    for essai in range(5):
        try:
            with urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "contenu-fabrique"}), timeout=30) as r:
                o = r.read()
            f.with_suffix(".part").write_bytes(o)
            f.with_suffix(".part").rename(f)
            return True
        except Exception as e:
            derniere = e
            time.sleep(1 + essai * 2)
    print("échec", u, derniere, flush=True)
    return False


for n in choix:
    (cache / n).mkdir(parents=True, exist_ok=True)
taches = [(n, y, x) for n in choix for y in range(lignes) for x in range(2 * lignes)]
with cf.ThreadPoolExecutor(12) as p:
    ok = sum(p.map(prendre, taches))
print(ok, "tuiles sur", len(taches))
sys.exit(ok != len(taches))
