"""Sentinel-2, un seul passage du satellite par temps clair, à 10 m : ce qui entoure les photos fines d'un lieu, partout sur Terre.

    python contenu/fabrique/sentinel.py <travail> <sud> <ouest> <nord> <est> <AAAA-MM-JJ> [plafond en Mio]

Récolte ce qu'il faut autour d'un lieu dans `<travail>/recolte/sentinel`, tel que servi. `lieu.py` le lit ensuite sans réseau. Un pavé
déjà sur le disque ne se redemande pas. Le programme dit d'abord le poids, et s'arrête s'il passe le plafond.

Une seule date : ni couture entre pays ni changement de saison. Le 26 septembre 2023, un même passage couvre sans nuage le Mont-Blanc et
Toulon. La médiane annuelle d'ESA WorldCover, essayée d'abord, a des trous sur les hauts sommets, en 2020 comme en 2021.

Copernicus Sentinel-2, réflectances au sol. Réutilisation et diffusion libres, avec la mention « Contains modified Copernicus Sentinel
data <année> » : https://sentinels.copernicus.eu/documents/247904/690755/Sentinel_Data_Legal_Notice
Copie par Element 84 dans le dépôt public `sentinel-cogs`. Une dalle de 110 km par bande : pavés de la pleine finesse, puis quatre
aperçus, chacun deux fois plus large. Projection UTM.
"""
import concurrent.futures as cf, functools, json, math, pathlib, struct, sys, time, urllib.error, urllib.request, zlib
import numpy as np

CATALOGUE = "https://earth-search.aws.element84.com/v1/search"
BANDES = ("B04", "B03", "B02")
# Mètres par point de la pleine finesse.
FIN = 10.0
# Niveau d'une carte Web de même finesse que la pleine, sous nos latitudes, et le plus large.
NIVEAU, LARGE = 13, 9
# Kilomètres autour du lieu où chaque niveau sert : `ANNEAU`, dans `lieu.py`, et de quoi fondre au bord.
AUTOUR = {13: 62, 12: 102, 11: 105, 10: 105, 9: 105}


def demander(u, a=None, n=None, corps=None):
    entetes = {"Range": f"bytes={a}-{a + n - 1}"} if n else {"Content-Type": "application/json"}
    for essai in range(5):
        try:
            return urllib.request.urlopen(urllib.request.Request(u, corps, entetes), timeout=60).read()
        except OSError as e:
            if isinstance(e, urllib.error.HTTPError) and e.code in (400, 403, 404):
                raise
            erreur = e
        time.sleep(3 * 2 ** essai)
    raise RuntimeError(f"{u} : {erreur}")


def pages(entete):
    """Côté [points], côté d'un pavé, positions et tailles des pavés de chaque finesse, d'un TIFF ordinaire petit-boutiste."""
    assert entete[:4] == b"II*\0"
    p, o = struct.unpack("<I", entete[4:8])[0], []
    while p:
        n, d = struct.unpack("<H", entete[p:p + 2])[0], {}
        for i in range(n):
            t, _, c, v = struct.unpack("<HHII", entete[p + 2 + 12 * i:p + 14 + 12 * i])
            d[t] = c, v
        # Seize bits, dégonflés après différences : rien d'autre n'est lu ici.
        assert (d[258][1] & 0xffff, d[259][1] & 0xffff, d[317][1] & 0xffff, d[277][1] & 0xffff) == (16, 8, 2, 1)
        lire = lambda t: struct.unpack(f"<{d[t][0]}I", entete[d[t][1]:d[t][1] + 4 * d[t][0]]) if d[t][0] > 1 else (d[t][1],)
        o.append((d[256][1] & 0xffff, d[322][1] & 0xffff, lire(324), lire(325)))
        p = struct.unpack("<I", entete[p + 2 + 12 * n:p + 6 + 12 * n])[0]
    return o


def utm(zone, lon, lat):
    """Abscisse et ordonnée UTM [m] de l'hémisphère nord, sur WGS84. Série de Krüger au troisième ordre : mieux que le centimètre."""
    a, f = 6378137.0, 1 / 298.257223563
    n = f / (2 - f)
    A = a / (1 + n) * (1 + n * n / 4 + n ** 4 / 64)
    al = (n / 2 - 2 * n * n / 3 + 5 * n ** 3 / 16, 13 * n * n / 48 - 3 * n ** 3 / 5, 61 * n ** 3 / 240)
    s, l = np.sin(np.radians(lat)), np.radians(lon - (zone * 6 - 183))
    e = 2 * math.sqrt(n) / (1 + n)
    t = np.sinh(np.arctanh(s) - e * np.arctanh(e * s))
    x, y = np.arctanh(np.sin(l) / np.sqrt(1 + t * t)), np.arctan2(t, np.cos(l))
    E = x + sum(k * np.cos(2 * (j + 1) * y) * np.sinh(2 * (j + 1) * x) for j, k in enumerate(al))
    N = y + sum(k * np.sin(2 * (j + 1) * y) * np.cosh(2 * (j + 1) * x) for j, k in enumerate(al))
    return 500000 + .9996 * A * E, .9996 * A * N


