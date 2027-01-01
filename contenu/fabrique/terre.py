"""Fabrique le sol fin de la Terre, à 305 m par point. Prévu pour GitHub (`tuiles-terre.yml`), pas pour un Mac.

    python contenu/fabrique/terre.py <travail> <sortie>

`<travail>/terre-jour.ktui` et `terre-eau.ktui` : tuiles Blue Marble et masque des eaux, à 1 222 et 611 m, publiés avec la version `tuiles-1`.

Couleur du sol : composition annuelle Sentinel-2 d'ESA WorldCover 2021 (CC BY 4.0), lue dans ses aperçus à 297 m. Elle est
accordée à Blue Marble sur des régions de 80 km : un voile ou une saison différente change peu la clarté, et rien ne se voit au
raccord. L'accord se faisait d'abord sur 2,4 km, où Blue Marble mêle déjà la ville, la plage et l'eau : Manaus et les plages du
Nil en disparaissaient (31 décembre 2026). Sans mesure Sentinel-2 (haute mer, Antarctique, glaciers), Blue Marble reste seule et le
niveau à 611 m suffit.

Terre et eau se traitent à part, sinon la mer assombrit la côte et l'inverse. Sentinel-2 dit où passe le rivage, par le proche
infrarouge que l'eau absorbe. L'eau garde la couleur de Blue Marble : vagues, reflets et bords d'image de Sentinel-2 n'y
entrent pas. Cette couleur se lit à 611 m, sur l'eau franche la plus proche : lue à 2,4 km, un lac de moins de 12 km de large n'en avait pas,
et le Léman devenait une tache brune (KR-34, 1er janvier 2027). À regarder après chaque changement : Léman, étang de Berre, Balaton, lac Nasser,
mer Morte, Kivu, Tanganyika, Finlande, Venise, delta du Nil, Manaus.

Un reflet du Soleil sur un lac ressemble à de la terre : loin du rivage, ce qui reste plus bleu que rouge est de l'eau.
"""
import concurrent.futures as cf, functools, io, os, pathlib, re, struct, sys, time, urllib.request
import numpy as np
from PIL import Image

TRAVAIL, SORTIE = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
from tuiles import COTE, FACES, GRAND, MARGE, grille, jpeg, srgb  # noqa: E402

# Le serveur ferme parfois une connexion sans le dire : sans délai, la lecture attendrait toujours.
os.environ.update(GDAL_DISABLE_READDIR_ON_OPEN="EMPTY_DIR", GDAL_HTTP_CONNECTTIMEOUT="20", GDAL_HTTP_TIMEOUT="60",
                  GDAL_HTTP_LOW_SPEED_TIME="20", GDAL_HTTP_LOW_SPEED_LIMIT="1000", GDAL_HTTP_MAX_RETRY="4",
                  GDAL_HTTP_RETRY_DELAY="3", GDAL_CACHEMAX="256", VSI_CACHE="FALSE")
BASE = pathlib.Path(__file__).parents[1] / "terre/jour"
EAU = BASE.parent / "eau"
# Ce que montre un point de Sentinel-2.
RIEN, SOL, MER = 0, 1, 2
SEAU = "https://esa-worldcover-s2.s3.eu-central-1.amazonaws.com"
PPD, NORD, SUD = 375, 84, -60
FORME = ((NORD - SUD) * PPD, 360 * PPD, 3)
FLOU = 8
FORME_LARGE = (FORME[0] // FLOU, FORME[1] // FLOU, 3)


def lineaire(o):
    c = np.asarray(o, np.float32) / 255
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)


def dalles():
    noms, suite = [], ""
    while True:
        u = f"{SEAU}/?list-type=2&prefix=rgbnir/2021/&max-keys=1000" + (f"&start-after={suite}" if suite else "")
        cles = re.findall(r"<Key>([^<]+)</Key>", urllib.request.urlopen(u, timeout=60).read().decode())
        if not cles:
            return noms
        noms += [c for c in cles if c.endswith("_S2RGBNIR.tif")]
        suite = cles[-1]


