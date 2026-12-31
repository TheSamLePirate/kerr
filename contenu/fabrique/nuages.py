"""Nuages mesurés d'une journée : couverture, sommet, base et épaisseur optique, en cartes de cube.

    uv run --with numpy==2.4.0 --with scipy --with pillow==12.1.0 --with h5py contenu/fabrique/nuages.py 2026-10-02 <dossier de sortie> [heures UTC, début-fin]

Source : produits de nuages VIIRS à 750 m des satellites NOAA-20 et NOAA-21 (NOAA, ouverts, lus par plages dans leurs
dépôts publics). Chaque lieu est vu vers 13 h 30, heure locale : le visible y mesure l'épaisseur partout où il fait jour.
Deux satellites à cinquante minutes l'un de l'autre se partagent les orbites, donc chacun ne sert que près de sa trace. Aux
raccords, le ciel a bougé d'une heure : un fondu étroit les adoucit.

Les nuages d'eau minces lus comme une nappe sont rendus en cumulus épars de même éclat, et une base inconnue vient de
l'épaisseur optique : méthode de sat-clouds-lab (`vertical.py`, Sam, décembre 2026).

Sortie, une image grise par face. `forme/<face>.jpg` : couverture en haut, sommet en bas (0 à 18 km). `matiere/<face>.jpg` :
base en haut (0 à 18 km), part de lumière renvoyée en bas, τ / (9 + τ) pour une épaisseur optique τ. C'est cette part qui se
moyenne : la moyenne des logarithmes de τ assombrissait un mélange de voiles et de tours. Sommet, base et épaisseur se
prolongent doucement là où le ciel est clair, pour que les lectures entre points restent justes au bord des nuages.

Ces hauteurs se comptent depuis la mer. La base est surtout une estimation : sur les hauts plateaux, une sur dix tombait sous le sol,
et le nuage cachait son ombre. Elle remonte au-dessus du sol moyen, et le sommet d'autant. Sur des cartes déjà faites :

    python contenu/fabrique/nuages.py --sol contenu/terre/nuages
"""
import bisect, concurrent.futures, datetime, gzip, pathlib, re, struct, sys, time, urllib.parse, urllib.request, zlib
import numpy as np

SATELLITES = {"n20": "noaa-nesdis-n20-pds", "n21": "noaa-nesdis-n21-pds"}
PRODUITS = {"CloudHeight": ["Latitude", "Longitude", "Latitude_Pc", "Longitude_Pc", "CldTopHght", "CldOptDpth"],
            "CloudMask": ["CloudMaskBinary"], "CloudPhase": ["CloudPhase"], "CloudDCOMP": ["CloudMicroVisOD"],
            "CloudBase": ["CldBaseHght"]}
FACES = ["xp", "xm", "yp", "ym", "zp", "zm"]
N = 4096
PLAFOND = 18000.0
# Épaisseur optique d'un cumulus de beau temps.
CUMULUS = 8.0
# Vide sous la base d'un nuage au-dessus des terres [m] : celui d'un cumulus de beau temps, au plus bas.
VIDE = 500.0


def lire(url, plage=None):
    for essai in range(5):
        try:
            r = urllib.request.Request(url, headers={"User-Agent": "kerr-fabrique/1"} | ({"Range": f"bytes={plage[0]}-{plage[1] - 1}"} if plage else {}))
            return urllib.request.urlopen(r, timeout=60).read()
        except Exception:
            if essai == 4:
                raise
            time.sleep(2 ** essai)


class Distant:
    """Fichier lu par blocs à travers le réseau."""

    def __init__(self, url, bloc=1 << 18):
        self.url, self.place, self.bloc, self.lus = url, 0, bloc, {}
        r = urllib.request.Request(url, method="HEAD", headers={"User-Agent": "kerr-fabrique/1"})
        self.taille = int(urllib.request.urlopen(r, timeout=60).headers["Content-Length"])

    def seekable(self):
        return True

    readable = seekable

    def tell(self):
        return self.place

    def seek(self, n, depuis=0):
        self.place = n + (0, self.place, self.taille)[depuis]
        return self.place

    def read(self, n=-1):
        fin = self.taille if n < 0 else min(self.taille, self.place + n)
        o = bytearray()
        while self.place < fin:
            i = self.place // self.bloc
            if i not in self.lus:
                self.lus[i] = lire(self.url, (i * self.bloc, min(self.taille, (i + 1) * self.bloc)))
            a = self.place - i * self.bloc
            o += self.lus[i][a:a + fin - self.place]
            self.place = min(fin, (i + 1) * self.bloc)
        return bytes(o)

    def readinto(self, b):
        d = self.read(len(b))
        b[:len(d)] = d
        return len(d)


