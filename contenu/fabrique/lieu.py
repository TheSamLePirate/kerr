"""Fabrique un lieu fin de la Terre : relief LiDAR et photographies aériennes, du kilomètre au demi-mètre.

    python contenu/fabrique/lieu.py <travail> <sortie> <nom> <sud> <ouest> <nord> <est> [relief] [couleur]

`<travail>/catalogue.tsv`, fait par `cataloguer.py` : les réponses déjà reçues par le jeu web, lues seulement (`KERR_CACHE`). `<travail>/recolte` : ce que `recolter.py` a ajouté. `<travail>/terre-relief.ktui` et `terre-jour.ktui` : la Terre entière à 305 m, pour le fond et la teinte.

Sources, de la meilleure à la plus large :
- IGN LiDAR HD, modèle de terrain, et RGE ALTI ; IGN BD ORTHO. Licence Ouverte 2.0, © IGN.
- swisstopo SWISSIMAGE, source à citer ; Administration du cadastre et de la topographie du Luxembourg, CC0 ; USGS, domaine public.
- Mapterhorn, relevés nationaux des pays voisins. https://mapterhorn.com/attribution
- Copernicus WorldDEM-90, le fond.
Hauteurs normales de chaque pays, non ramenées à un même géoïde : quelques décimètres d'écart d'un pays à l'autre.

Archive `KTUI` 2, petit-boutiste, lue par `crates/contenu/src/tuiles.rs` :

    « KTUI », u32 version, u32 côté utile, u32 marge, u32 premier niveau, u32 niveaux, u32 nombre de tuiles, u32 zéro,
    puis par tuile présente, dans l'ordre des clés : u64 clé, u64 position, u32 taille, u32 zéro ; puis les tuiles.
    clé = niveau << 40 | face << 36 | ligne << 18 | colonne

Seules les tuiles présentes y ont une place : un lieu au demi-mètre ne coûte rien pour le reste du monde.
Hauteurs : octet 3, f32 base [m], f32 pas [m], puis i16 en différences avec la gauche et le dessus, plans d'octets, zlib.
"""
import concurrent.futures as cf, functools, gzip, io, os, pathlib, pickle, struct, sys, zlib
import numpy as np
from PIL import Image

TRAVAIL, SORTIE, NOM = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
SUD, OUEST, NORD, EST = map(float, sys.argv[4:8])
CACHE = pathlib.Path(os.environ.get("KERR_CACHE", pathlib.Path.home() / "kerr-lab/earth-data"))
from tuiles import COTE, FACES, GRAND, MARGE, grille, jpeg, srgb  # noqa: E402

TOUR = 40075016.7
LIDAR, RGE = "IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.WGS84G", "ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES"
MONDE = "tiles.mapterhorn.com"
# Photographies, de la meilleure à la plus large là où deux se croisent.
PHOTOS = ["ch.swisstopo.swissimage", "ortho_latest", "ORTHOIMAGERY.ORTHOPHOTOS", "USGSImageryOnly"]
IGN = "ORTHOIMAGERY.ORTHOPHOTOS"
HOTES = {MONDE: MONDE, "ch.swisstopo.swissimage": "wmts.geo.admin.ch", "ortho_latest": "wmts1.geoportail.lu", "USGSImageryOnly": "basemap.nationalmap.gov"}
# Relief : niveaux 7 à 15, 153 m à 0,6 m. Couleur : un niveau de plus.
NIVEAUX = {"relief": (7, 15), "couleur": (7, 16)}
# Mètres de fondu au bord du lieu.
BORD = 1000.0
# Points de fondu au bord d'un relevé.
FONDU = 24
# Niveau le plus fin de la grille native de chaque relevé de l'IGN : 1,2 m, 60 cm s'il est récolté ; et 4,8 m.
NATIF_MAX = {LIDAR: 17, RGE: 14}