def prendre(cle):
    """Une dalle d'un degré, moyennée à 297 m, posée à sa place."""
    import rasterio
    from rasterio.enums import Resampling
    ns, lat, ew, lon = re.search(r"_([NS])(\d\d)([EW])(\d\d\d)_S2RGBNIR", cle).groups()
    lat, lon = int(lat) * (1 if ns == "N" else -1), int(lon) * (1 if ew == "E" else -1)
    for essai in range(6):
        try:
            with rasterio.open(f"/vsicurl/{SEAU}/{cle}") as d:
                a = d.read([1, 2, 3, 4], out_shape=(4, PPD, PPD), resampling=Resampling.average).astype(np.float32)
            break
        except Exception as e:  # réseau : on réessaie, puis on échoue pour de bon
            if essai == 5:
                raise RuntimeError(f"{cle} : {e}")
            time.sleep(5 * 2 ** essai)
    y, x = (NORD - lat - 1) * PPD, (lon + 180) * PPD
    genre = np.where(a.min(0) <= 0, RIEN, np.where((a[1] > 1.1 * a[3]) & (a[3] < 1500), MER, SOL)).astype(np.uint8)
    a = np.where(genre == SOL, a[:3], 0)
    np.memmap(TRAVAIL / "s2.u16", np.uint16, "r+", shape=FORME)[y:y + PPD, x:x + PPD] = a.transpose(1, 2, 0)
    np.memmap(TRAVAIL / "genre.u8", np.uint8, "r+", shape=FORME[:2])[y:y + PPD, x:x + PPD] = genre
    return float((genre != RIEN).mean())


def moyenne_locale():
    """Moyenne du sol par blocs de 2,4 km, sans compter l'eau ni les trous."""
    s = np.memmap(TRAVAIL / "s2.u16", np.uint16, "r", shape=FORME)
    o = np.zeros(FORME_LARGE, np.float32)
    for y in range(FORME_LARGE[0]):
        b = np.asarray(s[y * FLOU:(y + 1) * FLOU])
        if b.any():
            b = b.reshape(FLOU, FORME_LARGE[1], FLOU, 3).astype(np.float32)
            n = (b.sum(3) > 0).sum((0, 2))
            o[y] = b.sum((0, 2)) / np.maximum(n, 1)[:, None]
    np.save(TRAVAIL / "s2-large.npy", o)


def accord():
    """Rapport de Blue Marble à Sentinel-2, couleur par couleur, sur des régions de 80 km. Le sol seul compte des deux côtés."""
    from scipy.ndimage import gaussian_filter
    s = np.load(TRAVAIL / "s2-large.npy")
    H, L = FORME_LARGE[:2]
    lat = np.radians(NORD - (np.arange(H) + .5) * FLOU / PPD)
    lon = np.radians((np.arange(L) + .5) * FLOU / PPD - 180)
    b, part = np.zeros((H, L, 3), np.float32), np.zeros((H, L), np.float32)
    lo, la = np.meshgrid(lon, lat)
    v = np.stack([np.cos(la) * np.cos(lo), np.cos(la) * np.sin(lo), np.sin(la)], -1)
    face = np.argmax(np.abs(v), -1) * 2 + (np.take_along_axis(v, np.argmax(np.abs(v), -1)[..., None], -1)[..., 0] < 0)
    for f in range(6):
        ici = face == f
        w = v[ici]
        x, y, z = w.T
        s_, t_, m = [(-z, -y, x), (z, -y, -x), (x, z, y), (x, -z, -y), (x, -y, z), (-x, -y, -z)][f]
        sol, _, _, large = face_de_base(f)
        n = sol.shape[0]
        X, Y = (s_ / m + 1) / 2 * n - .5, (t_ / m + 1) / 2 * n - .5
        b[ici] = bilineaire(sol, X[None], Y[None], False)[0]
        part[ici] = 1 - bilineaire(large, X[None], Y[None], False)[0, :, 0]
    # Ni glace ni bord de mer : une année n'y vaut pas l'autre, et Blue Marble y mêle l'eau.
    poids = ((s.min(-1) > 0) & (part > .9) & (b.max(-1) < .5)).astype(np.float32)
    # Une région de même largeur à toute latitude ferait mieux ; au-delà de 60°, celle-ci s'étire d'est en ouest.
    flou = lambda a: gaussian_filter(a, 16, mode=("nearest", "wrap"))
    n = flou(poids)
    r = np.stack([flou(b[..., k] * poids) / np.maximum(flou(s[..., k] * poids), 1e-3) for k in range(3)], -1)
    # Là où presque rien ne compte, le rapport commun à toute la Terre.
    commun = np.array([(b[..., k] * poids).sum() / (s[..., k] * poids).sum() for k in range(3)], np.float32)
    k = np.clip(n / .05, 0, 1)[..., None]
    r = commun * (np.clip(r / commun, .5, 2) * k + (1 - k))
    print("Sentinel-2 vers Blue Marble, rapport commun", (commun * 1e4).round(3), "extrêmes", (r / commun).min((0, 1)).round(2), (r / commun).max((0, 1)).round(2), flush=True)
    np.save(TRAVAIL / "accord.npy", r.astype(np.float32))


