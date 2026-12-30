"""Fabrique les tuiles fines, par-dessus les cartes de base.

    uv run --with numpy==2.4.0 --with pillow==12.1.0 contenu/fabrique/tuiles.py <sources> <sortie> [jour|eau|couleur|relief]

`<sources>` : `gibs7/` (cache de `gibs.py` au niveau 7, couches jour et eau), `lune-couleur.tif`
(https://svs.gsfc.nasa.gov/vis/a000000/a004700/a004720/lroc_color_16bit_srgb.tif) et `ldem_128.img`
(https://pds-geosciences.wustl.edu/lro/lro-l-lola-3-rdr-v1/lrolol_1xxx/data/lola_gdr/cylindrical/img/).

Archive `KTUI` 1, petit-boutiste, lue par `crates/contenu/src/tuiles.rs` :

    « KTUI », u32 version, u32 côté utile, u32 marge, u32 premier niveau, u32 niveaux,
    puis par tuile u64 position, u32 taille (0 : absente, le niveau précédent suffit), puis les tuiles bout à bout.

Le niveau n découpe chaque face du cube en 2^n tuiles de côté. Ordre : niveau, face, ligne, colonne. Chaque tuile déborde de
sa marge sur ses voisines, faces voisines comprises. Couleur et masque : JPEG. Relief : hauteurs au pas de 2 m, i16 en
différences sur la ligne, plans d'octets séparés, zlib.
"""
import concurrent.futures as cf, functools, io, pathlib, struct, subprocess, sys, zlib
import numpy as np
from PIL import Image

COTE, MARGE = 512, 8
FACES = ["xp", "xm", "yp", "ym", "zp", "zm"]
GRAND = COTE + 2 * MARGE
# niveaux : premier et dernier. Un niveau n vaut 2^n × 512 points par face.
PLANS = {"jour": (4, 5), "eau": (4, 5), "couleur": (3, 4), "relief": (3, 4)}


def grille(face, n, ligne, colonne, sx, sy):
    pas = 2.0 / (COTE << n)
    i = np.arange(-MARGE, COTE + MARGE) + .5
    s = (colonne * COTE + i + sx) * pas - 1
    t = (ligne * COTE + i + sy) * pas - 1
    s, t = np.meshgrid(s, t)
    u = np.ones_like(s)
    x, y, z = {"xp": (u, -t, -s), "xm": (-u, -t, s), "yp": (s, u, t), "ym": (s, -u, -t), "zp": (s, -t, u), "zm": (-s, -t, -u)}[face]
    r = np.sqrt(x * x + y * y + z * z)
    return np.arctan2(y, x), np.arcsin(z / r)


@functools.lru_cache(400)
def tuile_gibs(dossier, ext, y, x, alpha):
    im = Image.open(f"{dossier}/{y:02}-{x:02}.{ext}")
    return np.asarray(im.convert("RGBA"))[..., 3:4] if alpha else np.asarray(im.convert("RGB"))


class Gibs:
    H, L = 40960, 81920

    def __init__(self, dossier, ext, alpha):
        self.args = (str(dossier), ext, alpha)

    def lire(self, X, Y):
        d, ext, alpha = self.args
        sortie = np.zeros((*X.shape, 1 if alpha else 3), np.uint8)
        ty, tx = Y // 512, X // 512
        for cle in np.unique(ty * 1000 + tx):
            a, b = divmod(int(cle), 1000)
            ici = (ty == a) & (tx == b)
            sortie[ici] = tuile_gibs(d, ext, a, b, alpha)[Y[ici] % 512, X[ici] % 512]
        return sortie


class Brut:
    """Carte en mémoire partagée. `depart` : longitude de la première colonne, en tours."""
    def __init__(self, fichier, H, L, C, genre, depart):
        self.m = np.memmap(fichier, genre, "r", shape=(H, L, C))
        self.H, self.L, self.depart = H, L, depart

    def lire(self, X, Y):
        return self.m[Y, X]


