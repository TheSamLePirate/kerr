"""Fabrique la Lune fine : relief à 167 m et couleur à 83 m par point. Prévu pour GitHub (`tuiles-lune.yml`), pas pour un Mac.

    python contenu/fabrique/lune.py <travail> <sortie> relief|couleur

Télécharge lui-même ses sources dans `<travail>`, une à une, et efface les fichiers bruts dès qu'ils sont lus.

Relief : SLDEM2015 à 118 m entre 60° S et 60° N (Barker et al. 2016), LOLA polaire à 60 m au-delà (Smith et al. 2010).
Couleur : teinte et niveau de la carte de base (CGI Moon Kit, 400 m), détail de la mosaïque WAC_EMP à 643 nm, 100 m
(Boyd et al. 2012), médiane de vues ramenées au même éclairage. Le détail est un rapport à la moyenne locale : les tuiles
gardent donc la clarté de la carte de base, et un trou de la mosaïque se voit seulement comme une zone plus douce.

Même archive que `tuiles.py`. Les hauteurs y sont au pas d'un mètre : un octet 2, puis les différences avec la ligne et la
colonne précédentes, i16, plans d'octets séparés, zlib.
"""
import concurrent.futures as cf, pathlib, struct, subprocess, sys, zlib
import numpy as np

TRAVAIL, SORTIE = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
sys.argv = [sys.argv[0], str(TRAVAIL), str(SORTIE), *sys.argv[3:]]
from tuiles import COTE, FACES, GRAND, MARGE, grille, jpeg  # noqa: E402

LOLA = "https://pds-geosciences.wustl.edu/lro/lro-l-lola-3-rdr-v1/lrolol_1xxx/data"
EMP = "https://pds.mcp.nasa.gov/data/store/img/lunar_reconnaissance_orbiter/pds4/lroc/lro-l-lroc-5-rdr/LROLRC_2001/DATA/MDR/WAC_EMP"
KIT = "https://svs.gsfc.nasa.gov/vis/a000000/a004700/a004720/lroc_color_16bit_srgb.tif"
RAYON = 1737400.0
# Les calottes s'arrêtent à 60° pile et leur dernier point touche le vide : on n'y entre que trois points plus loin.
SEUIL = np.pi / 3 + 1.8e-4
# premier et dernier niveau, prises par point au dernier niveau
PLANS = {"relief": (3, 5, 2), "couleur": (3, 6, 1)}


def prendre(url, octets=None):
    f = TRAVAIL / url.rsplit("/", 1)[1]
    subprocess.run(["curl", "-fsSL", "--retry", "8", "--retry-all-errors", "--retry-delay", "60", "-C", "-", "-A", "Mozilla/5.0", "-o", str(f), url], check=True)
    if octets and f.stat().st_size != octets:
        raise SystemExit(f"{f.name} : {f.stat().st_size} octets au lieu de {octets}")
    print("pris", f.name, f.stat().st_size >> 20, "Mio", flush=True)
    return f


def bilineaire(m, x, y, tour):
    """Lecture entre quatre points. `tour` : la carte se referme en longitude."""
    H, L = m.shape[:2]
    y = np.clip(y, 0, H - 1)
    x0, y0 = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
    fx, fy = (x - x0).astype(np.float32), (y - y0).astype(np.float32)
    if m.ndim == 3:
        fx, fy = fx[..., None], fy[..., None]
    xa, xb = (x0 % L, (x0 + 1) % L) if tour else (np.clip(x0, 0, L - 1), np.clip(x0 + 1, 0, L - 1))
    yb = np.minimum(y0 + 1, H - 1)
    v = lambda a, b: m[a, b].astype(np.float32)
    return (v(y0, xa) * (1 - fx) + v(y0, xb) * fx) * (1 - fy) + (v(yb, xa) * (1 - fx) + v(yb, xb) * fx) * fy