def bilineaire(m, x, y, tour):
    H, L = m.shape[:2]
    y = np.clip(y, 0, H - 1)
    x0, y0 = np.floor(x).astype(np.int64), np.floor(y).astype(np.int64)
    fx, fy = (x - x0)[..., None].astype(np.float32), (y - y0)[..., None].astype(np.float32)
    xa, xb = (x0 % L, (x0 + 1) % L) if tour else (np.clip(x0, 0, L - 1), np.clip(x0 + 1, 0, L - 1))
    yb = np.minimum(y0 + 1, H - 1)
    v = lambda a, b: m[a, b].astype(np.float32)
    return (v(y0, xa) * (1 - fx) + v(y0, xb) * fx) * (1 - fy) + (v(yb, xa) * (1 - fx) + v(yb, xb) * fx) * fy


class Archive:
    """Tuiles déjà publiées, niveaux 4 et 5."""

    def __init__(self, nom):
        self.o = np.memmap(TRAVAIL / nom, np.uint8, "r")
        assert struct.unpack("<5I", self.o[4:24].tobytes()) == (1, COTE, MARGE, 4, 2)

    def octets(self, n, f, y, x):
        rang = (0 if n == 4 else 6 << 8) + (f << 2 * n) + (y << n) + x
        p, t = struct.unpack("<QI", self.o[24 + 12 * rang:36 + 12 * rang].tobytes())
        return self.o[p:p + t].tobytes()


class SeulSol:
    """Un là où Sentinel-2 voit du sol, zéro ailleurs, sans copier la carte."""
    shape = FORME[:2] + (1,)

    def __getitem__(self, ou):
        return (GENRE[ou] == SOL)[..., None]


def preparer():
    global S2, GENRE, ACCORD, ARCHIVE, EAUX
    S2 = np.memmap(TRAVAIL / "s2.u16", np.uint16, "r", shape=FORME)
    GENRE = np.memmap(TRAVAIL / "genre.u8", np.uint8, "r", shape=FORME[:2])
    ACCORD = np.load(TRAVAIL / "accord.npy", mmap_mode="r")
    ARCHIVE, EAUX = Archive("terre-jour.ktui"), Archive("terre-eau.ktui")


@functools.lru_cache(2)
def face_de_base(f):
    """Carte de base séparée : le sol prolongé sous l'eau, l'eau prolongée sous le sol, sur quelques points. Puis la part que l'eau n'a pas
    trouvée, où elle reste un mélange, et la part d'eau alentour."""
    from scipy.ndimage import gaussian_filter, minimum_filter
    c = lineaire(Image.open(BASE / f"{FACES[f]}.jpg").convert("RGB"))
    eau = np.asarray(Image.open(EAU / f"{FACES[f]}.jpg").convert("L"), np.float32) / 255

    def seul(part):
        # Le rivage lui-même est un mélange, et la compression le fait baver : ni lui ni ses voisins ne servent de modèle.
        pur = (minimum_filter(part, 5) > .98).astype(np.float32)
        v, w = c * pur[..., None], pur
        o, reste = c * pur[..., None], 1 - pur
        for s in (1.5, 4, 10):
            p = gaussian_filter(w, s)
            q = np.stack([gaussian_filter(v[..., k], s) for k in range(3)], -1)
            sur = np.minimum(p * 8, 1) * reste
            o += q / np.maximum(p, 1e-6)[..., None] * sur[..., None]
            reste -= sur
        return o + c * reste[..., None], reste[..., None]

    mer, reste = seul(eau)
    return seul(1 - eau)[0], mer, reste, gaussian_filter(eau, 2)[..., None]


def base(f, n, y, x):
    """`face_de_base` sous cette tuile."""
    i = np.arange(-MARGE, COTE + MARGE) + .5
    k = face_de_base(f)[0].shape[0] / (COTE << n)
    X, Y = np.meshgrid((x * COTE + i) * k - .5, (y * COTE + i) * k - .5)
    return [bilineaire(m, X, Y, False) for m in face_de_base(f)]


