"""Fabrique un lieu fin de la Terre : relief LiDAR et photographies aériennes, du kilomètre au demi-mètre.

    python contenu/fabrique/lieu.py <travail> <sortie> <nom> <sud> <ouest> <nord> <est> [relief] [couleur]

`<travail>/catalogue.tsv`, fait par `cataloguer.py` : les réponses déjà reçues par le jeu web, lues seulement (`KERR_CACHE`). `<travail>/recolte` : ce que `recolter.py` a ajouté. `<travail>/terre-relief.ktui` et `terre-jour.ktui` : la Terre entière à 305 m, pour le fond et la teinte.

Sources, de la meilleure à la plus large :
- IGN LiDAR HD, modèle de terrain, et RGE ALTI ; IGN BD ORTHO. Licence Ouverte 2.0, © IGN.
- Copernicus Sentinel-2, un seul passage par temps clair : tout ce qui entoure les photos fines (`sentinel.py`). Avant elle, la photo large
  de l'IGN, dont l'origine hors de France n'est pas dite, et swisstopo, dont les grands lacs sont sous droits réservés (31 décembre 2026).
- Mapterhorn, relevés nationaux des pays voisins. https://mapterhorn.com/attribution
- Copernicus WorldDEM-30, tout ce qui entoure les relevés fins (`copernicus.py`) ; WorldDEM-90, le fond.
Hauteurs normales de chaque pays, non ramenées à un même géoïde : quelques décimètres d'écart d'un pays à l'autre.

Archive `KTUI` 2, petit-boutiste, lue par `crates/contenu/src/tuiles.rs` :

    « KTUI », u32 version, u32 côté utile, u32 marge, u32 premier niveau, u32 niveaux, u32 nombre de tuiles, u32 zéro,
    puis par tuile présente, dans l'ordre des clés : u64 clé, u64 position, u32 taille, u32 zéro ; puis les tuiles.
    clé = niveau << 40 | face << 36 | ligne << 18 | colonne

Seules les tuiles présentes y ont une place : un lieu au demi-mètre ne coûte rien pour le reste du monde.
Hauteurs : octet 3, f32 base [m], f32 pas [m], puis i16 en différences avec la gauche et le dessus, plans d'octets, zlib.
"""
import collections, concurrent.futures as cf, functools, gzip, io, os, pathlib, pickle, struct, sys, time, zlib
import numpy as np
from PIL import Image

TRAVAIL, SORTIE, NOM = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), sys.argv[3]
SUD, OUEST, NORD, EST = map(float, sys.argv[4:8])
CACHE = pathlib.Path(os.environ.get("KERR_CACHE", pathlib.Path.home() / "kerr-lab/earth-data"))
import copernicus, sentinel  # noqa: E402
from tuiles import COTE, FACES, GRAND, MARGE, grille, jpeg, srgb  # noqa: E402

TOUR = 40075016.7
LIDAR, RGE = "IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.WGS84G", "ELEVATION.ELEVATIONGRIDCOVERAGE.HIGHRES"
MONDE = "tiles.mapterhorn.com"
# Photographies : l'IGN en France, Sentinel-2 partout ailleurs et sous elle.
IGN, S2 = "ORTHOIMAGERY.ORTHOPHOTOS", "Sentinel-2"
PHOTOS = [IGN, S2]
# Relief : niveaux 7 à 15, 153 m à 0,6 m. Couleur : un niveau de plus.
NIVEAUX = {"relief": (7, 15), "couleur": (7, 16)}
# Mètres de fondu au bord du lieu.
BORD = 1000.0
# Autour du lieu, les photos continuent, de moins en moins fines : kilomètres de marge de chaque niveau de couleur. Un mètre au cœur contre
# 305 m juste à côté, c'était une couture droite, visible de l'orbite. Un niveau absent d'ici s'arrête au bord du lieu.
ANNEAU = {7: 100.0, 8: 100.0, 9: 100.0, 10: 100.0, 11: 60.0, 12: 25.0, 13: 10.0}
# Le relief aussi, à 30 m : les crêtes voisines étaient fausses de 66 m en moyenne, et trop rondes.
ANNEAU_RELIEF = {n: copernicus.AUTOUR for n in range(7, 11)}
# Et, au bord de l'anneau le plus large, de la teinte des photos vers celle de la Terre à 305 m.
TEINTE = 25_000.0
# Points de fondu au bord d'un relevé.
FONDU = 24
# Niveau le plus fin de la grille native de chaque relevé de l'IGN : 1,2 m, 60 cm s'il est récolté ; et 4,8 m.
NATIF_MAX = {LIDAR: 17, RGE: 14}
# Niveaux qui se déduisent du suivant.
DEDUIT = {LIDAR: (9, 16), RGE: (9, 14)}
# Là où le meilleur relevé s'arrête, le suivant se ramène à lui sur cette distance [m] : le RGE ALTI d'abord, puis la Terre à 305 m. Le
# RGE se trompe de 100 à 450 m le long de la frontière et dans quelques hautes faces.
RACCORD = {RGE: 600.0, None: 2000.0}


DEDUITE = ""
# Le premier niveau des photos fines de l'IGN. Au-dessous, il en donne d'autres, d'une autre année et d'une autre teinte : jamais lues.
SOURCE_FINE = 13
# Où chaque photographie s'accorde. Sentinel-2 est la même à toutes ses finesses.
ACCORDS = {IGN: range(SOURCE_FINE, 19), S2: (11,)}


def lire_catalogue():
    c = {}
    for l in open(TRAVAIL / "catalogue.tsv"):
        couche, z, x, y, taille, _, f = l.rstrip("\n").split("\t")
        if (couche in (LIDAR, RGE, MONDE) or couche == IGN and int(z) >= SOURCE_FINE) and taille in ("0", "256"):
            c[couche, int(z), int(x), int(y)] = f
    for f in (TRAVAIL / "recolte" / "photo").glob("*/[0-9]*"):
        x, y = f.name.split("-")
        if int(f.parent.name) >= SOURCE_FINE:
            c[IGN, int(f.parent.name), int(x), int(y)] = f
    # Une photo qui manque sous des photos plus fines s'en déduit : `source`.
    for couche, z, x, y in [q for q in c if q[0] == IGN]:
        while z > SOURCE_FINE:
            z, x, y = z - 1, x >> 1, y >> 1
            c.setdefault((couche, z, x, y), DEDUITE)
    return c