class Globe:
    """Bande cylindrique entre −60° et 60°, première colonne à la longitude 0, et deux calottes stéréographiques."""

    def __init__(self, bande, nord, sud, pas):
        self.bande, self.nord, self.sud, self.pas = bande, nord, sud, pas

    def lire(self, lon, lat):
        ppd = self.bande.shape[1] / 360
        sortie = bilineaire(self.bande, np.degrees(lon) % 360 * ppd - .5, (60 - np.degrees(lat)) * ppd - .5, True)
        for carte, signe in ((self.nord, 1), (self.sud, -1)):
            ici = lat * signe > SEUIL
            if ici.any():
                c = (carte.shape[0] - 1) / 2
                rho = 2 * RAYON * np.tan(np.pi / 4 - lat[ici] * signe / 2) / self.pas
                # Longitude 0 en bas au nord, en haut au sud.
                sortie[ici] = bilineaire(carte, c + rho * np.sin(lon[ici]), c + signe * rho * np.cos(lon[ici]), False)
        return sortie

    def raccord(self, tolerance, gain=False):
        """À 60°, la bande et les calottes disent la même chose, sinon une orientation est fausse."""
        # Moyennes sur 4 km le long du parallèle : le grain propre à chaque mesure ne dit rien de l'orientation.
        lon = np.linspace(0, 2 * np.pi, 40000, endpoint=False)
        lisser = lambda v: np.where(v == 0, np.nan, v).reshape(-1, 32).mean(1)
        for signe in (1, -1):
            a = self.lire(lon, np.full_like(lon, signe * (np.pi / 3 - 1e-5)))
            b = self.lire(lon, np.full_like(lon, signe * (SEUIL + 1e-6)))
            a, b = lisser(a), lisser(b)
            bon = np.isfinite(a) & np.isfinite(b)
            # La couleur ne sert que rapportée à sa moyenne locale : un éclairage différent des calottes est sans effet.
            g = np.median(b[bon]) / np.median(a[bon]) if gain else 1
            e, tournee = np.median(np.abs(a * g - b)[bon]), np.median(np.abs(a * g - np.roll(b, len(b) // 4))[bon & np.roll(bon, len(b) // 4)])
            print(f"raccord à {60 * signe}° : écart médian {e:.4g}, {tournee:.4g} si la calotte tournait d'un quart, gain {g:.4f}", flush=True)
            # La couleur varie moins que le relief d'un lieu à l'autre : au sud, une calotte tournée d'un quart ne double que l'écart.
            assert e < tolerance and e < tournee * (.6 if gain else 1 / 3)


def memoire(nom, forme, genre, neuf=False):
    return np.memmap(TRAVAIL / nom, genre, "w+" if neuf else "r", shape=forme)


def sources_relief():
    # Les JPEG 2000 du même dossier ont une longueur de tuile fautive qu'OpenJPEG refuse.
    bande = memoire("bande.i16", (30720, 92160), np.int16, True)
    for lat, y in (("0n_60n", 0), ("60s_0s", 15360)):
        for lon, x in (("000_120", 0), ("120_240", 30720), ("240_360", 61440)):
            f = prendre(f"{LOLA}/sldem2015/tiles/float_img/sldem2015_256_{lat}_{lon}_float.img", 15360 * 30720 * 4)
            v = np.memmap(f, "<f4", "r", shape=(15360, 30720))
            # Kilomètres, rangés au demi-mètre comme les calottes.
            for k in range(0, 15360, 1024):
                b = np.asarray(v[k:k + 1024])
                assert -10 < b.min() < b.max() < 12, (b.min(), b.max())
                bande[y + k:y + k + 1024, x:x + 30720] = np.rint(b * 2000)
            del v
            f.unlink()
    for p in "ns":
        f = prendre(f"{LOLA}/lola_gdr/polar/img/ldem_60{p}_60m.img", 31040 * 31040 * 2)
        f.rename(TRAVAIL / f"calotte-{p}.i16")


def ouvrir_relief():
    c = [memoire(f"calotte-{p}.i16", (31040, 31040), np.int16) for p in "ns"]
    return Globe(memoire("bande.i16", (30720, 92160), np.int16), *c, 60.0)


def reflectance(url, H, L):
    """Flottants après une ligne d'étiquette. Rend des réflectances en 1/65535 ; zéro : pas de mesure."""
    f = prendre(url, (H + 1) * L * 4)
    v = np.memmap(f, "<f4", "r", offset=L * 4, shape=(H, L))
    o = np.zeros((H, L), np.uint16)
    for y in range(0, H, 1024):
        b = np.nan_to_num(np.asarray(v[y:y + 1024]), nan=0, posinf=0, neginf=0)
        o[y:y + 1024] = np.where((b > 1e-3) & (b < 1), b * 65535, 0)
    print(f.name, "réflectance médiane", np.median(o[::50, ::50]) / 65535, "trous", float((o[::20, ::20] == 0).mean()), flush=True)
    del v
    f.unlink()
    return o


def moyenne(m, k):
    """Moyenne par blocs de k points, sans compter les trous."""
    H, L = m.shape[0] // k, m.shape[1] // k
    o = np.zeros((H, L), np.float32)
    for y in range(H):
        b = m[y * k:(y + 1) * k, :L * k].reshape(k, L, k).astype(np.float32)
        n = (b > 0).sum((0, 2))
        o[y] = b.sum((0, 2)) / np.maximum(n, 1)
    return o


def sources_couleur():
    bande = memoire("bande.u16", (36480, 109440), np.uint16, True)
    for lat, y in (("N", 0), ("S", 18240)):
        for i, lon in enumerate(("0450", "1350", "2250", "3150")):
            bande[y:y + 18240, i * 27360:(i + 1) * 27360] = reflectance(f"{EMP}/WAC_EMP_643NM_E300{lat}{lon}_304P.IMG", 18240, 27360)
    np.save(TRAVAIL / "bande-large.npy", moyenne(bande, 8))
    for p in "NS":
        o = reflectance(f"{EMP}/WAC_EMP_643NM_P900{p}0000_304P.IMG", 18669, 18669)
        memoire(f"calotte-{p}.u16", o.shape, np.uint16, True)[:] = o
        np.save(TRAVAIL / f"calotte-large-{p}.npy", moyenne(o, 9)[:2074, :2074])
    import tifffile
    f = prendre(KIT)
    k = memoire("kit.rgb", (13680, 27360, 3), np.uint16, True)
    k[:] = tifffile.imread(f)
    f.unlink()
    np.save(TRAVAIL / "kit-large.npy", k.reshape(6840, 2, 13680, 2, 3).mean((1, 3), dtype=np.float32))


class Couleur:
    def __init__(self):
        fines = [memoire(f"calotte-{p}.u16", (18669, 18669), np.uint16) for p in "NS"]
        larges = [np.load(TRAVAIL / f"calotte-large-{p}.npy", mmap_mode="r") for p in "NS"]
        self.fin = Globe(memoire("bande.u16", (36480, 109440), np.uint16), *fines, 99.747863237334)
        self.large = Globe(np.load(TRAVAIL / "bande-large.npy", mmap_mode="r"), *larges, 9 * 99.747863237334)
        self.kit = memoire("kit.rgb", (13680, 27360, 3), np.uint16)
        self.kit_large = np.load(TRAVAIL / "kit-large.npy", mmap_mode="r")

    def lire(self, lon, lat):
        def base(m):
            H, L = m.shape[:2]
            # Même courbe que la carte de base : `images.py`.
            return (bilineaire(m, (np.degrees(lon) / 360 + .5) * L - .5, (.5 - np.degrees(lat) / 180) * H - .5, True) / 65535) ** 1.4
        f, l = self.fin.lire(lon, lat), self.large.lire(lon, lat)
        # La carte de base suit une loi de puissance de la réflectance : le détail entre par le même rapport, borné.
        rapport = np.clip(f / np.maximum(l, 1), .35, 3)
        sur = ((f > 0) & (l > 0)).astype(np.float32)[..., None]
        return base(self.kit) * (1 - sur) + base(self.kit_large) * rapport[..., None] * sur


source = None


def preparer(carte):
    global source
    source = ouvrir_relief() if carte == "relief" else Couleur()


def moyenner(t, prises):
    face, n, ligne, colonne = t
    somme = 0
    for k in range(prises * prises):
        lon, lat = grille(face, n, ligne, colonne, (k % prises + .5) / prises - .5, (k // prises + .5) / prises - .5)
        somme = somme + source.lire(lon, lat)
    return somme / prises ** 2


def hauteurs(h):
    q = np.rint(h).astype(np.int16)
    d = np.diff(np.diff(q, axis=1, prepend=np.int16(0)), axis=0, prepend=np.int16(0)).astype("<i2").tobytes()
    o = np.frombuffer(d, np.uint8).reshape(-1, 2)
    return b"\x02" + zlib.compress(o[:, 0].tobytes() + o[:, 1].tobytes(), 9)


def fabriquer(t):
    carte, n, face, ligne, colonne = t
    dernier, prises = PLANS[carte][1:]
    v = moyenner((face, n, ligne, colonne), prises << min(dernier - n, 2))
    if carte == "relief":
        return hauteurs(v * .5)
    return jpeg((np.clip(v, 0, 1) * 255 + .5).astype(np.uint8), 88, subsampling=2)


if __name__ == "__main__":
    carte = sys.argv[3]
    TRAVAIL.mkdir(parents=True, exist_ok=True)
    SORTIE.mkdir(parents=True, exist_ok=True)
    (sources_relief if carte == "relief" else sources_couleur)()
    preparer(carte)
    (source.raccord(100) if carte == "relief" else source.fin.raccord(65535 * .02, True))
    a, b, _ = PLANS[carte]
    taches = [(carte, n, f, y, x) for n in range(a, b + 1) for f in FACES for y in range(1 << n) for x in range(1 << n)]
    f = SORTIE / f"lune-{carte}.ktui"
    tete = b"KTUI" + struct.pack("<5I", 1, COTE, MARGE, a, b - a + 1)
    place, index = len(tete) + 12 * len(taches), []
    with open(f, "wb") as o, cf.ProcessPoolExecutor(initializer=preparer, initargs=(carte,)) as p:
        o.seek(place)
        for i, t in enumerate(p.map(fabriquer, taches, chunksize=8)):
            index.append(struct.pack("<QI", place, len(t)))
            o.write(t)
            place += len(t)
            if i % 500 == 0:
                print(carte, i, "/", len(taches), place >> 20, "Mio", flush=True)
        o.seek(0)
        o.write(tete + b"".join(index))
    assert GRAND == 528 and f.stat().st_size == place
    print(f, len(taches), "tuiles,", place, "octets", flush=True)