def lire_catalogue():
    c = {}
    for l in open(TRAVAIL / "catalogue.tsv"):
        couche, z, x, y, taille, _, f = l.rstrip("\n").split("\t")
        if couche in (LIDAR, RGE, MONDE, *PHOTOS) and (taille in ("0", "256")):
            c[couche, int(z), int(x), int(y)] = f
    for f in (TRAVAIL / "recolte" / "photo").glob("*/[0-9]*"):
        x, y = f.name.split("-")
        c[IGN, int(f.parent.name), int(x), int(y)] = f
    return c


@functools.lru_cache(700)
def source(couche, z, x, y):
    """Une tuile Web Mercator : hauteurs f32, trous en NaN, ou couleurs linéaires. `None` : absente."""
    f = CATALOGUE.get((couche, z, x, y))
    if f is None:
        return None
    o = f.read_bytes() if isinstance(f, pathlib.Path) else gzip.decompress((CACHE / HOTES.get(couche, "data.geopf.fr") / f"{f}.bin").read_bytes())
    if couche in (LIDAR, RGE):
        h = np.frombuffer(o, "<f4").reshape(256, 256).copy()
        h[(h < -400) | (h > 4900)] = np.nan
        return h
    im = np.asarray(Image.open(io.BytesIO(o)).convert("RGB"))
    if couche == MONDE:
        h = im[..., 0] * 256.0 + im[..., 1] + im[..., 2] / 256.0 - 32768.0
        h[(h == 0) | (h < -400) | (h > 4900)] = np.nan
        return h.astype(np.float32)
    c = im.astype(np.float32) / 255
    # Une photo toute blanche dit qu'il n'y en a pas.
    if im.min() > 250:
        return None
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)


# L'IGN range ses hauteurs sur une grille en degrés, et son service d'images copie le point le plus proche. Lues comme des images,
# elles sautent d'un demi-pas à chaque point : des hachures sur toutes les pentes. Chaque point reçu dit pourtant de quelle case il
# vient. La grille se refait donc exactement, puis se lit en douceur.


@functools.lru_cache(400)
def bloc(couche, w, i, j):
    """256 par 256 points de la grille native, au niveau w. `None` : rien ici."""
    if couche == LIDAR:
        r = recolte(w, i >> 2, j >> 2)
        if r is not None:
            return r[(j & 3) * 256:(j & 3) * 256 + 256, (i & 3) * 256:(i & 3) * 256 + 256]
    # Un niveau de l'image, deux fois plus large en degrés par tuile, tombe juste en longitude et à peine plus fin en latitude.
    d, z = 180 / 256 / 2 ** w, w + 1
    n = 256 << z
    X = i * 256 + np.arange(256)
    lat = np.radians(90 - (j * 256 + np.arange(256) + .5) * d)
    Y = np.floor((.5 - np.arctanh(np.sin(lat)) / (2 * np.pi)) * n).astype(np.int64)
    o, vu = np.full((256, 256), np.nan, np.float32), False
    for ty in np.unique(Y >> 8):
        a = source(couche, z, int(i), int(ty))
        if a is not None:
            ici = (Y >> 8) == ty
            o[ici] = a[Y[ici] & 255][:, X & 255]
            vu = True
    return o if vu else None


@functools.lru_cache(24)
def recolte(w, i, j):
    f = TRAVAIL / "recolte" / "lidar" / str(w) / f"{i}-{j}"
    if not f.exists():
        return None
    c = np.cumsum(np.frombuffer(zlib.decompress(f.read_bytes()), "<i4").reshape(1024, 1024), axis=1, dtype=np.int32)
    return np.where(c == -2 ** 31, np.nan, c * np.float32(.01)).astype(np.float32)