def fine_blue_marble(f, n, y, x):
    """Tuile à 611 m, ou son quart agrandi. `None` : absente, donc pleine mer."""
    o = ARCHIVE.octets(5, f, y >> (n - 5), x >> (n - 5))
    if not o:
        return None
    m = lineaire(Image.open(io.BytesIO(o)).convert("RGB"))
    if n == 5:
        return m
    i = np.arange(-MARGE, COTE + MARGE) + .5
    X, Y = np.meshgrid(((x & 1) * COTE + i) / 2 + MARGE - .5, ((y & 1) * COTE + i) / 2 + MARGE - .5)
    return bilineaire(m, X, Y, False)


def moyenne(a, r):
    """Moyenne glissante carrée, de rayon r, zéro au dehors."""
    for axe in (0, 1):
        s = np.cumsum(np.pad(a, [(r + 1, r) if k == axe else (0, 0) for k in range(a.ndim)]), axe, dtype=np.float64)
        n = s.shape[axe]
        a = ((np.take(s, range(2 * r + 1, n), axe) - np.take(s, range(n - 2 * r - 1), axe)) / (2 * r + 1)).astype(np.float32)
    return a


# Points à 611 m lus autour d'une tuile : la place de chercher l'eau la plus proche.
ALENTOUR = 40


@functools.lru_cache(4)
def eau_a_611_m(f, y, x):
    """Couleur de l'eau franche la plus proche, autour d'une tuile de niveau 5, la confiance qu'on lui fait, de 0 à 1, et l'eau franche."""
    L = COTE + 2 * ALENTOUR
    c, eau = np.zeros((3 * COTE, 3 * COTE, 3), np.float32), np.zeros((3 * COTE, 3 * COTE), np.float32)
    for j in range(3):
        for i in range(3):
            b, a = y + j - 1, x + i - 1
            if not (0 <= b < 32 and 0 <= a < 32):
                continue
            jour, mer = ARCHIVE.octets(5, f, b, a), EAUX.octets(5, f, b, a)
            if jour and mer:
                ou, dans = np.s_[j * COTE:(j + 1) * COTE, i * COTE:(i + 1) * COTE], np.s_[MARGE:-MARGE, MARGE:-MARGE]
                c[ou] = lineaire(Image.open(io.BytesIO(jour)).convert("RGB"))[dans]
                eau[ou] = np.asarray(Image.open(io.BytesIO(mer)).convert("L"), np.float32)[dans] / 255
    dedans = np.s_[COTE - ALENTOUR:2 * COTE + ALENTOUR, COTE - ALENTOUR:2 * COTE + ALENTOUR]
    c, eau = c[dedans], (eau[dedans] > .98).astype(np.float32)
    # Un point du rivage est un mélange : il ne sert de modèle qu'aux eaux trop étroites pour mieux.
    franche = (moyenne(eau, 1) > .99).astype(np.float32)
    o, reste = c * franche[..., None], 1 - franche
    for w, r, fois in ((franche, 1, 9), (franche, 2, 25), (franche, 5, 121), (eau, 1, 9), (eau, 5, 121), (franche, 14, 841)):
        p = moyenne(w, r)
        sur = np.minimum(p * fois / 2, 1) * reste
        o += moyenne(c * w[..., None], r) / np.maximum(p, 1e-6)[..., None] * sur[..., None]
        reste = reste - sur
    assert o.shape == (L, L, 3)
    return np.concatenate([o / np.maximum(1 - reste, 1e-3)[..., None], 1 - reste[..., None], franche[..., None]], -1)


