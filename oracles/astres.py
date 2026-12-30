"""Tables de référence des astres, indépendantes du code Rust.

    uv run --with spiceypy==6.0.0 --with pyerfa==2.0.1.5 oracles/astres.py <dossier des noyaux> <eopc04.1962-now de l'IERS>

- ephemeride.tsv  : SPICE et le noyau DE440 complet, positions et vitesses barycentriques ;
- vue.tsv         : SPICE, position reçue après le temps de trajet de la lumière ;
- terre.tsv       : ERFA (IAU 2006/2000A) avec les mesures quotidiennes de l'IERS ;
- orientation.tsv : Lune et Soleil par SPICE (pck00010) ;
- aberration.tsv  : ERFA `ab`.
"""
import pathlib, random, sys
import erfa, spiceypy as sp

ICI = pathlib.Path(__file__).parent
noyaux, c04 = map(pathlib.Path, sys.argv[1:3])
for n in ("naif0012.tls", "de440s.bsp", "pck00010.tpc"):
    sp.furnsh(str(noyaux / n))
random.seed(20270101)


def ecrire(nom, entete, lignes):
    (ICI / nom).write_text("".join(f"# {l}\n" for l in entete) + "".join("\t".join(l) + "\n" for l in lignes))
    print(nom, len(lignes))


# Bords de la couverture, bords d'enregistrements (multiples de 4 et 16 jours) et dates au hasard.
et = [-883_612_800, 4_733_510_400, 0, -4_734_072_000 + 345_600 * 13_700, -4_734_072_000 + 1_382_400 * 4_000, 839_818_069]
et += [random.randrange(-883_000_000, 4_733_000_000) + random.randrange(1000) / 1000 for _ in range(200)]
lignes = []
for t in et:
    for corps in (10, 399, 301, 3, 1, 2, 4, 5, 6, 7, 8):
        if corps in (1, 2, 4, 5, 6, 7, 8) and t != et[5] and random.random() > .05:
            continue
        s, _ = sp.spkgeo(corps, t, "J2000", 0)
        lignes.append([str(corps), repr(float(t))] + [repr(float(x) * 1000) for x in s])
ecrire("ephemeride.tsv", [f"{sp.tkvrsn('TOOLKIT')}, de440s.bsp", "corps tdb_s x y z vx vy vz (m, m/s, barycentre du système solaire, J2000)"], lignes)

lignes = []
for t in et[2:]:
    for vu, depuis in ((301, 399), (10, 399), (10, 301), (399, 301)):
        p, lt = sp.spkezp(vu, t, "J2000", "CN", depuis)
        lignes.append([str(vu), str(depuis), repr(float(t))] + [repr(float(x) * 1000) for x in p] + [repr(float(lt))])
ecrire("vue.tsv", ["SPICE, correction CN (temps de trajet, sans aberration)", "corps observateur tdb_s x y z (m) trajet_s"], lignes)

eop = {}
for l in c04.read_text().splitlines():
    if not l.startswith("#"):
        v = l.split()
        eop[round(float(v[4]))] = [float(x) for x in v[5:8]]
AS = 3.141592653589793 / 648000
lignes = []
for _ in range(200):
    mjd = random.randint(41317, max(eop) - 1)
    f = random.choice([0.0, .5, random.random()])
    (xa, ya, ua), (xb, yb, ub) = eop[mjd], eop[mjd + 1]
    ub -= round(ub - ua)  # seconde intercalaire entre les deux jours
    ut1_utc, xp, yp = ua + (ub - ua) * f, xa + (xb - xa) * f, ya + (yb - ya) * f
    a, m, j, _ = erfa.jd2cal(2400000.5, mjd)
    dat = erfa.dat(int(a), int(m), int(j), 0.0)
    tai = (mjd - 51544.5 + f) * 86400 + float(dat)
    jd, t = 2451545.0, tai / 86400
    r = erfa.c2t06a(jd, t + 32.184 / 86400, jd, t + (ut1_utc - float(dat)) / 86400, xp * AS, yp * AS)
    lignes.append([repr(tai), repr(tai + ut1_utc - float(dat)), repr(xp * AS), repr(yp * AS)] + [repr(float(x)) for x in r.flatten()])
ecrire("terre.tsv", [f"ERFA {erfa.__version__} (c2t06a : IAU 2006/2000A), EOP 20 C04", "tai_s ut1_s xp yp (rad) matrice 3×3 par lignes, ICRF vers ITRF"], lignes)
lignes = []
for t in et[2:]:
    tai = float(sp.unitim(t, "ET", "TAI"))
    for corps, axes in ((301, "IAU_MOON"), (10, "IAU_SUN")):
        lignes.append([str(corps), repr(tai)] + [repr(float(x)) for x in sp.pxform("J2000", axes, t).flatten()])
ecrire("orientation.tsv", ["SPICE, pck00010", "corps tai_s matrice 3×3 par lignes, ICRF vers axes du corps"], lignes)

lignes = []
for k in range(60):
    u = [random.gauss(0, 1) for _ in range(3)]; n = sum(x * x for x in u) ** .5; u = [x / n for x in u]
    v = [random.gauss(0, 1) for _ in range(3)]; q = sum(x * x for x in v) ** .5; b = random.choice([1e-4, 2.5e-5, .1])
    v = [x / q * b for x in v]
    # s très grand : ERFA ajoute sinon le potentiel du Soleil, hors du modèle.
    r = erfa.ab(u, v, 1e30, (1 - b * b) ** .5)
    lignes.append([repr(float(x)) for x in (*u, *v, *r)])
ecrire("aberration.tsv", [f"ERFA {erfa.__version__}, ab", "direction(3) vitesse/c(3) direction apparente(3)"], lignes)
