"""Relief Copernicus GLO-30, à 30 m : ce qui entoure les relevés fins d'un lieu, partout sur Terre.

    python contenu/fabrique/copernicus.py <travail> <sud> <ouest> <nord> <est> [plafond en Mo]

Récolte les dalles d'un degré à 100 km autour d'un lieu, dans `<travail>/recolte/glo30`. `lieu.py` les lit ensuite sans réseau. Une dalle
déjà sur le disque ne se redemande pas. Le programme dit d'abord le poids, et s'arrête s'il passe le plafond.

C'est la surface vue d'en haut, arbres et toits compris, au-dessus du géoïde. Un point par seconde d'arc, posé sur elle.

Produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the
European Union and ESA; all rights reserved. The organisations in charge of the Copernicus programme by law or by delegation do not incur
any liability for any use of the Copernicus WorldDEM-30.
Version libre, GLO-30-F. GLO-30-R et la version à 10 m ne se diffusent pas.
"""
import concurrent.futures as cf, functools, math, pathlib, sys, urllib.error, urllib.request
import numpy as np
from PIL import Image

SEAU = "https://copernicus-dem-30m.s3.amazonaws.com"
# Points par degré, en latitude et, sous 50°, en longitude.
FIN = 3600
# Kilomètres autour d'un lieu.
AUTOUR = 100.0


def nom(lat, lon):
    return f"{'NS'[lat < 0]}{abs(lat):02d}{'EW'[lon < 0]}{abs(lon):03d}"


def adresse(lat, lon):
    n = f"Copernicus_DSM_COG_10_{'NS'[lat < 0]}{abs(lat):02d}_00_{'EW'[lon < 0]}{abs(lon):03d}_00_DEM"
    return f"{SEAU}/{n}/{n}.tif"


class Copernicus:
    def __init__(self, travail):
        self.ou = pathlib.Path(travail) / "recolte" / "glo30"

    @functools.lru_cache(4)
    def dalle(self, lat, lon):
        f = self.ou / f"{nom(lat, lon)}.tif"
        if not f.exists():
            return None
        h = np.asarray(Image.open(f), np.float32)
        # Au-delà de 50°, les dalles ont moins de colonnes : rien d'autre que ceci n'est lu.
        assert h.shape == (FIN, FIN), f
        return h

    def lire(self, lon, lat, metres):
        """Hauteurs en des lieux, à la finesse de `metres` par point : moyenne des points de la source, puis lecture de Catmull et Rom.
        NaN où il n'y a pas de dalle."""
        e = max(1, int(metres / 30.9))
        X, Y = (lon + 180) * FIN, (90 - lat) * FIN
        # De quoi lire deux cases plus loin, calé sur la moyenne.
        x0, y0 = (int(np.floor(q.min() / e) - 2) * e for q in (X, Y))
        l, h = (int(np.ceil((q.max() - o) / e)) + 4 for q, o in ((X, x0), (Y, y0)))
        carte = np.full((h * e, l * e), np.nan, np.float32)
        for la in range(90 - -(-(y0 + h * e) // FIN), 90 - y0 // FIN):
            for lo in range(x0 // FIN - 180, -(-(x0 + l * e) // FIN) - 180):
                d = self.dalle(la, lo)
                if d is None:
                    continue
                y, x = (90 - la - 1) * FIN, (lo + 180) * FIN
                a, b, c, f = max(y, y0), min(y + FIN, y0 + h * e), max(x, x0), min(x + FIN, x0 + l * e)
                if a < b and c < f:
                    carte[a - y0:b - y0, c - x0:f - x0] = d[a - y:b - y, c - x:f - x]
        if e > 1:
            carte = carte.reshape(h, e, l, e).mean((1, 3))
        X, Y = (X - x0 - (e - 1) / 2) / e, (Y - y0 - (e - 1) / 2) / e
        i, j = np.floor(X).astype(int), np.floor(Y).astype(int)
        poids = lambda t: (((2 - t) * t - 1) * t / 2, ((3 * t - 5) * t * t + 2) / 2, ((4 - 3 * t) * t + 1) * t / 2, (t - 1) * t * t / 2)
        px, py = (poids((a - b).astype(np.float32)) for a, b in ((X, i), (Y, j)))
        return sum(py[b] * sum(px[a] * carte[j + b - 1, i + a - 1] for a in range(4)) for b in range(4))


if __name__ == "__main__":
    c = Copernicus(sys.argv[1])
    c.ou.mkdir(parents=True, exist_ok=True)
    sud, ouest, nord, est = map(float, sys.argv[2:6])
    plafond = float(sys.argv[6]) if len(sys.argv) > 6 else 600
    a, o = AUTOUR / 111.2, AUTOUR / 111.3 / math.cos(math.radians((sud + nord) / 2))
    assert nord + a < 50 and sud - a > -50
    voulues = [(la, lo) for la in range(math.floor(sud - a), math.floor(nord + a) + 1) for lo in range(math.floor(ouest - o), math.floor(est + o) + 1)]
    reste, absentes = [], []
    for q in voulues:
        if not (c.ou / f"{nom(*q)}.tif").exists():
            try:
                reste.append((q, int(urllib.request.urlopen(urllib.request.Request(adresse(*q), method="HEAD"), timeout=60).headers["Content-Length"])))
            except urllib.error.HTTPError as e:
                # Pleine mer : la source dit d'y prendre zéro.
                assert e.code == 404, e
                absentes.append(nom(*q))
    poids = sum(t for _, t in reste) / 1e6
    print(len(voulues), "dalles,", len(reste), "à demander,", round(poids), "Mo ; en pleine mer :", absentes, flush=True)
    if poids > plafond:
        sys.exit(f"plus que le plafond de {plafond:.0f} Mo : rien n'est demandé")

    def une(r):
        q, taille = r
        d = urllib.request.urlopen(adresse(*q), timeout=300).read()
        assert len(d) == taille, q
        essai = c.ou / f".{nom(*q)}"
        essai.write_bytes(d)
        essai.rename(c.ou / f"{nom(*q)}.tif")

    with cf.ThreadPoolExecutor(4) as p:
        list(p.map(une, reste))
