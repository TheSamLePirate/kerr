"""Produit les tables de référence, indépendantes du code Rust.

    uv run --with spiceypy==6.0.0 --with mpmath==1.3.0 oracles/generer.py <naif0012.tls>

- geodesie.tsv : PROJ (`cct +proj=cart +ellps=WGS84`), sens géodésique vers cartésien ;
- temps.tsv    : SPICE du JPL (UTC vers TDB, TT et TAI) ;
- orbite.tsv   : équation de Kepler par éléments orbitaux, 50 chiffres (le noyau utilise les variables universelles).
"""
import hashlib, pathlib, random, subprocess, sys
import mpmath as mp, spiceypy as sp

ICI = pathlib.Path(__file__).parent
tls = pathlib.Path(sys.argv[1])


def ecrire(nom, entete, lignes):
    (ICI / nom).write_text("".join(f"# {l}\n" for l in entete) + "".join("\t".join(l) + "\n" for l in lignes))
    print(nom, len(lignes))


# --- Géodésie
random.seed(20261230)
pts = [(0, 0, 0), (90, 0, 0), (-90, 0, 0), (90, 0, 1234.5), (0, 180, 0), (0, -180, 0), (43.6584, 7.2159, 3.7),
       (45.832622, 6.865175, 4810), (27.988056, 86.925278, 8848.86), (31.5, 35.5, -430.5), (11.35, 142.2, -10935),
       (89.999999, 45, 0), (-89.999999, -135, 10), (51.6, -30, 420000), (0.000001, 179.9999999, 0),
       (-33.9, -179.9999999, 35786000), (12, 34, 384400000)]
pts += [(random.uniform(-90, 90), random.uniform(-180, 180),
         random.choice([random.uniform(-11000, 9000), random.uniform(0, 2e6), random.uniform(0, 4e8)])) for _ in range(300)]
pts = [tuple(float(repr(float(v))) for v in p) for p in pts]
entree = "".join(f"{lon!r} {lat!r} {h!r}\n" for lat, lon, h in pts)
sortie = subprocess.run(["cct", "-d", "9", "+proj=cart", "+ellps=WGS84"], input=entree, capture_output=True, text=True, check=True).stdout
version = subprocess.run(["cs2cs"], capture_output=True, text=True).stderr.splitlines()[0]
lignes = [[repr(v) for v in p] + l.split()[:3] for p, l in zip(pts, sortie.strip().splitlines(), strict=True)]
ecrire("geodesie.tsv", [f"PROJ {version}, cct -d 9 +proj=cart +ellps=WGS84", "latitude_deg longitude_deg hauteur_m x_m y_m z_m"], lignes)

# --- Temps
sp.furnsh(str(tls))
dates = ["1972-01-01T00:00:00", "1972-06-30T23:59:60", "1972-07-01T00:00:00", "1999-12-31T23:59:59", "2000-01-01T11:58:55.816",
         "2000-01-01T12:00:00", "2016-12-31T23:59:59", "2016-12-31T23:59:60", "2017-01-01T00:00:00", "2026-08-12T17:46:00",
         "2026-12-30T21:00:00", "2067-01-01T00:00:00", "2100-02-28T23:59:59", "2100-03-01T00:00:00"]
for _ in range(150):
    dates.append(f"{random.randint(1972, 2149)}-{random.randint(1, 12):02}-{random.randint(1, 28):02}T{random.randint(0, 23):02}:{random.randint(0, 59):02}:{random.randint(0, 59):02}")
lignes = []
for d in dates:
    et = sp.str2et(d)
    lignes.append([d] + [repr(sp.unitim(et, "ET", e)) for e in ("TAI", "TDT")] + [repr(et)])
ecrire("temps.tsv", [f"{sp.tkvrsn('TOOLKIT')}, naif0012.tls sha256 {hashlib.sha256(tls.read_bytes()).hexdigest()}",
                     "utc tai_s tt_s tdb_s (secondes depuis 2000-01-01 12:00:00 de chaque échelle)"], lignes)