def lire_native(couche, w, lon, lat):
    """Lecture bicubique (Catmull et Rom) de la grille native. NaN là où elle manque."""
    d = 180 / 256 / 2 ** w
    X, Y = (lon + 180) / d - .5, (90 - lat) / d - .5
    x0, y0 = np.floor(X).astype(np.int64), np.floor(Y).astype(np.int64)
    fx, fy = (X - x0).astype(np.float32), (Y - y0).astype(np.float32)
    gx, gy = (x0.min() - 1) >> 8, (y0.min() - 1) >> 8
    carte, vu = np.full((((y0.max() + 2) >> 8) + 1 - gy << 8, ((x0.max() + 2) >> 8) + 1 - gx << 8), np.nan, np.float32), False
    for j in range(carte.shape[0] >> 8):
        for i in range(carte.shape[1] >> 8):
            b = bloc(couche, w, int(gx + i), int(gy + j))
            if b is not None:
                carte[j << 8:(j + 1) << 8, i << 8:(i + 1) << 8] = b
                vu = True
    if not vu:
        return np.full((*X.shape, 1), np.nan, np.float32)
    x0, y0 = x0 - (gx << 8), y0 - (gy << 8)
    poids = lambda f: (((2 - f) * f - 1) * f / 2, ((3 * f - 5) * f * f + 2) / 2, ((4 - 3 * f) * f + 1) * f / 2, (f - 1) * f * f / 2)
    px, py = poids(fx), poids(fy)
    r = np.zeros(X.shape, np.float32)
    for b in range(4):
        ligne = np.zeros(X.shape, np.float32)
        for a in range(4):
            ligne += carte[y0 + b - 1, x0 + a - 1] * px[a]
        r += ligne * py[b]
    return r[..., None]


def lire(couche, z, lon, lat):
    """Lecture bilinéaire d'une couche. NaN là où elle manque."""
    t = 512 if couche == MONDE else 256
    n = 1 << z
    X = (lon / 360 + .5) * n * t - .5
    s = np.sin(np.radians(lat))
    Y = (.5 - np.log((1 + s) / (1 - s)) / (4 * np.pi)) * n * t - .5
    x0, y0 = np.floor(X).astype(np.int64), np.floor(Y).astype(np.int64)
    fx, fy = (X - x0).astype(np.float32), (Y - y0).astype(np.float32)
    canaux = 3 if couche in PHOTOS else 1
    # Le morceau d'image utile s'assemble d'abord : lire dedans ne demande plus aucune recherche.
    gx, gy = int(x0.min()) // t, int(y0.min()) // t
    large, haut = int(x0.max() + 1) // t + 1 - gx, int(y0.max() + 1) // t + 1 - gy
    carte, vu = np.full((haut * t, large * t, canaux), np.nan, np.float32), False
    for j in range(haut):
        for i in range(large):
            a = source(couche, z, (gx + i) % n, gy + j)
            if a is not None:
                carte[j * t:(j + 1) * t, i * t:(i + 1) * t] = a.reshape(t, t, canaux)
                vu = True
    if not vu:
        return np.full((*X.shape, canaux), np.nan, np.float32)
    x0, y0, fx, fy = x0 - gx * t, y0 - gy * t, fx[..., None], fy[..., None]
    return (carte[y0, x0] * (1 - fx) + carte[y0, x0 + 1] * fx) * (1 - fy) + (carte[y0 + 1, x0] * (1 - fx) + carte[y0 + 1, x0 + 1] * fx) * fy


def niveau_source(couche, metres, lat):
    """Niveau de cette couche au moins aussi fin que `metres` par point."""
    if couche in NATIF_MAX:
        return min(int(np.ceil(np.log2(TOUR / 2 / 256 / metres) - .25)), NATIF_MAX[couche])
    t = 512 if couche == MONDE else 256
    return int(np.ceil(np.log2(TOUR * np.cos(np.radians(lat)) / t / metres) - .25))


def moyenne(a, r):
    """Moyenne glissante carrée, de rayon r."""
    for axe in (0, 1):
        s = np.cumsum(np.concatenate([np.zeros_like(np.take(a, [0], axe)), np.pad(a, [(r, r) if k == axe else (0, 0) for k in range(a.ndim)], "edge")], axe), axe)
        n = a.shape[axe]
        a = (np.take(s, np.arange(2 * r + 1, n + 2 * r + 1), axe) - np.take(s, np.arange(0, n), axe)) / (2 * r + 1)
    return a