class Sentinel:
    def __init__(self, travail):
        self.ou = pathlib.Path(travail) / "recolte" / "sentinel"
        f = self.ou / "prises.tsv"
        # Dalle, zone UTM, coin nord-ouest [m], adresse.
        self.prises = [(n, int(z), float(x), float(y), u) for n, z, x, y, u in (l.split("\t") for l in f.read_text().splitlines())] if f.exists() else []

    @functools.lru_cache(None)
    def la(self, nom, e, k):
        return all((self.ou / nom / f"{b}-{e}-{k}").exists() for b in BANDES)

    @functools.lru_cache(None)
    def pages(self, nom):
        return pages((self.ou / nom / "B04-entete").read_bytes())

    @functools.lru_cache(24)
    def pave(self, nom, e, k):
        """Un pavé en réflectances. NaN où le satellite n'a rien vu."""
        if not self.la(nom, e, k):
            return None
        c = self.pages(nom)[e][1]
        o = [np.cumsum(np.frombuffer(zlib.decompress((self.ou / nom / f"{b}-{e}-{k}").read_bytes()), "<u2").reshape(c, c), 1, np.uint16) for b in BANDES]
        o = np.stack(o, -1)
        return np.where((o == 0).any(-1, keepdims=True), np.nan, o.astype(np.float32) / 1e4).astype(np.float32)

    def places(self, q, lon, lat, prise, projetes=None):
        """Points de l'image de cette finesse, centres sur les entiers. `projetes` garde les abscisses et ordonnées de chaque zone."""
        _, zone, x, y, _ = prise
        projetes = {} if projetes is None else projetes
        if zone not in projetes:
            projetes[zone] = utm(zone, lon, lat)
        E, N = projetes[zone]
        m = FIN * 2 ** (NIVEAU - q)
        return (E - x) / m - .5, (y - N) / m - .5

    def paves(self, q, X, Y, nom):
        """Les pavés sous une étendue de points : rang et premier point."""
        cote, c, _, _ = self.pages(nom)[NIVEAU - q]
        par = -(-cote // c)
        for j in range(max(0, int(Y.min()) // c), min(par - 1, int(Y.max() + 1) // c) + 1):
            for i in range(max(0, int(X.min()) // c), min(par - 1, int(X.max() + 1) // c) + 1):
                yield j * par + i, j * c, i * c

    def couvre(self, q, lon, lat):
        projetes = {}
        for p in self.prises:
            X, Y = self.places(q, lon, lat, p, projetes)
            if any(self.la(p[0], NIVEAU - q, k) for k, _, _ in self.paves(q, X, Y, p[0])):
                return True
        return False

    def lire(self, q, lon, lat):
        """Lecture bilinéaire. NaN où il n'y a rien."""
        r, projetes = np.full((*lon.shape, 3), np.nan, np.float32), {}
        manque = np.ones(lon.shape, bool)
        for p in self.prises:
            X, Y = self.places(q, lon, lat, p, projetes)
            nom, e = p[0], NIVEAU - q
            cote, c, _, _ = self.pages(nom)[e]
            if X.max() < 0 or Y.max() < 0 or X.min() > cote or Y.min() > cote:
                continue
            x0, y0 = np.floor(X).astype(np.int64), np.floor(Y).astype(np.int64)
            fx, fy = (X - x0)[..., None].astype(np.float32), (Y - y0)[..., None].astype(np.float32)
            gx, gy = int(x0.min()), int(y0.min())
            carte, vu = np.full((int(y0.max()) + 2 - gy, int(x0.max()) + 2 - gx, 3), np.nan, np.float32), False
            for k, y, x in self.paves(q, X, Y, nom):
                t = self.pave(nom, e, k)
                a, b, g, d = max(y, gy), min(y + c, cote, gy + carte.shape[0]), max(x, gx), min(x + c, cote, gx + carte.shape[1])
                if t is not None and a < b and g < d:
                    carte[a - gy:b - gy, g - gx:d - gx] = t[a - y:b - y, g - x:d - x]
                    vu = True
            if vu:
                x0, y0 = x0 - gx, y0 - gy
                v = (carte[y0, x0] * (1 - fx) + carte[y0, x0 + 1] * fx) * (1 - fy) + (carte[y0 + 1, x0] * (1 - fx) + carte[y0 + 1, x0 + 1] * fx) * fy
                r = np.where(manque[..., None], v, r)
                manque = ~np.isfinite(r).all(-1)
                if not manque.any():
                    break
        return r


def prises_du_jour(jour, sud, ouest, nord, est):
    """Les dalles d'un jour au-dessus d'une étendue, la plus pleine d'abord."""
    corps = json.dumps({"collections": ["sentinel-2-l2a"], "bbox": [ouest, sud, est, nord], "datetime": f"{jour}T00:00:00Z/{jour}T23:59:59Z", "limit": 200}).encode()
    o = {}
    for f in json.loads(demander(CATALOGUE, corps=corps))["features"]:
        p, u = f["properties"], f["assets"]["red"]["href"]
        o[p["grid:code"][-5:]] = p["s2:nodata_pixel_percentage"], u[:u.rindex("/")], p["eo:cloud_cover"]
    return sorted((vide, nom, u, nuages) for nom, (vide, u, nuages) in o.items())


if __name__ == "__main__":
    s = Sentinel(sys.argv[1])
    sud, ouest, nord, est = map(float, sys.argv[2:6])
    jour, plafond = sys.argv[6], int(sys.argv[7]) if len(sys.argv) > 7 else 2500
    kx = 111.3 * math.cos(math.radians((sud + nord) / 2))
    etendue = lambda km: (sud - km / 111.2, ouest - km / kx, nord + km / 111.2, est + km / kx)
    pleine = {}
    for vide, nom, u, nuages in prises_du_jour(jour, *etendue(max(AUTOUR.values()))):
        nom = f"{nom}-{jour}"
        pleine[nom] = vide == 0
        (s.ou / nom).mkdir(parents=True, exist_ok=True)
        for b in BANDES:
            f = s.ou / nom / f"{b}-entete"
            if not f.exists():
                f.write_bytes(demander(f"{u}/{b}.tif", 0, 16384))
        if nom not in [p[0] for p in s.prises]:
            e = (s.ou / nom / "B04-entete").read_bytes()
            p, n = struct.unpack("<I", e[4:8])[0], 0
            n = struct.unpack("<H", e[p:p + 2])[0]
            d = {struct.unpack("<H", e[p + 2 + 12 * i:p + 4 + 12 * i])[0]: struct.unpack("<I", e[p + 10 + 12 * i:p + 14 + 12 * i])[0] for i in range(n)}
            x, y = struct.unpack("<2d", e[d[33922] + 24:d[33922] + 40])
            s.prises.append((nom, int(nom[:2]), x, y, u))
        print(nom, "vide %.0f %%, nuages %.2f %%" % (vide, nuages), flush=True)
    (s.ou / "prises.tsv").write_text("".join("%s\t%d\t%.1f\t%.1f\t%s\n" % p for p in s.prises))
    voulus = []
    for q, km in AUTOUR.items():
        a, b, c, d = etendue(km)
        # Tous les points de l'étendue, un par pavé au moins ; chacun va à la première dalle qui le voit.
        pas = FIN * 2 ** (NIVEAU - q) * 256 / 111200
        lon, lat = np.meshgrid(np.arange(b, d + pas, pas), np.arange(a, c + pas, pas))
        lon, lat = lon.ravel(), lat.ravel()
        for p in s.prises:
            if p[0] not in pleine or not len(lon):
                continue
            X, Y = s.places(q, lon, lat, p)
            cote, t, _, _ = s.pages(p[0])[NIVEAU - q]
            # Au bord d'une dalle, la voisine prend la suite un peu plus loin que le dernier point.
            ici = (X > 0) & (Y > 0) & (X < cote - 1) & (Y < cote - 1)
            par = -(-cote // t)
            for k in np.unique((Y[ici] // t).astype(int) * par + (X[ici] // t).astype(int)):
                voulus.append((p, NIVEAU - q, int(k)))
            # Une dalle en partie vide laisse aussi ses points aux autres.
            if pleine[p[0]]:
                lon, lat = lon[~ici], lat[~ici]
    reste = []
    for p, e, k in voulus:
        for b in BANDES:
            f = s.ou / p[0] / f"{b}-{e}-{k}"
            if not f.exists():
                _, _, ou, taille = pages((s.ou / p[0] / f"{b}-entete").read_bytes())[e]
                reste.append((f, f"{p[4]}/{b}.tif", ou[k], taille[k]))
    poids = sum(r[3] for r in reste) >> 20
    print(len(voulus), "pavés utiles,", len(reste), "fichiers à demander,", poids, "Mio", flush=True)
    if poids > plafond:
        sys.exit(f"plus que le plafond de {plafond} Mio : rien n'est demandé")

    def une(r):
        f, u, ou, taille = r
        o = demander(u, ou, taille)
        assert len(o) == taille, f
        essai = f.with_name("." + f.name)
        essai.write_bytes(o)
        essai.rename(f)
        return taille

    with cf.ThreadPoolExecutor(4) as p:
        print(sum(p.map(une, reste)) >> 20, "Mio reçus", flush=True)