@functools.lru_cache(700)
def source(couche, z, x, y):
    """Une tuile Web Mercator : hauteurs f32, trous en NaN, ou couleurs linéaires. `None` : absente."""
    f = CATALOGUE.get((couche, z, x, y))
    if f is None:
        return None
    if f == DEDUITE:
        quatre = [source(couche, z + 1, 2 * x + a, 2 * y + b) for b in (0, 1) for a in (0, 1)]
        q = np.block([[[np.full((256, 256, 3), np.nan, np.float32) if t is None else t] for t in quatre[k:k + 2]] for k in (0, 2)])
        return None if all(t is None for t in quatre) else q.reshape(256, 2, 256, 2, 3).mean((1, 3))
    o = f.read_bytes() if isinstance(f, pathlib.Path) else gzip.decompress((CACHE / (MONDE if couche == MONDE else "data.geopf.fr") / f"{f}.bin").read_bytes())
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
    c = np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
    if (im.min(-1) > 250).any():
        sans = sans_photo(im.min(-1) > 250, z, x, y)
        # Et un aplat de blanc pur, même loin de tout vide : une photo de neige y a perdu tout son détail. Sentinel-2, dessous, en garde.
        pur = im.min(-1) > 254
        coeur = moyenne(pur.astype(np.float32), 8) > .999
        if coeur.any():
            sans |= etendre(etendre(coeur, 24) & pur, 4)
        if sans.any():
            # La compression salit le bord du blanc sur une dizaine de points.
            for _ in range(12):
                sans |= etendre(sans) & (im.min(-1) > 225)
            c[etendre(sans, 2)] = np.nan
    return c


@functools.lru_cache(4000)
def vide(z, x, y):
    """Vrai si l'IGN a répondu ici par une photo toute blanche."""
    f = CATALOGUE.get((IGN, z, x, y), DEDUITE)
    if f == DEDUITE:
        return False
    o = f.read_bytes() if isinstance(f, pathlib.Path) else gzip.decompress((CACHE / "data.geopf.fr" / f"{f}.bin").read_bytes())
    # Un seul ton se comprime à presque rien : inutile d'ouvrir les autres.
    return len(o) < 4000 and np.asarray(Image.open(io.BytesIO(o)).convert("RGB")).min() > 250


def etendre(m, r=1):
    """Élargit une région de r points."""
    for _ in range(r):
        q = np.pad(m, 1)
        m = q[1:-1, 1:-1] | q[:-2, 1:-1] | q[2:, 1:-1] | q[1:-1, :-2] | q[1:-1, 2:]
    return m


def sans_photo(blanc, z, x, y):
    """Le blanc d'une photo qui s'arrête en chemin : celui qui touche une photo toute blanche, à côté ou plus fine. La neige aussi est
    blanche, mais rien n'est vide autour d'elle."""
    m = np.zeros((258, 258), bool)
    for dy, dx, bord in ((-1, 0, np.s_[0, :]), (1, 0, np.s_[-1, :]), (0, -1, np.s_[:, 0]), (0, 1, np.s_[:, -1])):
        m[bord] = vide(z, x + dx, y + dy)
    for e in (1, 2):
        k = 256 >> e
        for b in range(1 << e):
            for a in range(1 << e):
                if vide(z + e, (x << e) + a, (y << e) + b):
                    m[1 + b * k:1 + b * k + k, 1 + a * k:1 + a * k + k] = True
    if not m.any():
        return m[1:-1, 1:-1]
    # Le tour de la photo ne sert que de départ.
    la = np.pad(blanc, 1)
    m = etendre(m) & la
    while True:
        n = etendre(m, 8) & la
        if (n == m).all():
            break
        m = n
    # La compression salit quelques points autour.
    return etendre(m[1:-1, 1:-1], 4) if m.any() else m[1:-1, 1:-1]


# L'IGN range ses hauteurs sur une grille en degrés, et son service d'images copie le point le plus proche. Lues comme des images,
# elles sautent d'un demi-pas à chaque point : des hachures sur toutes les pentes. Chaque point reçu dit pourtant de quelle case il
# vient. La grille se refait donc exactement, puis se lit en douceur.


def pres_du_lieu(ouest, est, sud, nord):
    """Vrai si ce rectangle touche le lieu, ou les quatre kilomètres qui servent au raccord. Plus loin, les relevés de l'IGN ne se lisent pas."""
    return ouest < EST + .05 and est > OUEST - .05 and sud < NORD + .036 and nord > SUD - .036


@functools.lru_cache(400)
def bloc(couche, w, i, j):
    """256 par 256 points de la grille native, au niveau w. `None` : rien ici.

    Un relevé plus large se déduit d'abord du plus fin : les niveaux d'un lieu disent alors tous la même chose. Le service ne les a
    pas tous donnés, et un niveau pris ailleurs ferait une falaise au bord de ses tuiles."""
    c = 180 / 2 ** w
    if not pres_du_lieu(i * c - 180, (i + 1) * c - 180, 90 - (j + 1) * c, 90 - j * c):
        return None
    o = servi(couche, w, i, j)
    if not DEDUIT[couche][0] <= w < DEDUIT[couche][1] or (o is not None and w < 13 and np.isfinite(o).all()):
        return o
    quatre = [bloc(couche, w + 1, 2 * i + a, 2 * j + b) for b in (0, 1) for a in (0, 1)]
    if all(q is None for q in quatre):
        return o
    fin = np.block([[np.full((256, 256), np.nan, np.float32) if q is None else q for q in quatre[k:k + 2]] for k in (0, 2)])
    fin = fin.reshape(256, 2, 256, 2).mean((1, 3))
    return fin if o is None else np.where(np.isfinite(fin), fin, o)


def servi(couche, w, i, j):
    """Le même, tel que le service l'a donné."""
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
        rangs = lat[(Y >> 8) == ty]
        if not pres_du_lieu(i * 360 / 2 ** z - 180, (i + 1) * 360 / 2 ** z - 180, np.degrees(rangs.min()), np.degrees(rangs.max())):
            continue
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
    gx, gy = (x0.min() - 2) >> 8, (y0.min() - 2) >> 8
    carte, vu = np.full((((y0.max() + 3) >> 8) + 1 - gy << 8, ((x0.max() + 3) >> 8) + 1 - gx << 8), np.nan, np.float32), False
    for j in range(carte.shape[0] >> 8):
        for i in range(carte.shape[1] >> 8):
            b = bloc(couche, w, int(gx + i), int(gy + j))
            if b is not None:
                carte[j << 8:(j + 1) << 8, i << 8:(i + 1) << 8] = b
                vu = True
    if not vu:
        return np.full((*X.shape, 1), np.nan, np.float32)
    # Cette grille vient elle-même d'un relevé plus fin, au plus proche voisin : sur une pente raide, une ligne sur trois saute de
    # vingt centimètres. Un lissage d'une case (un, deux, un) efface ces rayures et garde le terrain.
    carte[1:-1] = (carte[:-2] + 2 * carte[1:-1] + carte[2:]) / 4
    carte[:, 1:-1] = (carte[:, :-2] + 2 * carte[:, 1:-1] + carte[:, 2:]) / 4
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


def lire_lidar(w, lon, lat, metres):
    """Le LiDAR sans ce qu'il invente en mer. Au-delà de la côte, il tend une surface d'une hauteur à l'autre : deux cents mètres au-dessus de la
    rade de Toulon. Le RGE ALTI, lui, y met zéro. À moins de quinze mètres d'une terre, le LiDAR garde le dernier mot : une falaise."""
    h = lire_native(LIDAR, w, lon, lat)
    if not np.isfinite(h).any():
        return h
    mer = np.abs(np.nan_to_num(lire_native(RGE, min(w, NATIF_MAX[RGE]), lon, lat)[..., 0], nan=99)) < .3
    if not mer.any():
        return h
    large = moyenne(mer.astype(np.float32), min(int(np.ceil(15 / metres)), 40)) > .995
    return np.where((large & (np.nan_to_num(h[..., 0]) > .5))[..., None], np.nan, h)