class Monde:
    """La Terre à 305 m, archive `KTUI` 1."""

    def __init__(self, nom, premier, niveaux):
        self.o = np.memmap(TRAVAIL / nom, np.uint8, "r")
        self.premier, self.dernier = premier, premier + niveaux - 1
        assert struct.unpack("<5I", self.o[4:24].tobytes()) == (1, COTE, MARGE, premier, niveaux)

    def octets(self, n, f, y, x):
        rang = sum(6 << 2 * k for k in range(self.premier, n)) + (f << 2 * n) + (y << n) + x
        p, t = struct.unpack("<QI", self.o[24 + 12 * rang:36 + 12 * rang].tobytes())
        return self.o[p:p + t].tobytes()

    @functools.lru_cache(8)
    def tuile(self, f, y, x, couleur):
        o = self.octets(self.dernier, f, y, x)
        if not o:
            return None
        if couleur:
            c = np.asarray(Image.open(io.BytesIO(o)).convert("RGB"), np.float32) / 255
            return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
        q = np.frombuffer(zlib.decompress(o[1:]), np.uint8)
        d = (q[:GRAND * GRAND].astype(np.uint16) | q[GRAND * GRAND:].astype(np.uint16) << 8).view(np.int16).reshape(GRAND, GRAND)
        return np.cumsum(np.cumsum(d, 1, np.int16), 0, np.int16).astype(np.float32)[..., None]

    def fond(self, n, f, y, x, bord, couleur):
        """Sous une tuile plus fine, élargie de `bord` points."""
        k = n - self.dernier
        m = self.tuile(f, y >> k, x >> k, couleur)
        taille = GRAND + 2 * bord
        if m is None:
            return np.zeros((taille, taille, 3 if couleur else 1), np.float32)
        i = np.arange(-MARGE - bord, COTE + MARGE + bord) + .5
        P = lambda c: np.clip(((c & ((1 << k) - 1)) * COTE + i) / (1 << k) + MARGE - .5, 0, GRAND - 1.001)
        X, Y = P(x), P(y)
        x0, y0 = X.astype(int), Y.astype(int)
        fx, fy = (X - x0)[None, :, None].astype(np.float32), (Y - y0)[:, None, None].astype(np.float32)
        v = lambda a, b: m[np.ix_(a, b)]
        return (v(y0, x0) * (1 - fx) + v(y0, x0 + 1) * fx) * (1 - fy) + (v(y0 + 1, x0) * (1 - fx) + v(y0 + 1, x0 + 1) * fx) * fy


def places(n, f, y, x, bord, sx, sy):
    """Longitudes et latitudes d'une tuile élargie, en degrés."""
    pas = 2.0 / (COTE << n)
    i = np.arange(-MARGE - bord, COTE + MARGE + bord) + .5
    s, t = np.meshgrid((x * COTE + i + sx) * pas - 1, (y * COTE + i + sy) * pas - 1)
    u = np.ones_like(s)
    a, b, c = {"xp": (u, -t, -s), "xm": (-u, -t, s), "yp": (s, u, t), "ym": (s, -u, -t), "zp": (s, -t, u), "zm": (-s, -t, -u)}[FACES[f]]
    return np.degrees(np.arctan2(b, a)), np.degrees(np.arcsin(c / np.sqrt(a * a + b * b + c * c)))


