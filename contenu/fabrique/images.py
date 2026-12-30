"""Fabrique les cartes de la Terre, de la Lune et du ciel depuis leurs sources publiques.

    uv run --with numpy==2.4.0 --with pillow==12.1.0 --with OpenEXR==3.4.4 contenu/fabrique/images.py <sources> [jour|nuit|eau|nuages|lune|ciel|etoiles]

`<sources>` contient :
- `gibs/`         cache de `gibs.py` ;
- `nuages/`       `git archive f38338a4e assets/earth/cloud-high` de Black Hole GPU (Blue Marble, NASA) ;
- `lune.tif`      https://svs.gsfc.nasa.gov/vis/a000000/a004700/a004720/lroc_color_16bit_srgb_8k.tif
- `voie.exr`      https://svs.gsfc.nasa.gov/vis/a000000/a004800/a004851/milkyway_2020_4k.exr
- `hyg.csv`       https://raw.githubusercontent.com/astronexus/HYG-Database/main/hyg/CURRENT/hygdata_v41.csv

Cubes : couches +x, −x, +y, −y, +z, −z des axes du corps, orientation des cartes en cube de WebGPU. Une direction est la
normale géodésique du lieu, donc sa latitude est celle des cartes.
"""
import csv, pathlib, struct, sys
import numpy as np
from PIL import Image

Image.MAX_IMAGE_PIXELS = None
SOURCES = pathlib.Path(sys.argv[1])
SORTIE = pathlib.Path(__file__).parents[1]
choix = sys.argv[2:]
FACES = ["xp", "xm", "yp", "ym", "zp", "zm"]


def directions(face, n, lignes, sx=0.0, sy=0.0):
    """Directions des centres (décalés de sx, sy points) des lignes demandées d'une face."""
    s = ((np.arange(n) + .5 + sx) / n * 2 - 1).astype(np.float32)[None, :]
    t = ((np.asarray(lignes) + .5 + sy) / n * 2 - 1).astype(np.float32)[:, None]
    s, t = np.broadcast_arrays(s, t)
    u = np.ones_like(s)
    x, y, z = {"xp": (u, -t, -s), "xm": (-u, -t, s), "yp": (s, u, t), "ym": (s, -u, -t), "zp": (s, -t, u), "zm": (-s, -t, -u)}[face]
    r = np.sqrt(x * x + y * y + z * z)
    return x / r, y / r, z / r


def mosaique(nom, ext, canaux, alpha=False):
    m = np.zeros((10240, 20480, canaux), np.uint8)
    for f in sorted((SOURCES / "gibs" / nom).glob(f"*.{ext}")):
        y, x = map(int, f.stem.split("-"))
        im = Image.open(f)
        im = np.asarray(im.convert("RGBA"))[..., 3] if alpha else np.asarray(im.convert("RGB" if canaux == 3 else "L"))
        m[y * 512:(y + 1) * 512, x * 512:(x + 1) * 512] = im.reshape(512, 512, canaux)
    return m