def lire(couche, z, lon, lat):
    """Lecture bilinéaire d'une couche. NaN là où elle manque."""
    if couche == S2:
        return SENTINEL.lire(z, lon, lat)
    t = 512 if couche == MONDE else 256
    n = 1 << z
    X = (lon / 360 + .5) * n * t - .5
    s = np.sin(np.radians(lat))
    Y = (.5 - np.log((1 + s) / (1 - s)) / (4 * np.pi)) * n * t - .5
    x0, y0 = np.floor(X).astype(np.int64), np.floor(Y).astype(np.int64)
    fx, fy = (X - x0).astype(np.float32), (Y - y0).astype(np.float32)
    canaux = 3 if couche == IGN else 1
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
    if couche == S2:
        return sentinel.NIVEAU + int(np.ceil(np.log2(sentinel.FIN / metres) - .25))
    t = 512 if couche == MONDE else 256
    return int(np.ceil(np.log2(TOUR * np.cos(np.radians(lat)) / t / metres) - .25))


def moyenne(a, r):
    """Moyenne glissante carrée, de rayon r."""
    for axe in (0, 1):
        s = np.cumsum(np.concatenate([np.zeros_like(np.take(a, [0], axe)), np.pad(a, [(r, r) if k == axe else (0, 0) for k in range(a.ndim)], "edge")], axe), axe)
        n = a.shape[axe]
        a = (np.take(s, np.arange(2 * r + 1, n + 2 * r + 1), axe) - np.take(s, np.arange(0, n), axe)) / (2 * r + 1)
    return a


# Axes de chaque face : colonne, ligne, normale.
AXES = [((0, 0, -1), (0, -1, 0), (1, 0, 0)), ((0, 0, 1), (0, -1, 0), (-1, 0, 0)), ((1, 0, 0), (0, 0, 1), (0, 1, 0)),
        ((1, 0, 0), (0, 0, -1), (0, -1, 0)), ((1, 0, 0), (0, -1, 0), (0, 0, 1)), ((-1, 0, 0), (0, -1, 0), (0, 0, -1))]


def places_inverses(lon, lat):
    """Face, colonne et ligne dans [0, 1], de directions en degrés."""
    lon, lat = np.radians(lon), np.radians(lat)
    v = np.stack([np.cos(lat) * np.cos(lon), np.cos(lat) * np.sin(lon), np.sin(lat)], -1)
    face = np.argmax(v @ np.array([m[2] for m in AXES]).T, -1)
    a = np.array(AXES)[face]
    s, t, m = (np.einsum("...i,...i", v, a[..., q, :]) for q in range(3))
    return face, (s / m + 1) / 2, (t / m + 1) / 2


# La Terre à 305 m n'a pas de tuile en mer unie. Sa couleur, le long des côtes françaises, dans la même carte.
MER = np.float32([.0010, .0070, .0180])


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
            return lineaire(o)
        q = np.frombuffer(zlib.decompress(o[1:]), np.uint8)
        d = (q[:GRAND * GRAND].astype(np.uint16) | q[GRAND * GRAND:].astype(np.uint16) << 8).view(np.int16).reshape(GRAND, GRAND)
        return np.cumsum(np.cumsum(d, 1, np.int16), 0, np.int16).astype(np.float32)[..., None]

    def au(self, lon, lat, couleur=False):
        """Hauteurs ou couleurs en des lieux quelconques."""
        face, s, t = places_inverses(lon, lat)
        o = np.zeros((*lon.shape, 3 if couleur else 1), np.float32) + (MER if couleur else 0)
        X, Y = (np.clip(q, 0, 1 - 1e-12) * (1 << self.dernier) for q in (s, t))
        cles = np.stack([face, Y.astype(int), X.astype(int)], -1).reshape(-1, 3)
        for f, y, x in np.unique(cles, axis=0):
            m = self.tuile(int(f), int(y), int(x), couleur)
            if m is None:
                continue
            ici = (face == f) & (Y.astype(int) == y) & (X.astype(int) == x)
            u, v = ((q[ici] % 1) * COTE + MARGE - .5 for q in (X, Y))
            i, j = u.astype(int), v.astype(int)
            fx, fy = (u - i)[:, None], (v - j)[:, None]
            o[ici] = (m[j, i] * (1 - fx) + m[j, i + 1] * fx) * (1 - fy) + (m[j + 1, i] * (1 - fx) + m[j + 1, i + 1] * fx) * fy
        return o

    def fond(self, n, f, y, x, bord, couleur):
        """Sous une tuile plus fine, élargie de `bord` points."""
        k = n - self.dernier
        m = self.tuile(f, y >> k, x >> k, couleur)
        taille = GRAND + 2 * bord
        if m is None:
            return np.zeros((taille, taille, 3 if couleur else 1), np.float32) + (MER if couleur else np.float32(0))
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
    if carte == "relief" and n in ANNEAU_RELIEF:
        return part_du_niveau(carte, n, np.degrees(lon), np.degrees(lat)).max() > 0
    metres = TOUR / 4 / (COTE << n)
    for couche in PHOTOS if carte == "couleur" else [LIDAR, RGE, MONDE]:
        z = niveau_source(couche, metres, float(np.degrees(lat.mean())))
        if couche == S2:
            if z <= sentinel.NIVEAU and SENTINEL.couvre(max(z, sentinel.LARGE), np.degrees(lon), np.degrees(lat)):
                return True
            continue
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


def sur_la_grille(f, LO, LA):
    """Une lecture par carrés : chacun n'ouvre que ses blocs."""
    o = np.full(LO.shape, np.nan, np.float32)
    for j in range(0, LO.shape[0], 128):
        for i in range(0, LO.shape[1], 128):
            o[j:j + 128, i:i + 128] = f(LO[j:j + 128, i:i + 128], LA[j:j + 128, i:i + 128])[..., 0]
    return o


