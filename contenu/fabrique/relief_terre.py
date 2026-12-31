"""Fabrique le relief fin de la Terre, à 305 m par point. Prévu pour GitHub (`relief-terre.yml`), pas pour un Mac.

    python contenu/fabrique/relief_terre.py <travail> <sortie>

Source : Copernicus DEM GLO-90, lu dans son dépôt public et moyenné à 297 m. C'est la surface vue d'en haut, arbres et
bâtiments compris, au-dessus du géoïde. Pleine mer : zéro, comme la source le demande, et aucune tuile.

Produced using Copernicus WorldDEM-90 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under
COPERNICUS by the European Union and ESA; all rights reserved.
"""
import concurrent.futures as cf, os, pathlib, re, struct, sys, time, urllib.request
import numpy as np

TRAVAIL, SORTIE = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
from lune import bilineaire, hauteurs  # noqa: E402
from tuiles import COTE, FACES, GRAND, MARGE, grille  # noqa: E402

os.environ.update(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", GDAL_HTTP_CONNECTTIMEOUT="20", GDAL_HTTP_TIMEOUT="60",
                  GDAL_HTTP_LOW_SPEED_TIME="20", GDAL_HTTP_LOW_SPEED_LIMIT="1000", GDAL_HTTP_MAX_RETRY="4",
                  GDAL_HTTP_RETRY_DELAY="3", GDAL_CACHEMAX="256", VSI_CACHE="FALSE")
SEAU = "https://copernicus-dem-90m.s3.eu-central-1.amazonaws.com"
PPD = 375
FORME = (180 * PPD, 360 * PPD)
PREMIER, DERNIER = 3, 6


def prendre(nom):
    import rasterio
    from rasterio.enums import Resampling
    ns, lat, ew, lon = re.search(r"_([NS])(\d\d)_00_([EW])(\d\d\d)_00_", nom).groups()
    lat, lon = int(lat) * (1 if ns == "N" else -1), int(lon) * (1 if ew == "E" else -1)
    for essai in range(6):
        try:
            with rasterio.open(f"/vsicurl/{SEAU}/{nom}/{nom}.tif") as d:
                a = d.read(1, out_shape=(PPD, PPD), resampling=Resampling.average)
            break
        except Exception as e:  # réseau : on réessaie, puis on échoue pour de bon
            if essai == 5:
                raise RuntimeError(f"{nom} : {e}")
            time.sleep(5 * 2 ** essai)
    a = np.nan_to_num(a)
    assert -500 < a.min() and a.max() < 8900, (nom, a.min(), a.max())
    y, x = (90 - lat - 1) * PPD, (lon + 180) * PPD
    # Au tiers de mètre : la moyenne de plusieurs points reste juste au mètre écrit.
    np.memmap(TRAVAIL / "dem.i16", np.int16, "r+", shape=FORME)[y:y + PPD, x:x + PPD] = np.rint(a * 3)
    return float(a.max())


def preparer():
    global DEM
    DEM = np.memmap(TRAVAIL / "dem.i16", np.int16, "r", shape=FORME)


def fabriquer(t):
    n, f, y, x = t
    prises = 2 << min(DERNIER - n, 2)
    somme = 0
    for k in range(prises * prises):
        lon, lat = grille(FACES[f], n, y, x, (k % prises + .5) / prises - .5, (k // prises + .5) / prises - .5)
        X, Y = (np.degrees(lon) + 180) * PPD - .5, (90 - np.degrees(lat)) * PPD - .5
        if k == 0 and not DEM[np.clip(np.rint(Y[::8, ::8]).astype(int), 0, FORME[0] - 1), np.rint(X[::8, ::8]).astype(int) % FORME[1]].any():
            return b""
        somme = somme + bilineaire(DEM, X, Y, True)
    return hauteurs(somme / prises ** 2 / 3)


if __name__ == "__main__":
    SORTIE.mkdir(parents=True, exist_ok=True)
    TRAVAIL.mkdir(parents=True, exist_ok=True)
    noms = urllib.request.urlopen(f"{SEAU}/tileList.txt", timeout=60).read().decode().split()
    print(len(noms), "dalles", flush=True)
    assert len(noms) > 26000
    np.memmap(TRAVAIL / "dem.i16", np.int16, "w+", shape=FORME).flush()
    with cf.ProcessPoolExecutor(16) as p:
        for i, haut in enumerate(p.map(prendre, noms, chunksize=8)):
            if i % 1000 == 0:
                print("dalle", i, noms[i], round(haut), flush=True)
    preparer()
    # Témoin : le mont Blanc et le lac Léman sont où ils doivent être.
    ici = lambda lat, lon, r: DEM[int((90 - lat) * PPD) - r:int((90 - lat) * PPD) + r, int((lon + 180) * PPD) - r:int((lon + 180) * PPD) + r].max() / 3
    print("mont Blanc", ici(45.8326, 6.8652, 6), "lac Léman", ici(46.45, 6.55, 4), flush=True)
    assert 4300 < ici(45.8326, 6.8652, 6) < 4850 and 365 < ici(46.45, 6.55, 4) < 380
    taches = [(n, f, y, x) for n in range(PREMIER, DERNIER + 1) for f in range(6) for y in range(1 << n) for x in range(1 << n)]
    sortie = SORTIE / "terre-relief.ktui"
    tete = b"KTUI" + struct.pack("<5I", 1, COTE, MARGE, PREMIER, DERNIER - PREMIER + 1)
    place, index = len(tete) + 12 * len(taches), []
    with open(sortie, "wb") as o, cf.ProcessPoolExecutor(initializer=preparer) as p:
        o.seek(place)
        for i, t in enumerate(p.map(fabriquer, taches, chunksize=8)):
            index.append(struct.pack("<QI", place if t else 0, len(t)))
            o.write(t)
            place += len(t)
            if i % 1000 == 0:
                print("tuile", i, "/", len(taches), place >> 20, "Mio", flush=True)
        o.seek(0)
        o.write(tete + b"".join(index))
    assert GRAND == 528 and sortie.stat().st_size == place
    print(sortie, place, "octets", flush=True)