def champs(url, noms):
    """Ces grandeurs d'un fichier HDF5 distant, sans télécharger le reste. Manque ou remplissage : NaN."""
    import h5py
    with h5py.File(Distant(url), "r") as h:
        plans = {}
        for n in noms:
            d = h[n]
            plans[n] = (d.shape, d.chunks, d.dtype, d.shuffle, d.compression, [d.id.get_chunk_info(i) for i in range(d.id.get_num_chunks())])
    morceaux = []
    for a, b in sorted((c.byte_offset, c.byte_offset + c.size) for p in plans.values() for c in p[5]):
        if morceaux and a - morceaux[-1][1] < 1 << 16:
            morceaux[-1][1] = max(b, morceaux[-1][1])
        else:
            morceaux.append([a, b])
    with concurrent.futures.ThreadPoolExecutor(6) as x:
        blocs = list(x.map(lambda m: lire(url, m), morceaux))
    debuts = [m[0] for m in morceaux]
    sortie = {}
    for n, (forme, taille, genre, brasse, compression, infos) in plans.items():
        v = np.full(forme, np.nan, np.float32)
        for c in infos:
            i = bisect.bisect_right(debuts, c.byte_offset) - 1
            brut = blocs[i][c.byte_offset - debuts[i]:][:c.size]
            if compression == "gzip" and not c.filter_mask & (2 if brasse else 1):
                brut = zlib.decompress(brut)
            if brasse:
                brut = np.frombuffer(brut, np.uint8).reshape(genre.itemsize, -1).T.tobytes()
            y, x = c.chunk_offset
            t = np.frombuffer(brut, genre).reshape(taille)[:forme[0] - y, :forme[1] - x]
            v[y:y + t.shape[0], x:x + t.shape[1]] = t
        v[v <= (-127 if genre.itemsize == 1 else -900)] = np.nan
        sortie[n] = v
    return sortie


def soleil(lat, lon, t):
    """Sinus de la hauteur du Soleil, à un demi-degré près."""
    j = (t - datetime.datetime(2000, 1, 1, 12, tzinfo=datetime.UTC)).total_seconds() / 86400
    g = np.radians(357.528 + .9856003 * j)
    l = np.radians(280.46 + .9856474 * j + 1.915 * np.sin(g) + .02 * np.sin(2 * g))
    e = np.radians(23.439)
    dec, ad = np.arcsin(np.sin(e) * np.sin(l)), np.arctan2(np.cos(e) * np.sin(l), np.cos(l))
    h = np.radians(280.46062 + 360.98564737 * j) + np.radians(lon) - ad
    la = np.radians(lat)
    return np.sin(la) * np.sin(dec) + np.cos(la) * np.cos(dec) * np.cos(h)


def case(lat, lon):
    """Rang du point de cube où tombe un lieu. Direction : normale géodésique."""
    la, lo = np.radians(lat), np.radians(lon)
    v = np.stack([np.cos(la) * np.cos(lo), np.cos(la) * np.sin(lo), np.sin(la)])
    axe = np.abs(v).argmax(0)
    x, y, z = v
    face = 2 * axe + (np.take_along_axis(v, axe[None], 0)[0] < 0)
    s = np.choose(face, [-z, z, x, x, x, -x])
    t = np.choose(face, [-y, -y, z, -z, -y, -y])
    m = np.abs(v).max(0)
    i = lambda a: np.clip(((a / m + 1) / 2 * N).astype(np.int64), 0, N - 1)
    return face * N * N + i(t) * N + i(s)


def angle_vue(colonnes):
    """Angle au sol entre la verticale et le satellite, d'après la place dans la ligne balayée (±56,28° à 829 km)."""
    a = np.radians(np.linspace(-56.28, 56.28, colonnes))
    return np.degrees(np.arcsin(np.minimum((6371 + 829) / 6371 * np.sin(np.abs(a)), 1)))