def raccorder():
    """Ce qu'il faut ajouter au RGE ALTI et au sol large pour rejoindre le relevé qu'ils prolongent, sur une grille de 20 m."""
    maille, marge = 20.0, 3000.0
    k = np.cos(np.radians((SUD + NORD) / 2))
    lo, la = (np.arange(a - marge / m, b + marge / m, maille / m) for a, b, m in ((OUEST, EST, 111_300 * k), (SUD, NORD, 111_200)))
    LO, LA = np.meshgrid(lo, la)
    ici, sorties = sur_la_grille(lambda lon, lat: lire_lidar(12, lon, lat, maille), LO, LA), {}
    for couche in (RGE, None):
        suivant = sur_la_grille(functools.partial(lire_native, RGE, 12) if couche else functools.partial(sol_large, metres=maille), LO, LA)
        d, vu = ici - suivant, np.isfinite(ici) & np.isfinite(suivant)
        if vu.any():
            # L'écart se prolonge au-delà du bord, de proche en proche, puis s'éteint.
            somme, poids, prolonge, manque = np.where(vu, d, 0), vu.astype(np.float32), np.where(vu, d, 0), ~vu
            for r in (2, 4, 8, 16, 32, 64, 128):
                p = moyenne(poids, r)
                neuf = manque & (p > .02)
                prolonge[neuf] = (moyenne(somme, r)[neuf] / p[neuf])
                manque &= ~neuf
            q = np.clip(2 * moyenne(poids, int(RACCORD[couche] / maille)), 0, 1)
            sorties[couche] = (prolonge * q * q * (3 - 2 * q)).astype(np.float32)
            suivant = suivant + sorties[couche]
        ici = np.where(np.isfinite(ici), ici, suivant)
    return (lo[0], la[0], lo[1] - lo[0], la[1] - la[0]), sorties


def sol_large(lon, lat, metres, fond=None):
    """Le sol autour du lieu, et sous ses trous : Copernicus à 30 m, puis la Terre à 305 m au bord de l'anneau."""
    fond = FOND_RELIEF.au(lon, lat) if fond is None else fond
    p = part_du_niveau("relief", 7, lon, lat)
    if p.max() == 0:
        return fond
    h = GLO30.lire(lon, lat, metres)[..., None]
    return np.where(np.isfinite(h), fond + (h - fond) * p, fond).astype(np.float32)


def raccord(couche, lon, lat):
    """Correction d'un relevé, lue entre quatre points. Zéro hors de la grille."""
    (lo, la, dx, dy), sorties = RACCORDS
    if couche not in sorties:
        return np.float32(0)
    g = sorties[couche]
    X, Y = (lon - lo) / dx, (lat - la) / dy
    dedans = (X > 0) & (Y > 0) & (X < g.shape[1] - 1) & (Y < g.shape[0] - 1)
    return np.where(dedans, entre_quatre(g, np.where(dedans, X, 0), np.where(dedans, Y, 0)), 0).astype(np.float32)[..., None]


def marches(faites):
    """Au bord de chaque tuile de relief sans voisine de son niveau, la hauteur de part et d'autre : c'est là que naît une falaise. Rend
    les écarts [m] et leurs places, du plus grand au plus petit."""
    par_cle = {(c >> 40, c >> 36 & 15, c >> 18 & 0x3ffff, c & 0x3ffff): o for c, o in faites}

    @functools.lru_cache(64)
    def hauteurs(cle):
        o = par_cle[cle]
        base, pas = struct.unpack("<2f", o[1:9])
        q = np.frombuffer(zlib.decompress(o[9:]), np.uint8).astype(np.uint16)
        d = (q[:GRAND * GRAND] | q[GRAND * GRAND:] << 8).view(np.int16).reshape(GRAND, GRAND)
        return np.cumsum(np.cumsum(d, 1, np.int16), 0, np.int16) * pas + base

    i, trouvees = np.arange(COTE) + .5, []
    for n, f, y, x in par_cle:
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            Y, X = y + dy, x + dx
            if (n, f, Y, X) in par_cle or not (0 <= Y < 1 << n and 0 <= X < 1 << n):
                continue
            mere = next(((n - e, f, Y >> e, X >> e) for e in range(1, 9) if (n - e, f, Y >> e, X >> e) in par_cle), None)
            if mere is None:
                continue
            # Sur le bord même, vu des deux tuiles.
            u, v = (i, np.full(COTE, COTE * (dy + 1) / 2)) if dy else (np.full(COTE, COTE * (dx + 1) / 2), i)
            e = n - mere[0]
            def lu(cle, u, v):
                h = hauteurs(cle)
                a, b = u + MARGE - .5, v + MARGE - .5
                p, q = a.astype(int), b.astype(int)
                a, b = a - p, b - q
                return (h[q, p] * (1 - a) + h[q, p + 1] * a) * (1 - b) + (h[q + 1, p] * (1 - a) + h[q + 1, p + 1] * a) * b
            d = np.abs(lu((n, f, y, x), u, v) - lu(mere, (x * COTE + u) / (1 << e) - mere[3] * COTE, (y * COTE + v) / (1 << e) - mere[2] * COTE))
            trouvees.append((float(np.median(d)), float(d.max()), (n, f, y, x), e))
    return sorted(trouvees, reverse=True)


def poser(r, neuf, garde=0):
    """Pose un relevé sur ce qu'il recouvre, en fondu vers l'intérieur de son bord. Le relevé peut dépasser de `garde` points tout autour."""
    vu = np.isfinite(neuf).all(-1)
    if not vu.any():
        return r
    dedans = np.s_[garde:len(neuf) - garde, garde:len(neuf) - garde]
    if vu.all():
        return neuf[dedans]
    p = np.clip(moyenne(vu.astype(np.float32), FONDU) * 2 - 1, 0, 1) * vu
    p = (p * p * (3 - 2 * p))[..., None]
    return r * (1 - p[dedans]) + np.where(vu[..., None], neuf, 0)[dedans] * p[dedans]


# Le dernier niveau réduit du suivant. Plus fin, une seule photo couvre tout.
REDUIT = 13


def lineaire(o):
    c = np.asarray(Image.open(io.BytesIO(o)).convert("RGB"), np.float32) / 255
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)


def reduire(faites):
    """Les niveaux larges de la couleur, réduits des tuiles plus fines partout où il y en a : descendre n'y change plus de photo. En
    arrivant sur le Mont-Blanc, une falaise éclairée passait à l'ombre d'une image à l'autre."""
    faites = dict(faites)
    lue = functools.lru_cache(64)(lambda cle: lineaire(faites[cle]))
    garde = FONDU + 1
    bord = 2 * (MARGE + garde)
    for n in range(REDUIT, NIVEAUX["couleur"][0] - 1, -1):
        for cle in [c for c in faites if c >> 40 == n]:
            f, y, x = cle >> 36 & 15, cle >> 18 & 0x3ffff, cle & 0x3ffff
            filles = [((n + 1) << 40 | f << 36 | j << 18 | i, (j - 2 * y) * COTE + bord, (i - 2 * x) * COTE + bord)
                      for j in range(2 * y - 1, 2 * y + 3) for i in range(2 * x - 1, 2 * x + 3) if 0 <= j < 2 << n and 0 <= i < 2 << n]
            filles = [q for q in filles if q[0] in faites]
            if not filles:
                continue
            carte = np.full((2 * COTE + 2 * bord, 2 * COTE + 2 * bord, 3), np.nan, np.float32)
            # Leurs marges d'abord : elles ne servent qu'où la voisine manque.
            for m in (MARGE, 0):
                for c, j, i in filles:
                    a, b = max(0, m - j), max(0, m - i)
                    lu = lue(c)[MARGE - m + a:MARGE + COTE + m, MARGE - m + b:MARGE + COTE + m]
                    ici = carte[j - m + a:j + COTE + m, i - m + b:i + COTE + m]
                    ici[:] = lu[:ici.shape[0], :ici.shape[1]]
            t = GRAND + 2 * garde
            faites[cle] = jpeg(srgb(poser(lineaire(faites[cle]), carte.reshape(t, 2, t, 2, 3).mean((1, 3)), garde)), 90)
        lue.cache_clear()
    return list(faites.items())