def couvert(carte, n, f, y, x):
    """Vrai si une source à la finesse de cette tuile existe quelque part sous elle."""
    pas = 2.0 / (1 << n)
    s, t = (q.ravel() for q in np.meshgrid((x + np.linspace(0, 1, 5)) * pas - 1, (y + np.linspace(0, 1, 5)) * pas - 1))
    u = np.ones_like(s)
    a, b, c = {"xp": (u, -t, -s), "xm": (-u, -t, s), "yp": (s, u, t), "ym": (s, -u, -t), "zp": (s, -t, u), "zm": (-s, -t, -u)}[FACES[f]]
    lon, lat = np.arctan2(b, a), np.arcsin(c / np.sqrt(a * a + b * b + c * c))
    metres = TOUR / 4 / (COTE << n)
    for couche in PHOTOS if carte == "couleur" else [LIDAR, RGE, MONDE]:
        z = niveau_source(couche, metres, float(np.degrees(lat.mean())))
        if couche in NATIF_MAX:
            for w in (z, z - 1):
                d = 180 / 2 ** w
                if assez_fin(couche, w, metres) and any(bloc(couche, w, int((a + 180) // d), int((90 - b) // d)) is not None for a, b in zip(np.degrees(lon), np.degrees(lat))):
                    return True
            continue
        for q in (z, z - 1):
            X, Y = (lon / 2 / np.pi + .5) * (1 << q), (.5 - np.arctanh(np.sin(lat)) / 2 / np.pi) * (1 << q)
            for j in range(int(Y.min()), int(Y.max()) + 1):
                for i in range(int(X.min()), int(X.max()) + 1):
                    if (couche, q, i, j) in CATALOGUE:
                        return True
    return False


def assez_fin(couche, w, metres):
    """Vrai si ce niveau du relevé apprend quelque chose à une tuile de cette maille. Plus fine que lui, elle ne porterait que des
    points inventés : le programme les interpole aussi bien, sans rien peser."""
    return TOUR / 2 / 256 / 2 ** w < 1.5 * metres


def poser(r, neuf):
    """Pose un relevé sur ce qu'il recouvre, en fondu vers l'intérieur de son bord."""
    vu = np.isfinite(neuf).all(-1)
    if not vu.any():
        return r
    if vu.all():
        return neuf
    p = np.clip(moyenne(vu.astype(np.float32), FONDU) * 2 - 1, 0, 1) * vu
    p = (p * p * (3 - 2 * p))[..., None]
    return r * (1 - p) + np.where(vu[..., None], neuf, 0) * p


def fabriquer(t):
    carte, n, f, y, x = t
    if not couvert(*t):
        return b""
    couleur = carte == "couleur"
    bord = FONDU + 1
    lon, lat = places(n, f, y, x, bord, 0, 0)
    metres = TOUR / 4 / (COTE << n)
    milieu = float(lat[GRAND // 2, GRAND // 2])
    couches = PHOTOS[::-1] if couleur else [MONDE, RGE, LIDAR]
    # Quatre prises par point : le relevé est au moins aussi fin que la tuile, il se moyenne.
    prises = [(-.25, -.25), (.25, -.25), (-.25, .25), (.25, .25)]
    # De la meilleure source à la plus large, jusqu'à tout couvrir : ce qui serait recouvert ne se calcule pas.
    pile, fin, trous = [], False, True
    for couche in reversed(couches):
        z = niveau_source(couche, metres, milieu)
        for q in range(z, max(z - 4, 8), -1):
            natif = couche in NATIF_MAX
            # Plus large que la tuile, la source n'a rien à moyenner.
            une = q != z or (natif and TOUR / 2 / 256 / 2 ** q > 1.5 * metres)
            vus = [(lire_native if natif else lire)(couche, q, *places(n, f, y, x, bord, *p)) for p in ([(0, 0)] if une else prises)]
            neuf = sum(vus) / len(vus)
            vu = np.isfinite(neuf).all(-1)
            if vu.any():
                if couleur:
                    neuf = teinter(neuf, q)
                pile.append(neuf)
                fin |= q >= z - 1 and (not natif or assez_fin(couche, q, metres)) and vu[bord:-bord, bord:-bord].mean() > .02
            trous = not vu.all()
            if not trous:
                break
        if not trous:
            break
    r = (FOND_COULEUR if couleur else FOND_RELIEF).fond(n, f, y, x, bord, couleur) if trous else None
    for neuf in reversed(pile):
        r = neuf if r is None else poser(r, neuf)
    # Le lieu naît de la Terre à 305 m sur son bord : coupé net, il s'y verrait une marche.
    dedans = np.minimum(np.minimum(lat - SUD, NORD - lat) * 111_200, np.minimum(lon - OUEST, EST - lon) * 111_300 * np.cos(np.radians(milieu)))
    p = np.clip(dedans / BORD, 0, 1)[..., None].astype(np.float32)
    if p.min() < 1:
        fond = (FOND_COULEUR if couleur else FOND_RELIEF).fond(n, f, y, x, bord, couleur)
        r = fond + (r - fond) * (p * p * (3 - 2 * p))
    if not fin:
        return b""
    r = r[bord:-bord, bord:-bord]
    if couleur:
        return jpeg(srgb(r), 90)
    h = r[..., 0]
    base = float(np.float32((h.max() + h.min()) / 2))
    pas = float(np.float32(max((h.max() - h.min()) / 65000, metres / 400)))
    v = np.rint((h - base) / pas).astype(np.int16)
    d = np.diff(np.diff(v, axis=1, prepend=np.int16(0)), axis=0, prepend=np.zeros((1, GRAND), np.int16)).astype("<i2")
    o = np.frombuffer(d.tobytes(), np.uint8).reshape(-1, 2)
    return b"\x03" + struct.pack("<2f", base, pas) + zlib.compress(o[:, 0].tobytes() + o[:, 1].tobytes(), 6)


# Ce que renvoie un blanc de photo : de la neige fraîche.
BLANC = .8


def teinter(c, z):
    """Photo vers la teinte de la Terre à 305 m : la brume ôtée, puis une courbe par couleur. Un blanc reste blanc, un noir reste noir."""
    brume, e = GAINS[min(GAINS, key=lambda q: abs(q - z))]
    return BLANC * np.clip((c - brume) / (1 - brume), 1e-3, 1) ** e


def accorder(z):
    """Brume et exposant, couleur par couleur, qui donnent aux photos de ce niveau la teinte de la Terre à 305 m. `None` : trop
    peu de photos. Chaque niveau a les siens : le service en change la source en chemin, et les couleurs avec."""
    a, b, sombres = [], [], []
    for f, y, x in tuiles_du_lieu(9):
        lon, lat = places(9, f, y, x, 0, 0, 0)
        photo = np.full((*lon.shape, 3), np.nan, np.float32)
        for couche in PHOTOS:
            photo = np.where(np.isfinite(photo), photo, lire(couche, z, lon, lat))
        sombres.append(photo[np.isfinite(photo).all(-1)][::7])
        # Une moyenne sur 305 m, comme la Terre d'en face.
        carres = lambda c: c[MARGE:-MARGE, MARGE:-MARGE].reshape(COTE // 8, 8, COTE // 8, 8, 3).mean((1, 3))
        photo, fond = carres(photo), carres(FOND_COULEUR.fond(9, f, y, x, 0, True))
        # Ni neige ni eau : elles changent d'une année à l'autre.
        bon = np.isfinite(photo).all(-1) & (photo.max(-1) < .35) & (fond.max(-1) < .35) & (photo.min(-1) > .004)
        a.append(photo[bon])
        b.append(np.maximum(fond[bon], 1e-3))
    a, b = np.concatenate(a), np.concatenate(b)
    if len(a) < 500:
        return None
    ma, mb = np.median(a, 0), np.median(b, 0)
    # Ce que même le point le plus sombre renvoie : l'air entre l'avion et lui.
    brume = np.minimum(.9 * np.percentile(np.concatenate(sombres), 1, 0), .8 * ma)
    e = np.clip(np.log(mb / BLANC) / np.log((ma - brume) / (1 - brume)), .6, 2.0)
    print("photos de niveau", z, ": brume", brume.round(4), "exposants", e.round(3), "sur", len(a), "carrés ; médianes", ma.round(3), mb.round(3), flush=True)
    return brume.astype(np.float32), e.astype(np.float32)


def tuiles_du_lieu(n):
    """Tuiles de ce niveau dont un point au moins est dans le lieu."""
    k = max(64, int(3 * (1 << n) * max(NORD - SUD, EST - OUEST) / 80))
    lon, lat = np.meshgrid(np.radians(np.linspace(OUEST, EST, k)), np.radians(np.linspace(SUD, NORD, k)))
    a, b, c = np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)
    v = np.stack([a, b, c], -1).reshape(-1, 3)
    axes = [((0, 0, -1), (0, -1, 0), (1, 0, 0)), ((0, 0, 1), (0, -1, 0), (-1, 0, 0)), ((1, 0, 0), (0, 0, 1), (0, 1, 0)),
            ((1, 0, 0), (0, 0, -1), (0, -1, 0)), ((1, 0, 0), (0, -1, 0), (0, 0, 1)), ((-1, 0, 0), (0, -1, 0), (0, 0, -1))]
    face = np.argmax(np.stack([v @ np.array(m[2]) for m in axes], -1), -1)
    o = set()
    for f in np.unique(face):
        w = v[face == f]
        s, t, m = (w @ np.array(q) for q in axes[f])
        col, lig = (np.clip(((q / m + 1) / 2 * (1 << n)).astype(int), 0, (1 << n) - 1) for q in (s, t))
        o |= {(int(f), int(j), int(i)) for j, i in set(zip(lig.tolist(), col.tolist()))}
    return o


def presente(couche):
    """Vrai si cette couche a une tuile au moins dans le lieu."""
    y = lambda la, n: int((.5 - np.arctanh(np.sin(np.radians(la))) / (2 * np.pi)) * n)
    return any(c == couche and int((OUEST / 360 + .5) * (1 << z)) <= i <= int((EST / 360 + .5) * (1 << z)) and y(NORD, 1 << z) <= j <= y(SUD, 1 << z)
               for c, z, i, j in CATALOGUE if z >= 12)


def preparer(gains=None):
    global CATALOGUE, FOND_RELIEF, FOND_COULEUR, GAINS
    CATALOGUE = lire_catalogue()
    # Chercher partout les photos d'un autre pays coûterait plus que la fabrique.
    PHOTOS[:] = [c for c in PHOTOS if presente(c)]
    FOND_RELIEF, FOND_COULEUR, GAINS = Monde("terre-relief.ktui", 3, 4), Monde("terre-jour.ktui", 4, 3), gains


if __name__ == "__main__":
    SORTIE.mkdir(parents=True, exist_ok=True)
    preparer()
    gains = {z: g for z in range(9, 19) if (g := accorder(z))} if "couleur" in (sys.argv[8:] or NIVEAUX) else None
    for carte in sys.argv[8:] or NIVEAUX:
        premier, dernier = NIVEAUX[carte]
        faites = []
        for n in range(premier, dernier + 1):
            # Un niveau fini ne se refait pas : la fabrique reprend où elle s'est arrêtée.
            part = TRAVAIL / f".{NOM}-{carte}-{n}.partie"
            if not part.exists():
                taches = [(carte, n, *t) for t in sorted(tuiles_du_lieu(n))]
                with cf.ProcessPoolExecutor(int(os.environ.get("KERR_FILS", 6)), initializer=preparer, initargs=(gains,)) as p:
                    lot = [(t[1] << 40 | t[2] << 36 | t[3] << 18 | t[4], o) for t, o in zip(taches, p.map(fabriquer, taches, chunksize=4)) if o]
                essai = part.with_suffix(".essai")
                essai.write_bytes(pickle.dumps(lot))
                essai.rename(part)
                print(carte, "niveau", n, len(lot), "tuiles sur", len(taches), sum(len(q[1]) for q in lot) >> 20, "Mio", flush=True)
            faites += pickle.loads(part.read_bytes())
        faites.sort()
        place, index = 32 + 24 * len(faites), []
        for cle, o in faites:
            index.append(struct.pack("<2Q2I", cle, place, len(o), 0))
            place += len(o)
        sortie = SORTIE / f"{NOM}-{carte}.ktui"
        with open(sortie, "wb") as s:
            s.write(b"KTUI" + struct.pack("<7I", 2, COTE, MARGE, premier, dernier - premier + 1, len(faites), 0) + b"".join(index))
            for _, o in faites:
                s.write(o)
        assert sortie.stat().st_size == place
        print(sortie, len(faites), "tuiles,", place >> 20, "Mio", flush=True)
        for n in range(premier, dernier + 1):
            (TRAVAIL / f".{NOM}-{carte}-{n}.partie").unlink()