def grain(adresses, t):
    """Un morceau d'orbite de 85 s, ramené aux points de cube qu'il touche."""
    h = champs(adresses["CloudHeight"], PRODUITS["CloudHeight"])
    lat, lon = h["Latitude"], h["Longitude"]
    ok = np.isfinite(lat) & np.isfinite(lon)
    mu = soleil(np.nan_to_num(lat), np.nan_to_num(lon), t)
    # La nuit ne sert que là où le jour n'est jamais venu : près du pôle dans l'ombre.
    if not ok.any() or (mu[ok].max() < .05 and np.abs(lat[ok]).max() < 70):
        return None
    for p in ("CloudMask", "CloudPhase", "CloudDCOMP", "CloudBase"):
        h |= champs(adresses[p], PRODUITS[p]) if p in adresses else {n: np.full(lat.shape, np.nan, np.float32) for n in PRODUITS[p]}
    masque, sommet, phase = h["CloudMaskBinary"], h["CldTopHght"], h["CloudPhase"]
    ok &= np.isfinite(masque)
    nuage = ok & (masque > .5)
    connu = nuage & (sommet > 0)
    # Le nuage est là où il est, pas là où son image se projette au sol.
    decale = connu & np.isfinite(h["Latitude_Pc"]) & np.isfinite(h["Longitude_Pc"])
    lat, lon = np.where(decale, h["Latitude_Pc"], lat), np.where(decale, h["Longitude_Pc"], lon)
    tau = h["CloudMicroVisOD"]
    tau = np.where(np.isfinite(tau) & (tau > 0) & (mu > .1), tau, h["CldOptDpth"])
    glace = np.isfinite(phase) & (phase >= 4)
    tau = np.clip(np.where(np.isfinite(tau) & (tau > 0), tau, np.where(sommet > 7000, 3, 8)), .1, 300)
    # Cumulus trop petits pour un point de 750 m : même éclat, mais en touffes épaisses et espacées.
    eclat = lambda x: .15 * x / (2 + .15 * x)
    mince = connu & ~glace & (sommet < 5000) & (tau < CUMULUS)
    part = np.where(mince, eclat(tau) / eclat(CUMULUS), 1) * nuage
    tau = np.where(mince, CUMULUS, tau)
    # Base mesurée, sinon tirée de l'eau que demande cette épaisseur : adiabatique à 0,4 pour l'eau, statistique pour la glace.
    eau = 5 / 9 * 1000 * tau * 12e-6
    profond = np.where(glace, 1200 + 700 * np.log1p(tau), np.sqrt(2 * eau / (.4 * np.clip(2.2e-6 - 2e-10 * np.nan_to_num(sommet), 6e-7, 2.2e-6))))
    base = np.where(np.isfinite(h["CldBaseHght"]) & (h["CldBaseHght"] >= 0), h["CldBaseHght"], sommet - profond)
    base = np.clip(base, 0, np.maximum(sommet - 250, 0))
    vue = np.broadcast_to(angle_vue(lat.shape[1]), lat.shape)
    poids = np.exp(-vue / 1.5) * np.where(mu > .1, 1, np.where(mu > .02, 1e-3, 1e-6))
    c = case(np.nan_to_num(lat), np.nan_to_num(lon))
    cases, rang = np.unique(c[ok], return_inverse=True)
    somme = lambda v, m: np.bincount(rang, np.where(m, v, 0)[ok], len(cases))
    p = poids * np.where(connu, part, 0)
    return cases, np.stack([somme(poids, ok), somme(poids * part, ok), somme(p, connu), somme(p * np.nan_to_num(sommet), connu),
                            somme(p * np.nan_to_num(base), connu), somme(p * tau / (9 + tau), connu)])


