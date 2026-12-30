"""Extrait du noyau DE440 du JPL les corps utiles, en coefficients de Tchebychev entiers.

    uv run --with spiceypy==6.0.0 contenu/fabrique/ephemerides.py ../black-hole-gpu/assets/kernels/de440s.bsp

Format `KEPH` 1, petit-boutiste, lu par `crates/monde/src/ephemeride.rs` :

    « KEPH », u16 version, u16 nombre de segments, i64 début et fin [s TDB depuis J2000], u16 longueur, source UTF-8
    segment : i32 corps, i32 centre, u8 genre
      genre 0 (Tchebychev)   : u32 pas [s], i64 début [s], u32 enregistrements, u8 coefficients par axe,
                               f64 quantum [m], largeurs [octets] de chaque colonne (axe, degré),
                               puis les enregistrements : entiers signés aux largeurs dites
      genre 1 (proportionnel): i32 corps suivi (même centre), f64 facteur
    16 octets : FNV-1a 128 bits de tout ce qui précède
"""
import hashlib, pathlib, struct, sys
import spiceypy as sp

source = pathlib.Path(sys.argv[1])
sortie = pathlib.Path(__file__).parents[2] / "contenu/ephemerides/de440-1972-2149.keph"
DEBUT = -883_612_800 - 86_400  # 1971-12-31 12:00 TDB
FIN = 4_733_510_400            # 2149-12-31 12:00 TDB
QUANTA = {(301, 3): 0.01, (3, 0): 0.05, (10, 0): 0.05}

h = sp.dafopr(str(source))
sp.dafbfs(h)
trouves = {}
while sp.daffna():
    _, ic = sp.dafus(sp.dafgs(), 2, 6)
    corps, centre, repere, genre, a, b = map(int, ic)
    if genre == 2 and repere == 1 and (corps < 10 or corps == 10 or corps in (301, 399)):
        init, pas, taille, n = sp.dafgda(h, b - 3, b)
        trouves[corps, centre] = (int(init), int(pas), int(taille), int(n), a)


def lire(cle):
    init, pas, taille, n, a = trouves[cle]
    i0, i1 = (DEBUT - init) // pas, -((init - FIN) // pas)
    recs = []
    for i in range(i0, min(i1, n)):
        r = sp.dafgda(h, a + i * taille, a + (i + 1) * taille - 1)
        assert r[0] == init + i * pas + pas / 2 and r[1] == pas / 2
        recs.append(r[2:])
    return init + i0 * pas, pas, (taille - 2) // 3, recs


corps = b""
segments = [(3, 0), (10, 0), (301, 3), (399, 3)] + [(p, 0) for p in (1, 2, 4, 5, 6, 7, 8)]
for cle in segments:
    if cle == (399, 3):
        # La Terre et la Lune tournent autour de leur barycentre : l'une se déduit de l'autre par le rapport des masses.
        lune, terre = lire((301, 3))[3], lire((399, 3))[3]
        k = sum(float(a) * float(b) for l, t in zip(lune, terre) for a, b in zip(l, t)) / sum(float(a) ** 2 for l in lune for a in l)
        pire = max(abs(a * k - b) for l, t in zip(lune, terre) for a, b in zip(l, t))
        print("Terre = Lune ×", repr(k), "→ rapport des masses", -1 / k, "écart maximal", pire * 1000, "m par coefficient")
        assert pire * 1000 < 1e-3
        corps += struct.pack("<iiBid", *cle, 1, 301, k)
        continue
    debut, pas, nc, recs = lire(cle)
    q = QUANTA.get(cle, 5.0)
    entiers = [[round(c * 1000 / q) for c in r] for r in recs]
    largeurs = [max(1, (max(max(e[j], -e[j] - 1) for e in entiers).bit_length() + 8) // 8) for j in range(3 * nc)]
    corps += struct.pack("<iiBIqIBd", *cle, 0, pas, debut, len(recs), nc, q) + bytes(largeurs)
    donnees = b"".join(v.to_bytes(l, "little", signed=True) for e in entiers for v, l in zip(e, largeurs))
    corps += donnees
    print(cle, len(recs), "×", nc, "coefficients,", sum(largeurs), "octets par enregistrement,", len(donnees), "octets")

texte = f"NASA/JPL DE440 (Park et al. 2021), {source.name} sha256 {hashlib.sha256(source.read_bytes()).hexdigest()}".encode()
contenu = b"KEPH" + struct.pack("<HHqqH", 1, len(segments), DEBUT, FIN, len(texte)) + texte + corps
e = 0x6C62272E07BB014262B821756295C58D
for o in contenu:
    e = ((e ^ o) * 0x0000000001000000000000000000013B) & ((1 << 128) - 1)
sortie.write_bytes(contenu + e.to_bytes(16, "little"))
print(sortie, sortie.stat().st_size)