def en_eau(fond):
    return (fond[..., 2] > 1.5 * fond[..., 0]) & (fond.max(-1) < .06)


def sans_blanc(c, fond, rayon):
    """Une photo sans ses grandes plages de blanc sur l'eau : elle s'arrête là, sans qu'aucune voisine le dise. Un bateau est plus petit."""
    blanc = np.nan_to_num(c, nan=0).min(-1) > .85
    coeur = blanc & en_eau(fond) & (moyenne(blanc.astype(np.float32), rayon) > .99)
    if not coeur.any():
        return c
    return np.where(etendre(etendre(coeur, rayon + 2) & (blanc | ~np.isfinite(c).all(-1)), 4)[..., None], np.nan, c)


def anneau(carte, n):
    """Kilomètres de ce niveau autour du lieu. `lieu` : rien autour."""
    return {"couleur": ANNEAU, "relief": ANNEAU_RELIEF, "lieu": {}}[carte].get(n, 0)


def rectangle(carte, n):
    """Sud, ouest, nord et est du sol que couvre ce niveau."""
    m = anneau(carte, n) * 1000
    k = np.cos(np.radians((SUD + NORD) / 2))
    return SUD - m / 111_200, OUEST - m / 111_300 / k, NORD + m / 111_200, EST + m / 111_300 / k


def part_du_niveau(carte, n, lon, lat):
    """De zéro au bord de ce que couvre ce niveau à un, plus loin dedans que le fondu."""
    s, o, e_n, e = rectangle(carte, n)
    dedans = np.minimum(np.minimum(lat - s, e_n - lat) * 111_200, np.minimum(lon - o, e - lon) * 111_300 * np.cos(np.radians((SUD + NORD) / 2)))
    # Un anneau large se fond sur une largeur à sa mesure.
    p = np.clip(dedans / max(BORD, 150 * anneau(carte, n)), 0, 1)[..., None].astype(np.float32)
    return p * p * (3 - 2 * p)


def lectures(couches, n, milieu):
    """Où lire une tuile de ce niveau, de la meilleure source à la plus large : chaque couche, le niveau à lire, et s'il est assez fin."""
    o = []
    for couche in couches:
        z = niveau_source(couche, TOUR / 4 / (COTE << n), milieu)
        if couche == S2:
            # À 10 m au mieux : sous une photo plus fine, elle ne fait que combler ses trous.
            o.append((couche, min(max(z, sentinel.LARGE), sentinel.NIVEAU), z, z <= sentinel.NIVEAU))
        else:
            o += [(couche, q, z, q >= z - 1) for q in range(z, max(z - 4, 8), -1) if couche != IGN or q >= SOURCE_FINE]
    return o


class Provenance(collections.Counter):
    """Combien de points de la tuile chaque source a donnés, la première qui répond pour chacun."""

    def __init__(self, reste):
        super().__init__()
        self.reste = reste.copy()

    def noter(self, couche, vu):
        n = int((vu & self.reste).sum())
        if n:
            self[couche] += n
            self.reste &= ~vu


def photo_large(n, lon, lat, milieu):
    """Ce que montrent les photos à la finesse de ce niveau, déjà teintées."""
    r = np.full((*lon.shape, 3), np.nan, np.float32)
    for couche, q, _, _ in lectures(PHOTOS, n, milieu):
        if np.isfinite(r).all():
            break
        c = teinter(lire(couche, q, lon, lat), couche, q)
        r = np.where(np.isfinite(r), r, np.where(part_ign(lon, lat) > .5, c, np.nan) if couche == IGN else c)
    return r