def prolonger(v, w):
    """Remplit les cases sans poids par leurs voisines, de proche en proche, en repassant par des images réduites."""
    niveaux = [(v * w, w)]
    while niveaux[-1][0].shape[0] > 4:
        a, b = (x.reshape(x.shape[0] // 2, 2, -1, 2).sum((1, 3)) for x in niveaux[-1])
        # Assez de matière : le poids sature, et un bord faible ne l'emporte pas sur l'intérieur.
        k = np.minimum(1, 1 / np.maximum(b, 1e-30))
        niveaux.append((a * k, b * k))
    a, b = niveaux[-1]
    r = np.where(b > 0, a / np.maximum(b, 1e-30), 0)
    for a, b in reversed(niveaux[:-1]):
        n = r.shape[0]
        i = np.clip((np.arange(2 * n) - .5) / 2, 0, n - 1)
        j = np.minimum(i.astype(int), n - 2)
        f = (i - j).astype(np.float32)
        g = r[j] * (1 - f[:, None]) + r[j + 1] * f[:, None]
        g = g[:, j] * (1 - f) + g[:, j + 1] * f
        k = np.minimum(b, 1)
        r = np.where(b > 0, a / np.maximum(b, 1e-30), 0) * k + g * (1 - k)
    return r.astype(np.float32)


def sol_moyen(face, n):
    """Hauteur moyenne du sol sur 25 km [m], sur une face de cube. Plus fin, les nuages onduleraient avec les vallées ; un sommet isolé
    perce la couche. La mer compte pour zéro."""
    o = gzip.decompress((pathlib.Path(__file__).parents[1] / "terre/relief.elv").read_bytes())
    magie, large, haut, _ = struct.unpack("<4s3I", o[:16])
    assert magie == b"ELV1"
    q = np.frombuffer(o, np.uint8, offset=16).astype(np.uint16)
    h = np.maximum(np.cumsum((q[:large * haut] | q[large * haut:] << 8).view(np.int16).reshape(haut, large), 1, np.int16), 0).astype(np.float32)
    h = sum(np.roll(h, k, 1) for k in range(-2, 3)) / 5
    h = sum(np.pad(h, ((2, 2), (0, 0)), "edge")[k:haut + k] for k in range(5)) / 5
    s, t = np.meshgrid(*[(np.arange(n) + .5) * 2 / n - 1] * 2)
    u = np.ones_like(s)
    a, b, c = {"xp": (u, -t, -s), "xm": (-u, -t, s), "yp": (s, u, t), "ym": (s, -u, -t), "zp": (s, -t, u), "zm": (-s, -t, -u)}[face]
    x = (np.arctan2(b, a) / (2 * np.pi) + .5) * large - .5
    y = np.clip((.5 - np.arcsin(c / np.sqrt(a * a + b * b + c * c)) / np.pi) * haut - .5, 0, haut - 1.001)
    i, j = np.floor(x).astype(int), y.astype(int)
    fx, fy = x - i, y - j
    return (h[j, i % large] * (1 - fx) + h[j, (i + 1) % large] * fx) * (1 - fy) + (h[j + 1, i % large] * (1 - fx) + h[j + 1, (i + 1) % large] * fx) * fy


def relever(face, sommet, base, part):
    """Sommet et base [m], remontés là où la base serait trop près du sol. `part` : lumière renvoyée."""
    # L'épaisseur que le moteur prête au nuage (`interpreter`, `nuages.wgsl`) : sa base à lui est parfois plus basse.
    corps = np.clip(100 * np.sqrt(9 * part / np.maximum(1 - part, .01)), 250, 700)
    s = np.maximum(sommet, corps + 150)
    b = np.maximum(np.minimum(base, s - corps), 0)
    sol = sol_moyen(face, len(base))
    monte = np.clip(sol + np.minimum(sol, VIDE) - b, 0, np.maximum(PLAFOND - s, 0))
    print(face, "nuages relevés :", round(100 * float((monte > 50).mean()), 1), "% des cases", flush=True)
    return np.where(monte > 0, s + monte, sommet), np.where(monte > 0, b + monte, base)


def ecrire(sortie, face, couverture, sommet, base, part):
    from PIL import Image
    octet = lambda v: (np.clip(v, 0, 1) * 255 + .5).astype(np.uint8)
    for dossier, haut, bas in (("forme", couverture, sommet / PLAFOND), ("matiere", base / PLAFOND, part)):
        f = sortie / dossier / f"{face}.jpg"
        f.parent.mkdir(parents=True, exist_ok=True)
        Image.fromarray(np.concatenate([octet(haut), octet(bas)])).save(f, quality=88, optimize=True)
        print(f, f.stat().st_size, flush=True)


def doubler(a):
    return np.repeat(np.repeat(a, 2, 0), 2, 1)


def terminer(sortie, face, couverture, sommet, base, part):
    """Sommet en pleine finesse, base et part en demi : le même relèvement pour les deux."""
    demi = sommet.reshape(len(base), 2, len(base), 2).mean((1, 3))
    haut, base = relever(face, demi, base, part)
    ecrire(sortie, face, couverture, sommet + doubler(haut - demi), base, part)


def reprendre(dossier):
    """Relève des cartes déjà faites."""
    from PIL import Image
    for face in FACES:
        f, m = (np.asarray(Image.open(dossier / d / f"{face}.jpg").convert("L"), np.float32) / 255 for d in ("forme", "matiere"))
        n, k = f.shape[1], m.shape[1]
        terminer(dossier, face, f[:n], f[n:] * PLAFOND, m[:k] * PLAFOND, m[k:])


def adresses(jour):
    trouves = {}
    for satellite, depot in SATELLITES.items():
        for produit in PRODUITS:
            u = f"https://{depot}.s3.amazonaws.com/"
            suite = ""
            while True:
                x = lire(f"{u}?list-type=2&prefix=VIIRS-JRR-{produit}/{jour:%Y/%m/%d}/{suite}").decode()
                for k in re.findall(r"<Key>([^<]+)", x):
                    trouves.setdefault((satellite, re.search(r"_s(\d{14})", k)[1]), {})[produit] = u + k
                m = re.search(r"<NextContinuationToken>([^<]+)", x)
                if not m:
                    break
                suite = "&continuation-token=" + urllib.parse.quote(m[1])
    return sorted((k, v) for k, v in trouves.items() if "CloudHeight" in v and "CloudMask" in v)


def main():
    from scipy.ndimage import gaussian_filter
    jour, sortie = datetime.date.fromisoformat(sys.argv[1]), pathlib.Path(sys.argv[2])
    heures = [float(x) for x in (sys.argv[3] if len(sys.argv) > 3 else "0-24").split("-")]
    liste = [(datetime.datetime.strptime(k[1], "%Y%m%d%H%M%S").replace(tzinfo=datetime.UTC), v) for k, v in adresses(jour)]
    liste = [(t, v) for t, v in liste if heures[0] <= t.hour + t.minute / 60 < heures[1]]
    print(len(liste), "morceaux d'orbite", flush=True)
    total = np.zeros((6, 6 * N * N), np.float32)
    faits = vides = rates = 0
    # Peu de morceaux en attente à la fois : la mémoire reste bornée.
    with concurrent.futures.ProcessPoolExecutor(6) as x:
        for debut in range(0, len(liste), 48):
            for f in concurrent.futures.as_completed([x.submit(grain, v, t) for t, v in liste[debut:debut + 48]]):
                try:
                    r = f.result()
                except Exception as e:
                    rates += 1
                    print("raté :", repr(e)[:200], flush=True)
                    continue
                if r is None:
                    vides += 1
                    continue
                faits += 1
                for k in range(6):
                    total[k, r[0]] += r[1][k].astype(np.float32)
            print(f"{debut + 48} : {faits} pris, {vides} de nuit, {rates} ratés", flush=True)
    if rates > len(liste) // 50:
        sys.exit("trop de morceaux ratés")
    for i, face in enumerate(FACES):
        w, wc, wn, ws, wb, wt = total[:, i * N * N:(i + 1) * N * N].reshape(6, N, N).astype(np.float64)
        vu = w > 0
        print(face, "vu", round(float(vu.mean()), 4), "couverture", round(float((wc / np.maximum(w, 1e-30))[vu].mean()) if vu.any() else 0, 3), flush=True)
        couverture = np.clip(prolonger(wc / np.maximum(w, 1e-30), vu.astype(np.float64)), 0, 1)
        force = np.where(vu, np.clip(wn / np.maximum(w, 1e-30), 0, 1), 0)
        grandeur = lambda s: prolonger(s / np.maximum(wn, 1e-30), force)
        sommet, base, tau = grandeur(ws), grandeur(wb), grandeur(wt)
        # Un point par case bruite le sommet : le lissage reste sous la finesse de l'image.
        sommet = gaussian_filter(sommet, .6, mode="nearest")
        base = np.minimum(base, sommet - 200)
        demi = lambda v: v.reshape(N // 2, 2, N // 2, 2).mean((1, 3))
        terminer(sortie, face, couverture, sommet, demi(base), demi(tau))


if __name__ == "__main__":
    reprendre(pathlib.Path(sys.argv[2])) if sys.argv[1] == "--sol" else main()