def eau_proche(f, n, y, x):
    """La même, sur les points d'une tuile."""
    k = 1 << (n - 5)
    i = np.arange(-MARGE, COTE + MARGE) + .5
    X, Y = np.meshgrid(((x % k) * COTE + i) / k + ALENTOUR - .5, ((y % k) * COTE + i) / k + ALENTOUR - .5)
    v = bilineaire(eau_a_611_m(f, y // k, x // k), X, Y, False)
    return v[..., :3], v[..., 3:4], v[..., 4]


def fabriquer(t):
    n, f, y, x = t
    if n == 4:
        return ARCHIVE.octets(4, f, y, x)
    couleur, sol, mer = 0, 0, 0
    proche, sure, franche = eau_proche(f, n, y, x)
    prises = 2 if n == 6 else 3
    for k in range(prises * prises):
        lon, lat = grille(FACES[f], n, y, x, (k % prises + .5) / prises - .5, (k // prises + .5) / prises - .5)
        lat, lon = np.degrees(lat), np.degrees(lon)
        dedans = (lat < NORD - .01) & (lat > SUD + .01)
        if not dedans.any():
            return ARCHIVE.octets(5, f, y, x) if n == 5 else b""
        X, Y = (lon + 180) * PPD - .5, (NORD - lat) * PPD - .5
        genre = GENRE[np.clip(np.rint(Y).astype(int), 0, FORME[0] - 1), np.rint(X).astype(int) % FORME[1]] * dedans
        # Un voisin sans sol vaut zéro : sans cette part, il tirerait la moyenne vers le noir.
        part = bilineaire(SeulSol(), X, Y, True)
        a = bilineaire(S2, X, Y, True) / np.maximum(part, 1e-3)
        genre = np.where((genre == SOL) & (franche > .9) & (a[..., 2] >= a[..., 0]), MER, genre)
        l = bilineaire(ACCORD, (X + .5) / FLOU - .5, (Y + .5) / FLOU - .5, True)
        ici = ((genre == SOL) & (part[..., 0] > .2))[..., None].astype(np.float32)
        couleur = couleur + a * l * ici
        sol = sol + ici
        mer = mer + (genre == MER)[..., None].astype(np.float32)
    if not (sol + mer).any():
        return ARCHIVE.octets(5, f, y, x) if n == 5 else b""
    ancien = fine_blue_marble(f, n, y, x)
    _, b_mer, reste, large = base(f, n, y, x)
    if ancien is None:
        ancien = b_mer
    # Près de la mer et des grands lacs, la couleur lue à 2,4 km est déjà la bonne.
    b_mer = b_mer + (proche - b_mer) * sure * np.clip(reste * 4, 0, 1)
    # Au large, l'eau de Blue Marble telle quelle : le bord des images de Sentinel-2 ne s'y voit pas.
    b_mer = b_mer + (ancien - b_mer) * np.clip((large - .9) / .09, 0, 1)
    sol, mer, couleur = sol / prises ** 2, mer / prises ** 2, couleur / np.maximum(sol, 1)
    # Sans mesure Sentinel-2, la même eau qu'à côté : sinon le bord de ses images dessine des carrés le long des côtes.
    eau = np.clip((large - .4) / .2, 0, 1)
    v = (ancien * (1 - eau) + b_mer * eau) * np.clip(1 - sol - mer, 0, 1) + np.minimum(couleur, .97) * sol + b_mer * mer
    return jpeg(srgb(v), 86)


if __name__ == "__main__":
    SORTIE.mkdir(parents=True, exist_ok=True)
    cles = dalles()
    print(len(cles), "dalles", flush=True)
    assert len(cles) > 15000
    np.memmap(TRAVAIL / "s2.u16", np.uint16, "w+", shape=FORME).flush()
    np.memmap(TRAVAIL / "genre.u8", np.uint8, "w+", shape=FORME[:2]).flush()
    with cf.ProcessPoolExecutor(16) as p:
        for i, plein in enumerate(p.map(prendre, cles, chunksize=4)):
            if i % 500 == 0:
                print("dalle", i, f"{plein:.2f}", flush=True)
    moyenne_locale()
    accord()
    taches = [(n, f, y, x) for n in (4, 5, 6) for f in range(6) for y in range(1 << n) for x in range(1 << n)]
    sortie = SORTIE / "terre-jour.ktui"
    tete = b"KTUI" + struct.pack("<5I", 1, COTE, MARGE, 4, 3)
    place, index = len(tete) + 12 * len(taches), []
    with open(sortie, "wb") as o, cf.ProcessPoolExecutor(initializer=preparer) as p:
        o.seek(place)
        for i, t in enumerate(p.map(fabriquer, taches, chunksize=8)):
            index.append(struct.pack("<QI", place if t else 0, len(t)))
            o.write(t)
            place += len(t)
            if i % 500 == 0:
                print("tuile", i, "/", len(taches), place >> 20, "Mio", flush=True)
        o.seek(0)
        o.write(tete + b"".join(index))
    assert GRAND == 528 and sortie.stat().st_size == place
    print(sortie, place, "octets", flush=True)