# --- Problème à deux corps
mp.mp.dps = 50
MU = mp.mpf("3.986004418e14")
V = mp.matrix


def dot(a, b): return sum(x * y for x, y in zip(a, b))
def cross(a, b): return V([a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]])


def propager(r0, v0, t):
    r0, v0 = V(r0), V(v0)
    r = mp.sqrt(dot(r0, r0)); h = cross(r0, v0)
    e = cross(v0, h) / MU - r0 / r
    ecc = mp.sqrt(dot(e, e)); a = 1 / (2 / r - dot(v0, v0) / MU)
    P = e / ecc if ecc > mp.mpf(10) ** -30 else r0 / r
    W = h / mp.sqrt(dot(h, h)); Q = cross(W, P)
    x, y = dot(r0, P), dot(r0, Q)
    if ecc < 1:
        n = mp.sqrt(MU / a ** 3); b = a * mp.sqrt(1 - ecc ** 2)
        E0 = mp.atan2(y / b, x / a + ecc)
        M = E0 - ecc * mp.sin(E0) + n * t
        k = mp.floor((M + mp.pi) / (2 * mp.pi)); M -= 2 * mp.pi * k
        lo, hi = -mp.pi - 1, mp.pi + 1
        for _ in range(180):
            m = (lo + hi) / 2
            if m - ecc * mp.sin(m) < M: lo = m
            else: hi = m
        E = (lo + hi) / 2; c, s = mp.cos(E), mp.sin(E); d = n / (1 - ecc * c)
        X, Y, VX, VY = a * (c - ecc), b * s, -a * s * d, b * c * d
    else:
        n = mp.sqrt(MU / (-a) ** 3); b = -a * mp.sqrt(ecc ** 2 - 1)
        H0 = mp.asinh(y / b); M = ecc * mp.sinh(H0) - H0 + n * t
        lo, hi = mp.mpf(-60), mp.mpf(60)
        for _ in range(180):
            m = (lo + hi) / 2
            if ecc * mp.sinh(m) - m < M: lo = m
            else: hi = m
        H = (lo + hi) / 2; c, s = mp.cosh(H), mp.sinh(H); d = n / (ecc * c - 1)
        X, Y, VX, VY = a * (c - ecc), b * s, a * s * d, b * c * d
    return list(P * X + Q * Y) + list(P * VX + Q * VY)


cas = [((6798137., 0., 0.), (0., 4760., 6010.), t) for t in (0., 1., 600., 5576., 86400., 864000., -3600.)]
cas += [((6578137., 0., 0.), (0., 10200., 0.), t) for t in (100., 3600., 400000.)]              # très excentrique
cas += [((6678137., 0., 0.), (0., 11200., 1500.), t) for t in (60., 3600., 86400., 2592000., -7200.)]  # hyperbole
cas += [((7000000., 0., 0.), (0., float(mp.sqrt(2 * MU / 7000000)) * (1 + k), 0.), 50000.) for k in (-1e-9, 1e-9)]  # presque parabole
cas += [((42164000., 100., -50.), (0.3, 3074.66, 1.), 86164.)]
for _ in range(60):
    u = [random.gauss(0, 1) for _ in range(3)]; n = sum(x * x for x in u) ** .5; R = random.uniform(6.6e6, 5e7)
    w = [random.gauss(0, 1) for _ in range(3)]; q = sum(x * x for x in w) ** .5; S = (2 * 3.986e14 / R) ** .5 * random.uniform(.5, 1.4)
    cas.append((tuple(x / n * R for x in u), tuple(x / q * S for x in w), random.uniform(-2e5, 2e5)))
lignes = [[repr(x) for x in (*r, *v, t)] + [mp.nstr(x, 20) for x in propager(r, v, mp.mpf(t))] for r, v, t in cas]
ecrire("orbite.tsv", ["mpmath 50 chiffres, mu = 3.986004418e14 m3/s2", "x y z vx vy vz t -> x y z vx vy vz (m, m/s, s)"], lignes)