def vers_cube(carte, table, dossier, n, coder, surech=3):
    """Moyenne de surech² lectures bilinéaires par point, en valeurs linéaires."""
    H, L, C = carte.shape
    (SORTIE / dossier).mkdir(parents=True, exist_ok=True)
    for face in FACES:
        sortie = np.zeros((n, n, C), np.float32)
        for y0 in range(0, n, 256):
            lignes = np.arange(y0, min(n, y0 + 256))
            for i in range(surech * surech):
                sx, sy = ((i % surech + .5) / surech - .5, (i // surech + .5) / surech - .5)
                x, y, z = directions(face, n, lignes, sx, sy)
                X = (np.arctan2(y, x) / (2 * np.pi) + .5) * L - .5
                Y = np.clip((.5 - np.arcsin(np.clip(z, -1, 1)) / np.pi) * H - .5, 0, H - 1)
                X0, Y0 = np.floor(X).astype(np.int32), np.floor(Y).astype(np.int32)
                fx, fy = (X - X0)[..., None], (Y - Y0)[..., None]
                Xa, Xb, Yb = X0 % L, (X0 + 1) % L, np.minimum(Y0 + 1, H - 1)
                v = lambda a, b: table[carte[a, b]]
                sortie[lignes] += (v(Y0, Xa) * (1 - fx) + v(Y0, Xb) * fx) * (1 - fy) + (v(Yb, Xa) * (1 - fx) + v(Yb, Xb) * fx) * fy
        enregistrer(coder(sortie / surech ** 2), f"{dossier}/{face}.jpg")


def enregistrer(im, nom, qualite=91, **k):
    f = SORTIE / nom
    f.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(im.squeeze()).save(f, quality=qualite, optimize=True, **k)
    print(nom, im.shape, f.stat().st_size, flush=True)


def srgb(l):
    l = np.clip(l, 0, 1)
    return (np.where(l <= .0031308, l * 12.92, 1.055 * l ** (1 / 2.4) - .055) * 255 + .5).astype(np.uint8)


octet = lambda l: (np.clip(l, 0, 1) * 255 + .5).astype(np.uint8)
SRGB = np.arange(256) / 255
SRGB = np.where(SRGB <= .04045, SRGB / 12.92, ((SRGB + .055) / 1.055) ** 2.4).astype(np.float32)

if "jour" in choix:
    # Blue Marble assombrit les forêts et éclaircit les sables. Une seule courbe, commune aux trois couleurs, ramène les
    # sites d'étalonnage à leur réflectance usuelle : forêt dense, Libye 4 et Algérie 3 (CEOS), neige du Dôme C.
    # Interprété : les ancres sont des ordres de grandeur publiés, pas une mesure faite ici.
    ancres = np.array([(0, 0), (2, .003), (5, .008), (11, .017), (22, .026), (36, .043), (42, .058), (71, .11), (111, .18),
                       (138, .24), (159, .30), (180, .37), (199, .45), (207, .49), (225, .70), (240, .90), (255, .97)])
    table = np.interp(np.arange(256), ancres[:, 0], ancres[:, 1]).astype(np.float32)
    vers_cube(mosaique("jour", "jpeg", 3), table, "terre/jour", 4096, srgb)

if "nuit" in choix:
    # Le fond éclairé par la Lune est bleuté, neige comprise. Les lampes sont blanches ou jaunes : le rouge y égale le bleu.
    m = mosaique("nuit", "png", 3)
    rouge, bleu = m[..., 0].astype(np.uint16), m[..., 2].astype(np.uint16)
    lampes = np.where(rouge * 20 >= bleu * 19, m[..., 0], 0).astype(np.uint8)[..., None]
    del m, rouge, bleu
    vers_cube(lampes, np.clip((SRGB - SRGB[30]) / (1 - SRGB[30]), 0, 1), "terre/nuit", 4096, srgb)

if "eau" in choix:
    # L'eau est opaque dans cette couche, la terre transparente.
    vers_cube(mosaique("eau", "png", 1, alpha=True), (np.arange(256) > 127).astype(np.float32), "terre/eau", 4096, octet)

if "nuages" in choix:
    # Anciennes faces : ft vers Greenwich, rt vers 90° E, bk vers 180°, lf vers 90° O, up au nord (Greenwich en bas),
    # dn au sud (Greenwich en haut). Simple permutation : les deux grilles coïncident.
    anciennes = {f: np.asarray(Image.open(SOURCES / "nuages" / f"{f}.jpg").convert("L")) for f in ("ft", "rt", "bk", "lf", "up", "dn")}
    n = 4096
    for face in FACES:
        x, y, z = directions(face, n, range(n))
        a = np.maximum(np.maximum(np.abs(x), np.abs(y)), np.abs(z))
        x, y, z = x / a, y / a, z / a
        sortie = np.zeros((n, n), np.uint8)
        for nom, ici, u, v in (("ft", x > .99999, y, -z), ("bk", x < -.99999, -y, -z), ("rt", y > .99999, -x, -z), ("lf", y < -.99999, x, -z),
                               ("up", z > .99999, y, x), ("dn", z < -.99999, y, -x)):
            i, j = ((v[ici] + 1) / 2 * n).astype(int).clip(0, n - 1), ((u[ici] + 1) / 2 * n).astype(int).clip(0, n - 1)
            sortie[ici] = anciennes[nom][i, j]
        enregistrer(sortie, f"terre/nuages/{face}.jpg", 88)

if "lune" in choix:
    import subprocess
    brut = subprocess.run(["magick", str(SOURCES / "lune.tif"), "-depth", "16", "-endian", "LSB", "rgb:-"], capture_output=True, check=True).stdout
    im = np.frombuffer(brut, "<u2").reshape(4096, 8192, 3).astype(np.float32) / 65535
    print("lune : minimum, moyenne, maximum", im.min((0, 1)), im.mean((0, 1)), im.max((0, 1)))
    # Carte étirée pour l'œil. L'exposant ramène mers, hautes terres et cratères frais à leurs réflectances usuelles, dans
    # un rapport de 1 à 2,1 à 4. Interprété, puis étalonné au chargement par l'albédo de la scène.
    enregistrer(octet(im**1.4), "lune/couleur.jpg", 93, subsampling=0)

if "ciel" in choix:
    import OpenEXR
    v = OpenEXR.File(str(SOURCES / "voie.exr")).channels()["RGB"].pixels.astype(np.float32)
    # Seize diaphs sur 255 valeurs : v = 2^(16c − 16). Zéro reste zéro à la lecture.
    c = np.where(v > 0, np.log2(np.maximum(v, 2.0 ** -16)) / 16 + 1, 0)
    enregistrer(octet(c), "ciel/voie-lactee.jpg", 95, subsampling=0)

if "etoiles" in choix:
    lignes = []
    for e in csv.DictReader(open(SOURCES / "hyg.csv")):
        if e["proper"] == "Sol" or not e["mag"]:
            continue
        ad, dec = float(e["ra"]) * 15 * 3_600_000, float(e["dec"]) * 3_600_000
        if e["hip"] == "87937":  # Étoile de Barnard : HYG borne son mouvement à 9 999,99. Valeur d'Hipparcos.
            e["pmdec"] = "10326.93"
        bv = float(e["ci"]) if e["ci"] else 0.6
        lignes.append((round(float(e["mag"]) * 1000), round(ad) % 1_296_000_000, round(dec), round(float(e["pmra"] or 0) * 10),
                       round(float(e["pmdec"] or 0) * 10), round(bv * 1000)))
    lignes.sort()
    o = b"KETO" + struct.pack("<II", 1, len(lignes))
    o += b"".join(struct.pack("<iiiihh", a, d, pa, pd, m, bv) for m, a, d, pa, pd, bv in lignes)
    (SORTIE / "ciel").mkdir(exist_ok=True)
    (SORTIE / "ciel/etoiles.keto").write_bytes(o)
    print("ciel/etoiles.keto", len(lignes), len(o), lignes[:3])
