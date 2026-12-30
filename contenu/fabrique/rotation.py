"""Écrit `crates/monde/src/rotation_terre.rs` : nutation IAU 2000B et rotation mesurée de la Terre.

    uv run contenu/fabrique/rotation.py <nut00b.c d'ERFA 2.0.1> <eopc04.1962-now de l'IERS>

- https://raw.githubusercontent.com/liberfa/erfa/v2.0.1/src/nut00b.c (BSD-3-Clause, voir AVIS-TIERS.md)
- https://hpiers.obspm.fr/iers/eop/eopc04/eopc04.1962-now (EOP 20 C04)
"""
import pathlib, re, sys

PAS = 10
nut, c04 = map(pathlib.Path, sys.argv[1:3])
bloc = nut.read_text().split("x[] = {", 1)[1].split("};", 1)[0]
termes = [[float(v) for v in re.sub(r"\s", "", t).split(",")] for t in re.findall(r"\{([^{}]*)\}", bloc)]
assert len(termes) == 77 and all(len(t) == 11 for t in termes)

SAUTS = [(41317, 10), (41499, 11), (41683, 12), (42048, 13), (42413, 14), (42778, 15), (43144, 16), (43509, 17), (43874, 18), (44239, 19),
         (44786, 20), (45151, 21), (45516, 22), (46247, 23), (47161, 24), (47892, 25), (48257, 26), (48804, 27), (49169, 28), (49534, 29),
         (50083, 30), (50630, 31), (51179, 32), (53736, 33), (54832, 34), (56109, 35), (57204, 36), (57754, 37)]
jours = {}
for l in c04.read_text().splitlines():
    if l.startswith("#"):
        continue
    v = l.split()
    mjd = round(float(v[4]))
    if mjd >= 41317:
        dat = max(d for m, d in SAUTS if m <= mjd)
        jours[mjd] = (float(v[7]) - dat, float(v[5]), float(v[6]))
dernier = max(jours)
points = list(range(41317, dernier + 1, PAS))
rangs = [(round(jours[m][0] * 1e5), round(jours[m][1] * 1e3), round(jours[m][2] * 1e3)) for m in points]
pire = [0.0] * 3
for m in jours:
    i, f = divmod(m - 41317, PAS)
    if i + 1 < len(rangs):
        for k, u in enumerate((1e-5, 1e-3, 1e-3)):
            pire[k] = max(pire[k], abs((rangs[i][k] * (1 - f / PAS) + rangs[i + 1][k] * f / PAS) * u - jours[m][k]))
print(len(rangs), "points, dernier MJD", points[-1], "; interpolation : UT1", pire[0], "s, pôle", pire[1:], "secondes d'arc")

r = ["// Écrit par contenu/fabrique/rotation.py. Ne pas modifier à la main.\n",
     "//! Tables de la rotation de la Terre : nutation IAU 2000B (ERFA) et mesures de l'IERS (EOP 20 C04).\n",
     "/// l, l', F, D, Ω, puis longitude (sin, t·sin, cos) et obliquité (cos, t·cos, sin), en 0,1 µas.",
     "#[rustfmt::skip]\npub(crate) static NUTATION: [([i8; 5], [f64; 6]); 77] = ["]
r += [f"    ({[int(v) for v in t[:5]]}, {t[5:]})," for t in termes]
r += ["];\n", f"pub(crate) const MJD_PREMIER: i64 = 41_317;\npub(crate) const PAS_JOURS: i64 = {PAS};",
      f"// Entre deux points, écart maximal aux valeurs quotidiennes publiées : {pire[0] * 1000:.1f} ms.",
      "/// UT1 − TAI [10 µs], pôle x et y [millisecondes d'arc], à 0 h UTC.", f"#[rustfmt::skip]\npub(crate) static MESURES: [(i32, i16, i16); {len(rangs)}] = ["]
r += ["    " + " ".join(f"({a}, {b}, {c})," for a, b, c in rangs[i:i + 6]) for i in range(0, len(rangs), 6)]
r += ["];"]
f = pathlib.Path(__file__).parents[2] / "crates/monde/src/rotation_terre.rs"
f.write_text("\n".join(r) + "\n")
