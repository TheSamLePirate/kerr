"""Récolte à l'IGN ce qui manque à un lieu : relief LiDAR HD, sur sa grille native, et photographies.

    python contenu/fabrique/recolter.py <travail> <sud> <ouest> <nord> <est> lidar <niveau> | photo <niveau>

Écrit dans `<travail>/recolte`, lu par `lieu.py`. Reprend où elle s'est arrêtée : une réponse sur le disque n'est jamais redemandée,
une absence non plus (`absentes.tsv`).

Le service d'images de l'IGN copie le point le plus proche de sa grille, en degrés : `180 / 256 / 2^niveau` par point. Demandée calée
dessus, l'image est la donnée elle-même. Demandée autrement, chaque point saute d'un demi-pas : des hachures sur toutes les pentes.

Service partagé : six connexions au plus. Sur un refus, une minute d'arrêt ou plus, puis trois. Au troisième, tout s'arrête.
Relief LiDAR HD et BD ORTHO, © IGN, Licence Ouverte 2.0.
"""
import collections, concurrent.futures as cf, math, os, pathlib, sys, threading, time, urllib.error, urllib.request, zlib
import numpy as np

TRAVAIL = pathlib.Path(sys.argv[1])
SUD, OUEST, NORD, EST = map(float, sys.argv[2:6])
QUOI, NIVEAU = sys.argv[6], int(sys.argv[7])
RECOLTE = TRAVAIL / "recolte"
# Points par côté d'une image de relief.
BLOC = 1024
LIDAR, PHOTO = "IGNF_LIDAR-HD_MNT_ELEVATION.ELEVATIONGRIDCOVERAGE.WGS84G", "ORTHOIMAGERY.ORTHOPHOTOS"

verrou, refus, pause = threading.Lock(), [0], [0.0]
# Ce que dit le service quand il n'a rien : à lire, pour ne pas prendre un refus pour un trou.
raisons = collections.Counter()
places = threading.Semaphore(6)


def demander(url):
    """Corps et type de la réponse. `None` : absente."""
    while True:
        time.sleep(max(0, pause[0] - time.time()))
        if refus[0] >= 3:
            raise SystemExit("trois refus : on arrête")
        with places:
            try:
                r = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "fetch/1.0"}), timeout=60)
                return r.read(), r.headers.get("Content-Type", "")
            except urllib.error.HTTPError as e:
                corps = e.read(4000).decode("utf-8", "replace")
                # Trop de demandes à la fois : le service de relief ne dit pas 429, il dit que sa couche n'existe pas. Une panne passagère
                # (502, 504) demande la même pause.
                debit = e.code in (429, 502, 503, 504) or e.code == 400 and "LayerNotDefined" in corps
                if e.code in (400, 404) and not debit:
                    with verrou:
                        raisons[(e.code, " ".join(corps.split())[-160:])] += 1
                    return None
                if not debit:
                    raise
                with verrou:
                    if time.time() > pause[0]:
                        refus[0] += 1
                        pause[0] = time.time() + max(60, int(e.headers.get("Retry-After") or 0))
                        print("refus", e.code, "pause", round(pause[0] - time.time()), "s", flush=True)
                        # Trois connexions de moins, pour de bon.
                        if refus[0] == 1:
                            for _ in range(3):
                                places.acquire(blocking=False)


def lidar(b):
    i, j = b
    d = 180 / 256 / 2 ** NIVEAU
    o, n = -180 + i * BLOC * d, 90 - j * BLOC * d
    cote = BLOC * d
    r = demander("https://data.geopf.fr/wms-r?SERVICE=WMS&VERSION=1.3.0&REQUEST=GetMap&LAYERS=" + LIDAR + "&STYLES=&CRS=EPSG:4326"
                 f"&BBOX={n - cote:.12f},{o:.12f},{n:.12f},{o + cote:.12f}&WIDTH={BLOC}&HEIGHT={BLOC}&FORMAT=image/x-bil;bits=32")
    if r is None:
        return None
    if len(r[0]) != 4 * BLOC * BLOC or "bil" not in r[1]:
        raise ValueError(f"réponse inattendue : {r[1]} {len(r[0])} octets")
    h = np.frombuffer(r[0], "<f4").reshape(BLOC, BLOC)
    bon = (h > -400) & (h < 4900)
    if not bon.any():
        return None
    # Au centimètre, bien sous le bruit du relevé. Les trous portent le plus petit entier.
    c = np.where(bon, np.rint(h * 100), -2 ** 31).astype("<i4")
    return zlib.compress(np.diff(c, axis=1, prepend=np.int32(0)).astype("<i4").tobytes(), 6)