def fabriquer(t):
    """Les octets de la tuile, vides si rien n'y est assez fin, et d'où viennent ses points."""
    carte, n, f, y, x = t
    if not couvert(*t):
        return b"", {}
    couleur = carte == "couleur"
    bord = FONDU + 1
    lon, lat = places(n, f, y, x, bord, 0, 0)
    metres = TOUR / 4 / (COTE << n)
    milieu = float(lat[GRAND // 2, GRAND // 2])
    # Quatre prises par point : le relevé est au moins aussi fin que la tuile, il se moyenne.
    prises = [(-.25, -.25), (.25, -.25), (-.25, .25), (.25, .25)]
    # De la meilleure source à la plus large, jusqu'à tout couvrir : ce qui serait recouvert ne se calcule pas.
    pile, fin, trous = [], False, True
    p = part_du_niveau("couleur" if couleur else "lieu", n, lon, lat)
    interieur = np.zeros(lon.shape, bool)
    interieur[bord:-bord, bord:-bord] = True
    provenance = Provenance(interieur & (p[..., 0] > 0))
    sous = (FOND_COULEUR if couleur else FOND_RELIEF).fond(n, f, y, x, bord, couleur)
    if not couleur:
        sous = sol_large(lon, lat, metres, sous)
        # Les niveaux larges suffisent au sol large ; les fins demandent un vrai relevé.
        fin = n in ANNEAU_RELIEF
    part = part_ign(lon, lat) if couleur else None
    for couche, q, z, assez in lectures(PHOTOS if couleur else [LIDAR, RGE, MONDE] if p.max() > 0 else [], n, milieu):
        if couche == IGN and part.max() == 0:
            continue
        natif = couche in NATIF_MAX
        # Plus large que la tuile, la source n'a rien à moyenner.
        une = q != z or (natif and TOUR / 2 / 256 / 2 ** q > 1.5 * metres)
        lecteur = functools.partial(lire_lidar, metres=metres) if couche == LIDAR else functools.partial(lire_native if natif else lire, couche)
        vus = []
        for prise in [(0, 0)] if une else prises:
            LO, LA = places(n, f, y, x, bord, *prise)
            if not couleur:
                # Les relevés fins ne se lisent que dans le lieu : autour, le sol large suffit.
                ici = part_du_niveau("lieu", n, LO, LA)
                LO, LA = np.clip(LO, OUEST, EST), np.clip(LA, SUD, NORD)
            vus.append(lecteur(q, LO, LA) if couleur else np.where(ici > 0, lecteur(q, LO, LA), np.nan))
        neuf = sum(vus) / len(vus)
        if couche == IGN:
            neuf = sans_blanc(neuf, sous, 4 if n < 14 else 24)
        vu = np.isfinite(neuf).all(-1)
        if couche == IGN:
            vu &= part[..., 0] > 0
        if vu.any():
            provenance.noter(couche, vu)
            if couleur:
                neuf = teinter(neuf, couche, q)
            elif couche in RACCORD:
                neuf = neuf + raccord(couche, lon, lat)
            pile.append((neuf, part if couche == IGN else None))
            fin |= assez and (not natif or assez_fin(couche, q, metres)) and vu[bord:-bord, bord:-bord].mean() > .02
        trous = not vu.all() or couche == IGN and part.min() < 1
        if not trous:
            break
    r = sous if trous else None
    if trous and not couleur:
        r = r + raccord(None, lon, lat)
    for neuf, part in reversed(pile):
        dessus = neuf if r is None else poser(r, neuf)
        r = dessus if part is None or r is None else r + (dessus - r) * part
    if couleur:
        r = au_bord(r, lon, lat)
    # Au bord de son niveau, la tuile naît de ce qui l'entoure : coupée net, il s'y verrait une marche.
    if p.min() < 1:
        fond = sous
        for m in [m for m in sorted(ANNEAU) if m < n and ANNEAU[m] > ANNEAU.get(m + 1, 0)] if couleur else []:
            q = part_du_niveau(carte, m, lon, lat)
            if q.max() > 0:
                large = sans_blanc(photo_large(m, lon, lat, milieu), sous, 4 if n < 14 else 24)
                # Où ce niveau n'a pas de photo, le précédent reste.
                vu = np.isfinite(large).all(-1)
                if vu.any():
                    large = np.where(vu[..., None], au_bord(np.where(vu[..., None], large, 0), lon, lat), np.nan)
                    fond = fond + (poser(fond, large) - fond) * q
        r = fond + (r - fond) * p
    if not fin:
        return b"", {}
    if not couleur:
        autour = interieur & ~((p[..., 0] > 0) & ~provenance.reste) & (part_du_niveau(carte, 7, lon, lat)[..., 0] > 0)
        provenance["Copernicus GLO-30"] = int((autour & np.isfinite(GLO30.lire(lon, lat, metres))).sum())
    provenance["Terre à 305 m"] = GRAND * GRAND - sum(provenance.values())
    provenance = dict(provenance)
    r = r[bord:-bord, bord:-bord]
    if couleur:
        return jpeg(srgb(r), 90), provenance
    h = r[..., 0]
    base = float(np.float32((h.max() + h.min()) / 2))
    pas = float(np.float32(max((h.max() - h.min()) / 65000, metres / 400)))
    v = np.rint((h - base) / pas).astype(np.int16)
    d = np.diff(np.diff(v, axis=1, prepend=np.int16(0)), axis=0, prepend=np.zeros((1, GRAND), np.int16)).astype("<i2")
    o = np.frombuffer(d.tobytes(), np.uint8).reshape(-1, 2)
    return b"\x03" + struct.pack("<2f", base, pas) + zlib.compress(o[:, 0].tobytes() + o[:, 1].tobytes(), 6), provenance


# Ce que renvoie un blanc de photo : de la neige fraîche.
BLANC = .8


def teinter(c, couche, z, gains=None):
    """Photo vers la teinte de la Terre à 305 m : la brume ôtée, puis une courbe par couleur. Un blanc reste blanc, un noir reste noir."""
    gains = gains or GAINS
    if couche == S2 and "courbe" in gains:
        x, y = gains["courbe"]
        c = np.log(np.maximum(c, 1e-4))
        return np.exp(np.stack([np.interp(c[..., k], x[:, k], y[:, k]) for k in range(3)], -1)).astype(np.float32)
    # Le niveau le plus proche de la même source.
    memes = [q for q in gains if q[0] == couche]
    brume, e = gains[min(memes or [q for q in gains if q[0] == IGN], key=lambda q: abs(q[1] - z))]
    return BLANC * np.clip((c - brume) / (1 - brume), 1e-3, 1) ** e


def photos_du_lieu(couche, z):
    """Les photos de cette source, à ce niveau, sur les tuiles du niveau 9 du lieu, lues par petits carrés : d'un seul tenant, l'image ne tiendrait pas en
    mémoire. Un carré sur huit aux niveaux fins."""
    for f, y, x in sorted(tuiles_du_lieu(9)):
        lon, lat = places(9, f, y, x, 0, 0, 0)
        photo = np.full((*lon.shape, 3), np.nan, np.float32)
        for j in range(0, GRAND, 24):
            for i in range(0, GRAND, 24):
                if z >= 15 and (i // 24 + 3 * (j // 24)) % 8:
                    continue
                q = np.s_[j:j + 24, i:i + 24]
                photo[q] = lire(couche, z, lon[q], lat[q])
        yield (f, y, x), photo


def accorder(couche, z, gains):
    """Brume et exposant, couleur par couleur, qui donnent aux photos de ce niveau la teinte de la Terre à 305 m. `None` : trop
    peu de photos. Chaque niveau a les siens : le service en change la source en chemin, et les couleurs avec."""
    a, b, sombres = [], [], []
    # Sentinel-2 prend la teinte finie de l'IGN : les deux se touchent, un écart y ferait une mosaïque.
    modele = (IGN, SOURCE_FINE)
    suite = couche == S2 and modele in gains
    carres = lambda c: c[MARGE:-MARGE, MARGE:-MARGE].reshape(COTE // 8, 8, COTE // 8, 8, 3).mean((1, 3))
    fines = photos_du_lieu(*modele) if suite else None
    for (f, y, x), photo in photos_du_lieu(couche, z):
        sombres.append(photo[np.isfinite(photo).all(-1)][::7])
        # Une moyenne sur 305 m, comme la Terre d'en face.
        cible = teinter(next(fines)[1], *modele, gains) if suite else FOND_COULEUR.fond(9, f, y, x, 0, True)
        photo, fond = carres(photo), carres(cible)
        # Ni neige ni eau : elles changent d'une année à l'autre.
        bon = np.isfinite(photo).all(-1) & np.isfinite(fond).all(-1) & (photo.max(-1) < .35) & (photo.min(-1) > .004)
        bon &= (fond.max(-1) < .35) & (fond[..., 2] < 1.5 * fond[..., 0])
        a.append(photo[bon])
        b.append(np.maximum(fond[bon], 1e-3))
    a, b = np.concatenate(a), np.concatenate(b)
    if len(a) < 200:
        # Trop peu de recouvrement avec le modèle : la Terre à 305 m en tient lieu.
        return accorder(couche, z, {}) if suite else None
    if suite:
        # Toute la courbe, pas seulement la médiane : l'IGN étire ses photos, le satellite mesure. Du noir au blanc de la neige.
        q = (2, 10, 25, 50, 75, 90, 97)
        x = np.concatenate([[[1e-4] * 3], np.percentile(a, q, 0), [[1.0] * 3]])
        y = np.concatenate([[[1e-4 * BLANC] * 3], np.percentile(b, q, 0), [[BLANC] * 3]])
        print("photos de", couche, ": courbe sur", len(a), "carrés, vert", x[1:-1, 1].round(3), "vers", y[1:-1, 1].round(3), flush=True)
        gains["courbe"] = np.log(np.maximum.accumulate(x)), np.log(np.maximum.accumulate(y))
        return None
    ma, mb = np.median(a, 0), np.median(b, 0)
    # Ce que même le point le plus sombre renvoie : l'air entre l'avion et lui.
    brume = np.minimum(.6 * np.percentile(np.concatenate(sombres), 1, 0), .8 * ma)
    e = np.clip(np.log(mb / BLANC) / np.log((ma - brume) / (1 - brume)), .4, 2.5)
    if not suite:
        # À moitié seulement : une photo porte déjà ses ombres, que le moteur ajoute aussi. Tout y mettre noircirait les forêts.
        e = .5 + .5 * np.clip(e, .6, 2.0)
    print("photos de", couche, "niveau", z, ": brume", brume.round(4), "exposants", e.round(3), "sur", len(a), "carrés ; médianes", ma.round(3), mb.round(3), flush=True)
    return brume.astype(np.float32), e.astype(np.float32)


def accords():
    """Les accords de tous les niveaux, l'IGN d'abord."""
    gains = {}
    for couche in PHOTOS:
        for z in ACCORDS[couche]:
            if g := accorder(couche, z, gains):
                gains[couche, z] = g
    return {**gains, "ign": couverture(), "bord": rejoindre(gains)} if gains else None


def couverture():
    """La part des photos de l'IGN, d'après ce qu'elles couvrent vraiment, sur une grille de 40 m : nulle à leur bord, entière à 300 m de
    là. Mesurée en mètres, elle est la même à tous les niveaux. Un fondu en points faisait un bord droit dès qu'on s'éloignait."""
    maille = 40.0
    s, o, e_n, e = rectangle("couleur", max(ANNEAU) - 1)
    k = np.cos(np.radians((s + e_n) / 2))
    lo, la = (np.arange(a, b, maille / m) for a, b, m in ((o, e, 111_300 * k), (s, e_n, 111_200)))
    vu = np.isfinite(sur_la_grille(functools.partial(lire, IGN, SOURCE_FINE), *np.meshgrid(lo, la)))
    p = np.clip(2 * moyenne(vu.astype(np.float32), 7) - 1, 0, 1)
    return (lo[0], la[0], lo[1] - lo[0], la[1] - la[0]), (p * p * (3 - 2 * p)).astype(np.float32)


def part_ign(lon, lat):
    (lo, la, dx, dy), g = GAINS["ign"]
    X, Y = (lon - lo) / dx, (lat - la) / dy
    dedans = (X > 0) & (Y > 0) & (X < g.shape[1] - 1.001) & (Y < g.shape[0] - 1.001)
    return np.where(dedans, entre_quatre(g, np.where(dedans, X, 0), np.where(dedans, Y, 0)), 0).astype(np.float32)[..., None]


def entre_quatre(g, X, Y):
    """Lecture d'une grille entre quatre points."""
    i, j = X.astype(int), Y.astype(int)
    fx, fy = (X - i).astype(np.float32), (Y - j).astype(np.float32)
    if g.ndim == 3:
        fx, fy = fx[..., None], fy[..., None]
    return (g[j, i] * (1 - fx) + g[j, i + 1] * fx) * (1 - fy) + (g[j + 1, i] * (1 - fx) + g[j + 1, i + 1] * fx) * fy


def rejoindre(gains):
    """Ce qui ramène, près du bord, la teinte générale des photos à celle de la Terre à 305 m : sans cela, une couture droite se voit de
    loin. Sur une grille de 500 m. Le détail des photos reste."""
    global GAINS
    GAINS = gains
    maille = 500.0
    s, o, e_n, e = rectangle("couleur", min(ANNEAU))
    k = np.cos(np.radians((SUD + NORD) / 2))
    lo, la = (np.arange(a, b + maille / m, maille / m) for a, b, m in ((o, e, 111_300 * k), (s, e_n, 111_200)))
    LO, LA = np.meshgrid(lo, la)
    # Sur quatre prises de 80 m.
    vus = [lire(S2, 10, LO + a * maille / 111_300 / k, LA + b * maille / 111_200) for a in (-.25, .25) for b in (-.25, .25)]
    photo = teinter(sum(vus) / 4, S2, 10)
    vu = np.isfinite(photo).all(-1)
    fond = FOND_COULEUR.au(LO, LA, True)
    poids = vu[..., None].astype(np.float32)
    # Moyennes sur 4,5 km de côté, deux fois : un gain par vallée, pas par champ.
    doux = lambda a: moyenne(moyenne(np.where(vu[..., None], a, 0).astype(np.float32), 4), 4)
    n = np.maximum(doux(np.ones_like(photo)), 1e-3)
    g = (doux(fond) / n + .004) / (doux(photo) / n + .004)
    # Surtout la clarté, à peine la couleur : les deux sources n'ont pas la même saison, une forêt en deviendrait fluorescente.
    clarte = np.exp(np.log(g).mean(-1, keepdims=True))
    g = np.clip(clarte, .5, 1.6) * np.clip(g / clarte, .85, 1.18)
    m = np.minimum(np.minimum(LA - s, e_n - LA) * 111_200, np.minimum(LO - o, e - LO) * 111_300 * k)
    q = 1 - np.clip(m / TEINTE, 0, 1)[..., None]
    g = np.where(poids > 0, g, 1) ** (q * q * (3 - 2 * q))
    # Le large, à plus d'un kilomètre et demi de toute terre. Les photos y ont des bords droits et vingt bleus différents.
    eau = sum(en_eau(c) for a in (-.25, .25) for b in (-.25, .25)
              for c in (FOND_COULEUR.au(LO + a * maille / 111_300 / k, LA + b * maille / 111_200, True),)) / 4
    # Un lac garde sa photo : la Terre à 305 m y ferait une tache.
    eau = eau * (np.abs(FOND_RELIEF.au(LO, LA)[..., 0]) < 2)
    large = np.clip(moyenne(eau.astype(np.float32), 3) * 5 - 4, 0, 1)[..., None]
    print("teinte au bord : gain médian", np.median(g[(m < 2000) & vu], 0).round(2), "de", g.min().round(2), "à", g.max().round(2), flush=True)
    # Sa couleur est celle de la Terre à 305 m, en moyenne : copiée telle quelle, un seul de ses points clairs faisait un carré gris de 400 m.
    poids = eau[..., None].astype(np.float32)
    lisse = lambda a: moyenne(moyenne(a.astype(np.float32), 6), 6)
    n = lisse(poids)
    mer = np.where(n > .02, lisse(fond * poids) / np.maximum(n, .02), MER)
    return (lo[0], la[0], lo[1] - lo[0], la[1] - la[0]), np.concatenate([g, large, mer], -1).astype(np.float32)


def au_bord(c, lon, lat):
    """Une photo dans la teinte et avec le large que donne `rejoindre`, lu entre quatre points. Un rocher ou un bateau y reste."""
    (lo, la, dx, dy), g = GAINS["bord"]
    X = np.clip((lon - lo) / dx, 0, g.shape[1] - 1.001)
    Y = np.clip((lat - la) / dy, 0, g.shape[0] - 1.001)
    q = entre_quatre(g, X, Y)
    c = c * q[..., :3]
    emerge = np.clip((c.max(-1, keepdims=True) - .2) / .2, 0, 1)
    return c + (q[..., 4:] - c) * q[..., 3:4] * (1 - emerge)


def sauts(faites):
    """Écart de lumière entre chaque tuile de couleur et la part de sa mère qu'elle remplace, le pire de 64 carrés : ce qui se verrait
    passer en descendant. Rend les écarts et leurs places, du plus grand au plus petit."""
    par_cle = dict(faites)
    clair = lambda cle, k: (lineaire(par_cle[cle])[MARGE:-MARGE, MARGE:-MARGE] @ np.float32([.2126, .7152, .0722])).reshape(k, COTE // k, k, COTE // k).mean((1, 3))
    trouves = []
    for cle in par_cle:
        n, f, y, x = cle >> 40, cle >> 36 & 15, cle >> 18 & 0x3ffff, cle & 0x3ffff
        filles = [(b, a, c) for b in (0, 1) for a in (0, 1) if (c := (n + 1) << 40 | f << 36 | 2 * y + b << 18 | 2 * x + a) in par_cle]
        if filles:
            m = clair(cle, 16)
        for b, a, c in filles:
            u, v = clair(c, 8), m[8 * b:8 * b + 8, 8 * a:8 * a + 8]
            trouves.append((float((np.abs(u - v) / (np.maximum(u, v) + .02)).max()), (n + 1, f, 2 * y + b, 2 * x + a)))
    return sorted(trouves, reverse=True)


def tuiles_du_lieu(n, carte=None):
    """Tuiles de ce niveau dont un point au moins est dans le lieu, ou dans son anneau."""
    sud, ouest, nord, est = rectangle(carte, n)
    k = max(64, int(3 * (1 << n) * max(nord - sud, est - ouest) / 80))
    face, s, t = places_inverses(*np.meshgrid(np.linspace(ouest, est, k), np.linspace(sud, nord, k)))
    col, lig = (np.clip((q * (1 << n)).astype(int), 0, (1 << n) - 1).ravel().tolist() for q in (s, t))
    return set(zip(face.ravel().tolist(), lig, col))


def preparer(gains=None, raccords=None):
    global CATALOGUE, SENTINEL, GLO30, FOND_RELIEF, FOND_COULEUR, GAINS, RACCORDS
    CATALOGUE = lire_catalogue()
    SENTINEL, GLO30 = sentinel.Sentinel(TRAVAIL), copernicus.Copernicus(TRAVAIL)
    FOND_RELIEF, FOND_COULEUR, GAINS = Monde("terre-relief.ktui", 3, 4), Monde("terre-jour.ktui", 4, 3), gains
    RACCORDS = raccords


def sources(carte, par_niveau):
    """D'où viennent les points de l'archive, à côté d'elle : ce que sa publication doit citer. Compté avant de réduire les niveaux larges
    des fins, qui n'apporte aucune source de plus."""
    par_niveau = {**par_niveau, "tous": sum(par_niveau.values(), collections.Counter())}
    lignes = [(n, nom, points, points / sum(c.values())) for n, c in par_niveau.items() for nom, points in c.most_common() if points]
    texte = "niveau\tsource\tpoints\tpart\n" + "".join("%s\t%s\t%d\t%.4f\n" % l for l in lignes)
    (SORTIE / f"{NOM}-{carte}.sources.tsv").write_text(texte)
    print("sources :", ", ".join("%s %.2f %%" % (nom, 100 * part) for n, nom, _, part in lignes if n == "tous"), flush=True)


def ecrire(carte, faites):
    """L'archive, d'après ses tuiles et leurs clés."""
    premier, dernier = NIVEAUX[carte]
    faites.sort()
    if carte == "relief" and (m := marches(faites)):
        v = np.array([q[:2] for q in m])
        print("marches :", len(m), "bords libres, écart médian %.2f m, 99e centile %.1f, pire %.1f ; pire point %.0f m" % (np.median(v[:, 0]), np.percentile(v[:, 0], 99), v[0, 0], v[:, 1].max()), m[:3], flush=True)
    if carte == "couleur" and (m := sauts(faites)):
        v = 100 * np.array([q[0] for q in m])
        print("sauts de lumière d'un niveau au suivant : écart médian %.1f %%, 99e centile %.1f, pire %.1f ; au-dessus de 10 %% : %d" % (np.median(v), np.percentile(v, 99), v[0], (v > 10).sum()), m[:6], flush=True)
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


# Tuiles calculées d'un trait, et l'heure où s'arrêter entre deux lots.
LOT = 480
FIN = time.time() + 60 * float(os.environ.get("KERR_MINUTES", 1e6))

if __name__ == "__main__":
    equipe = None
    SORTIE.mkdir(parents=True, exist_ok=True)
    preparer()
    gains = accords() if "couleur" in (sys.argv[8:] or NIVEAUX) else None
    if "relief" in (sys.argv[8:] or NIVEAUX):
        RACCORDS = raccorder()
        for couche, d in RACCORDS[1].items():
            print("raccord", couche or "de la Terre à 305 m", ": au plus", round(float(np.abs(d).max())), "m", flush=True)
    for carte in sys.argv[8:] or NIVEAUX:
        premier, dernier = NIVEAUX[carte]
        faites, origines = [], collections.defaultdict(collections.Counter)
        for n in range(premier, dernier + 1):
            taches = [(carte, n, *t) for t in sorted(tuiles_du_lieu(n, carte))]
            du_niveau = []
            for k in range(0, len(taches), LOT):
                # Un lot fini ne se refait pas : la fabrique reprend où elle s'est arrêtée.
                part = TRAVAIL / f".{NOM}-{carte}-{n}-{k // LOT}.partie"
                if not part.exists():
                    if time.time() > FIN:
                        print("ARRÊT À L'HEURE DITE :", carte, "niveau", n, k, "tuiles sur", len(taches), ": à relancer", flush=True)
                        sys.exit(3)
                    if equipe is None:
                        equipe = cf.ProcessPoolExecutor(int(os.environ.get("KERR_FILS", 6)), initializer=preparer, initargs=(gains, RACCORDS))
                    lot = taches[k:k + LOT]
                    lot = [(t[1] << 40 | t[2] << 36 | t[3] << 18 | t[4], *o) for t, o in zip(lot, equipe.map(fabriquer, lot, chunksize=4)) if o[0]]
                    essai = part.with_suffix(".essai")
                    essai.write_bytes(pickle.dumps(lot))
                    essai.rename(part)
                for cle, o, provenance in pickle.loads(part.read_bytes()):
                    du_niveau.append((cle, o))
                    origines[n].update(provenance)
            print(carte, "niveau", n, len(du_niveau), "tuiles sur", len(taches), sum(len(q[1]) for q in du_niveau) >> 20, "Mio", flush=True)
            faites += du_niveau
        sources(carte, origines)
        ecrire(carte, reduire(faites) if carte == "couleur" else faites)
        for part in TRAVAIL.glob(f".{NOM}-{carte}-*.partie"):
            part.unlink()