def echantillonner(source, table, face, n, ligne, colonne, surech):
    somme = 0
    depart = getattr(source, "depart", -.5)
    for k in range(surech * surech):
        lon, lat = grille(face, n, ligne, colonne, (k % surech + .5) / surech - .5, (k // surech + .5) / surech - .5)
        X = (lon / (2 * np.pi) - depart) * source.L - .5
        Y = np.clip((.5 - lat / np.pi) * source.H - .5, 0, source.H - 1)
        X0, Y0 = np.floor(X).astype(np.int64), np.floor(Y).astype(np.int64)
        fx, fy = (X - X0)[..., None].astype(np.float32), (Y - Y0)[..., None].astype(np.float32)
        Xa, Xb, Yb = X0 % source.L, (X0 + 1) % source.L, np.minimum(Y0 + 1, source.H - 1)
        v = lambda y, x: table(source.lire(x, y))
        somme = somme + (v(Y0, Xa) * (1 - fx) + v(Y0, Xb) * fx) * (1 - fy) + (v(Yb, Xa) * (1 - fx) + v(Yb, Xb) * fx) * fy
    return somme / surech ** 2


def jpeg(im, q, **k):
    o = io.BytesIO()
    Image.fromarray(im.squeeze()).save(o, "JPEG", quality=q, optimize=True, **k)
    return o.getvalue()


def srgb(l):
    l = np.clip(l, 0, 1)
    return (np.where(l <= .0031308, l * 12.92, 1.055 * l ** (1 / 2.4) - .055) * 255 + .5).astype(np.uint8)


# Même courbe que la carte de base : `images.py`.
ANCRES = np.array([(0, 0), (2, .003), (5, .008), (11, .017), (22, .026), (36, .043), (42, .058), (71, .11), (111, .18),
                   (138, .24), (159, .30), (180, .37), (199, .45), (207, .49), (225, .70), (240, .90), (255, .97)])
JOUR = np.interp(np.arange(256), ANCRES[:, 0], ANCRES[:, 1]).astype(np.float32)
SOURCES = pathlib.Path(sys.argv[1])
source = None


def preparer(carte):
    global source
    if carte == "jour":
        source = Gibs(SOURCES / "gibs7/jour", "jpeg", False)
    elif carte == "eau":
        source = Gibs(SOURCES / "gibs7/eau", "png", True)
    elif carte == "couleur":
        source = Brut(SOURCES / "lune-couleur.rgb", 13680, 27360, 3, np.uint8, -.5)
    else:
        source = Brut(SOURCES / "ldem_128.img", 23040, 46080, 1, "<i2", 0.0)


def fabriquer(t):
    carte, n, face, ligne, colonne = t
    args = (face, n, ligne, colonne)
    if carte == "jour":
        l = echantillonner(source, lambda o: JOUR[o], *args, 2)
        # Pleine mer : la carte de base dit déjà la même chose.
        if (l.max((0, 1)) - l.min((0, 1))).max() < .004:
            return b""
        return jpeg(srgb(l), 88)
    if carte == "eau":
        l = echantillonner(source, lambda o: (o > 127).astype(np.float32), *args, 2)
        if l.max() - l.min() < .01:
            return b""
        return jpeg((l * 255 + .5).astype(np.uint8), 85)
    if carte == "couleur":
        l = echantillonner(source, lambda o: o.astype(np.float32) / 255, *args, 2)
        return jpeg((np.clip(l, 0, 1) ** 1.4 * 255 + .5).astype(np.uint8), 90, subsampling=0)
    h = echantillonner(source, lambda o: o.astype(np.float32) * .5, *args, 2)[..., 0]
    q = np.rint(h / 2).astype(np.int16)
    d = np.diff(q, axis=1, prepend=np.int16(0)).astype("<i2").tobytes()
    o = np.frombuffer(d, np.uint8).reshape(-1, 2)
    return zlib.compress(o[:, 0].tobytes() + o[:, 1].tobytes(), 9)


if __name__ == "__main__":
    sortie = pathlib.Path(sys.argv[2])
    sortie.mkdir(parents=True, exist_ok=True)
    for carte in sys.argv[3:]:
        if carte == "couleur" and not (SOURCES / "lune-couleur.rgb").exists():
            subprocess.run(["magick", str(SOURCES / "lune-couleur.tif"), "-depth", "8", "rgb:" + str(SOURCES / "lune-couleur.rgb")], check=True)
        a, b = PLANS[carte]
        taches = [(carte, n, f, y, x) for n in range(a, b + 1) for f in FACES for y in range(1 << n) for x in range(1 << n)]
        with cf.ProcessPoolExecutor(5, initializer=preparer, initargs=(carte,)) as p:
            tuiles = []
            for i, o in enumerate(p.map(fabriquer, taches, chunksize=16)):
                tuiles.append(o)
                if i % 500 == 0:
                    print(carte, i, "/", len(taches), sum(map(len, tuiles)) >> 20, "Mio", flush=True)
        tete = b"KTUI" + struct.pack("<5I", 1, COTE, MARGE, a, b - a + 1)
        place, index = len(tete) + 12 * len(tuiles), b""
        for o in tuiles:
            index += struct.pack("<QI", place if o else 0, len(o))
            place += len(o)
        f = sortie / f"{'terre' if carte in ('jour', 'eau') else 'lune'}-{carte}.ktui"
        f.write_bytes(tete + index + b"".join(tuiles))
        print(f, len(tuiles), "tuiles,", sum(map(bool, tuiles)), "présentes,", f.stat().st_size >> 20, "Mio", flush=True)