def photo(b):
    x, y = b
    r = demander("https://data.geopf.fr/wmts?SERVICE=WMTS&REQUEST=GetTile&VERSION=1.0.0&LAYER=" + PHOTO + "&STYLE=normal&TILEMATRIXSET=PM"
                 f"&TILEMATRIX={NIVEAU}&TILEROW={y}&TILECOL={x}&FORMAT=image/jpeg")
    if r is None:
        return None
    if r[0][:2] != b"\xff\xd8" or r[0][-2:] != b"\xff\xd9":
        raise ValueError(f"réponse inattendue : {r[1]} {len(r[0])} octets")
    return r[0]


def voulus():
    if QUOI == "lidar":
        d = 180 / 256 / 2 ** NIVEAU * BLOC
        return [(i, j) for j in range(int((90 - NORD) / d), int((90 - SUD) / d) + 1) for i in range(int((OUEST + 180) / d), int((EST + 180) / d) + 1)]
    n = 1 << NIVEAU
    y = lambda la: int((.5 - math.asinh(math.tan(math.radians(la))) / 2 / math.pi) * n)
    deja = {tuple(map(int, l.split("\t")[2:4])) for l in open(TRAVAIL / "catalogue.tsv") if l.startswith(f"{PHOTO}\t{NIVEAU}\t")}
    return [(i, j) for j in range(y(NORD), y(SUD) + 1) for i in range(int((OUEST / 360 + .5) * n), int((EST / 360 + .5) * n) + 1) if (i, j) not in deja]


if __name__ == "__main__":
    ou = RECOLTE / QUOI / str(NIVEAU)
    ou.mkdir(parents=True, exist_ok=True)
    liste = RECOLTE / "absentes.tsv"
    absentes = {tuple(l.split()) for l in open(liste)} if liste.exists() else set()
    reste = [b for b in voulus() if not (ou / f"{b[0]}-{b[1]}").exists() and (QUOI, str(NIVEAU), str(b[0]), str(b[1])) not in absentes]
    print(QUOI, NIVEAU, len(reste), "à demander", flush=True)
    faites = manquantes = octets = 0
    fin = time.time() + float(os.environ.get("KERR_MINUTES", 30)) * 60

    def une(b):
        return None if time.time() > fin else (b, {"lidar": lidar, "photo": photo}[QUOI](b))

    with cf.ThreadPoolExecutor(6) as p, open(liste, "a") as a:
        for r in p.map(une, reste):
            if r is None:
                continue
            (i, j), o = r
            if o is None:
                manquantes += 1
                print(QUOI, NIVEAU, i, j, file=a, flush=True)
                continue
            essai = ou / f".{i}-{j}"
            essai.write_bytes(o)
            essai.rename(ou / f"{i}-{j}")
            faites, octets = faites + 1, octets + len(o)
            if faites % 200 == 0:
                print(faites, "reçues", octets >> 20, "Mio", flush=True)
    print(QUOI, NIVEAU, faites, "reçues,", manquantes, "absentes,", refus[0], "refus,", octets >> 20, "Mio", flush=True)
    if faites + manquantes < len(reste):
        print("ARRÊT À L'HEURE DITE :", len(reste) - faites - manquantes, "restent, à relancer", flush=True)
    for (code, texte), n in raisons.most_common(3):
        print(n, "fois", code, texte)
