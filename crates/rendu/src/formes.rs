//! Formes des nuages : un pavé de ciel périodique de vingt-quatre kilomètres, sculpté une fois, où chaque famille est un
//! assemblage de bourgeons. D'après les échafaudages d'ellipsoïdes de cloud-lab (Lovis Odin, licence MIT).
//!
//! Le pavé range une distance au bord [km], positive dedans. Un seuil par part de ciel couverte dit où couper : la
//! couverture mesurée par satellite se retrouve à l'image, quelle que soit la famille.

use core::f64::consts::PI;

use kerr_mesures::math::{cos, racine, sin};

/// Points du pavé : au sol, puis en hauteur, de la base au sommet de la couche.
pub const COTE: usize = 192;
pub const ETAGES: usize = 48;
/// Côté du pavé [km].
pub const PAVE: f64 = 24.0;
/// Distance rangée au plus [km].
pub const PORTEE: f64 = 2.0;
/// Seuils par famille, pour une couverture de 0 à 1.
/// Niveaux de détail du pavé.
pub const NIVEAUX: usize = 6;
pub const SEUILS: usize = 17;

/// Familles, dans l'ordre des quatre grandeurs du pavé : cumulus, stratocumulus, cumulonimbus, altocumulus.
/// Épaisseur pour laquelle chacune est dessinée [km].
pub const EPAISSEURS: [f64; 4] = [1.8, 0.8, 9.0, 0.7];

/// Hasard reproductible (mulberry32).
struct Sort(u32);
impl Sort {
    /// De 0 à 1.
    fn un(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut v = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        v ^= v.wrapping_add((v ^ (v >> 7)).wrapping_mul(61 | v));
        f64::from(v ^ (v >> 14)) / 4_294_967_296.0
    }
    /// De −a à a.
    fn autour(&mut self, a: f64) -> f64 {
        (2.0 * self.un() - 1.0) * a
    }
}

struct Pave {
    d: Vec<f32>,
    epaisseur: f64,
}
impl Pave {
    /// Fond un ellipsoïde dans le pavé. Centre et rayons en km, `force` : avance donnée à ce nuage sur les autres, il
    /// apparaît à une couverture plus faible. `k` : rayon du raccord entre bourgeons.
    fn poser(&mut self, centre: [f64; 3], rayons: [f64; 3], force: f64, k: f64) {
        let pas = [
            PAVE / COTE as f64,
            PAVE / COTE as f64,
            self.epaisseur / ETAGES as f64,
        ];
        let r = rayons.iter().copied().fold(f64::MAX, f64::min);
        // Au-delà, l'ellipsoïde ne dit plus rien.
        let loin = 1.0 + (1.3 + force.max(0.0)) / r;
        let borne = |i: usize, s: f64| (centre[i] + s * rayons[i] * loin) / pas[i] - 0.5;
        let etages = (borne(2, -1.0).ceil().max(0.0) as usize)
            ..((borne(2, 1.0).floor() + 1.0).clamp(0.0, ETAGES as f64) as usize);
        // Un ellipsoïde plus large que le pavé ne s'y pose qu'une fois.
        let tour = |i: usize| {
            let (a, b) = (borne(i, -1.0).ceil() as i64, borne(i, 1.0).floor() as i64);
            let milieu = (centre[i] / pas[i] - 0.5).round() as i64;
            (
                a.max(milieu - COTE as i64 / 2 + 1),
                b.min(milieu + COTE as i64 / 2),
            )
        };
        let ((x0, x1), (y0, y1)) = (tour(0), tour(1));
        let ecart = |i: usize, n: i64| {
            let v = ((n as f64 + 0.5) * pas[i] - centre[i]) / rayons[i];
            v * v
        };
        for z in etages {
            let dz = ecart(2, z as i64);
            for y in y0..=y1 {
                let dy = dz + ecart(1, y);
                if dy > loin * loin {
                    continue;
                }
                let ligne = (z * COTE + y.rem_euclid(COTE as i64) as usize) * COTE;
                for x in x0..=x1 {
                    let q = dy + ecart(0, x);
                    if q > loin * loin {
                        continue;
                    }
                    let v = r * (1.0 - racine(q)) + force;
                    let c = &mut self.d[ligne + x.rem_euclid(COTE as i64) as usize];
                    let b = f64::from(*c);
                    let t = (k - (b - v).abs()).max(0.0);
                    *c = (b.max(v) + 0.25 * t * t / k) as f32;
                }
            }
        }
    }

    /// Une tête bourgeonnante : un corps et des lobes posés sur sa peau, surtout vers le haut.
    fn tete(&mut self, s: &mut Sort, [x, y, z]: [f64; 3], [r, h]: [f64; 2], lobes: usize, force: f64) {
        self.poser([x, y, z], [r, r, h], force, 0.12 * r);
        for _ in 0..lobes {
            let a = s.un() * 2.0 * PI;
            let v = s.un() * 1.44 - 0.52;
            let u = racine((1.0 - v * v).max(0.0));
            let taille = 0.19 + s.un() * 0.34;
            let ecart = 1.0 - taille * 0.67 + s.un() * 0.23;
            let b = r * taille;
            self.poser(
                [
                    x + r * ecart * u * cos(a),
                    y + r * ecart * u * sin(a),
                    z + h * v * ecart,
                ],
                [b * (0.84 + s.un() * 0.3), b, b * (0.78 + s.un() * 0.51)],
                force,
                0.08 * r,
            );
        }
    }
}

/// Cumulus : une base plate commune, des colonnes d'âges différents, des miettes autour.
fn cumulus(p: &mut Pave, s: &mut Sort) {
    // Beaucoup de petits, peu de grands.
    for i in 0..64 {
        let grand = 0.32 + 1.15 * (1.0 - s.un()).max(1e-3) * s.un() + if i < 9 { 0.55 } else { 0.0 };
        let (x, y) = (s.un() * PAVE, s.un() * PAVE);
        let force = 0.55 * (s.un() - 0.5) + 0.25 * (grand - 0.9);
        let cap = s.un() * PI;
        let allonge = 1.0 + 0.7 * s.un();
        p.poser(
            [x, y, 0.16 + 0.10 * grand],
            [1.25 * grand, 1.05 * grand, 0.16 + 0.22 * grand],
            force,
            0.1,
        );
        let colonnes = 2 + (3.4 * grand) as usize + (s.un() * 2.0) as usize;
        for _ in 0..colonnes {
            let e = s.autour(1.05 * grand * allonge);
            let c = s.autour(0.55 * grand);
            let age = s.un();
            let r = grand * (0.34 + 0.34 * s.un());
            let h = (0.42 + 0.75 * age) * grand.min(1.35);
            let ou = [x + e * cos(cap) - c * sin(cap), y + e * sin(cap) + c * cos(cap)];
            p.tete(
                s,
                [ou[0], ou[1], 0.22 + 0.55 * h],
                [r, 0.62 * h],
                9 + (6.0 * grand) as usize,
                force,
            );
            if age > 0.6 {
                let plus = [
                    ou[0] + s.autour(0.2 * r),
                    ou[1] + s.autour(0.2 * r),
                    0.25 + 1.15 * h,
                ];
                p.tete(s, plus, [0.72 * r, 0.45 * h], 10, force);
            }
        }
        for _ in 0..6 {
            let a = s.un() * 2.0 * PI;
            let b = 0.07 + 0.16 * s.un();
            let l = grand * (1.25 + 0.35 * s.un());
            p.poser(
                [x + l * cos(a), y + l * sin(a), 0.15 + 0.5 * s.un()],
                [b * 1.3, b, 0.7 * b],
                force - 0.08,
                0.05,
            );
        }
    }
}

/// Stratocumulus : galets serrés, bombés, en rangs que l'air sec fend.
fn stratocumulus(p: &mut Pave, s: &mut Sort) {
    let rangs = 14;
    let maille = PAVE / f64::from(rangs);
    for i in 0..rangs {
        for j in 0..rangs {
            let decale = if j % 2 == 0 { 0.0 } else { 0.5 };
            let x = (f64::from(i) + decale + s.autour(0.33)) * maille;
            let y = (f64::from(j) + s.autour(0.33)) * maille;
            let r = maille * (0.42 + 0.30 * s.un());
            let force = 0.30 * (s.un() - 0.5);
            let h = 0.22 + 0.16 * s.un();
            p.tete(s, [x, y, 0.10 + h], [r, h], 9, force);
            p.poser(
                [x + s.autour(0.4), y + s.autour(0.4), 0.2],
                [1.25 * r, r, 0.2],
                force - 0.05,
                0.12,
            );
        }
    }
}

/// Cumulonimbus : tours serrées, enclume de glace étalée sous le vent, poches pendantes dessous.
fn cumulonimbus(p: &mut Pave, s: &mut Sort) {
    for _ in 0..3 {
        let (x, y) = (s.un() * PAVE, s.un() * PAVE);
        let force = 0.7 * (s.un() - 0.5);
        p.poser([x, y, 0.7], [4.4, 3.2, 0.9], force, 0.3);
        for _ in 0..22 {
            let h = 0.75 + 3.6 * s.un() * s.un();
            let r = 0.55 + 0.75 * s.un();
            let ou = [x + s.autour(3.9), y + s.autour(2.6), 0.55 * h];
            p.tete(s, ou, [r, 0.6 * h], 7, force);
        }
        for i in 0..12 {
            let a = f64::from(i) * 2.399;
            let w = 2.1 * s.un();
            let ou = [x - 0.7 + w * cos(a), y + w * sin(a)];
            let h = 8.2 - 0.9 * w + s.autour(0.7);
            let r = 0.95 + s.autour(0.3);
            p.poser([ou[0], ou[1], 0.5 * h], [r, r, 0.5 * h], force, 0.2);
            for _ in 0..12 {
                let z = 0.9 + s.un() * (h - 0.8);
                let b = 0.40 + 0.6 * s.un();
                p.poser(
                    [ou[0] + 0.12 * z + s.autour(r), ou[1] + s.autour(r), z],
                    [b, b, 1.15 * b],
                    force,
                    0.16,
                );
            }
        }
        // Enclume : plate dessus, frangée au bord.
        p.poser([x + 1.6, y + 0.3, 7.9], [6.4, 4.0, 0.62], force, 0.25);
        for _ in 0..30 {
            let r = 0.5 + 0.9 * s.un();
            p.poser(
                [
                    x + 1.6 + s.autour(5.6),
                    y + 0.3 + s.autour(3.2),
                    7.8 + s.autour(0.3),
                ],
                [2.0 * r, r, 0.5 * r],
                force,
                0.16,
            );
        }
        for _ in 0..26 {
            let r = 0.28 + 0.34 * s.un();
            p.poser(
                [
                    x + 2.2 + s.autour(4.4),
                    y + 0.3 + s.autour(2.4),
                    7.25 - 0.4 * s.un(),
                ],
                [r, r, 0.9 * r],
                force,
                0.12,
            );
        }
    }
}

/// Altocumulus : moutons de quelques centaines de mètres, en vagues.
fn altocumulus(p: &mut Pave, s: &mut Sort) {
    let rangs = 30;
    let maille = PAVE / f64::from(rangs);
    for i in 0..rangs {
        for j in 0..rangs {
            let y = (f64::from(j) + s.autour(0.26)) * maille;
            // Quatre vagues par pavé plient les rangs.
            let x = (f64::from(i) + s.autour(0.26)) * maille + 0.5 * sin(y / PAVE * 8.0 * PI);
            let r = maille * (0.30 + 0.20 * s.un());
            let force = 0.12 * sin((x + 0.6 * y) / PAVE * 6.0 * PI) + 0.16 * (s.un() - 0.5);
            let h = 0.13 + 0.12 * s.un();
            p.tete(s, [x, y, 0.12 + h], [r, h], 4, force);
        }
    }
}

/// Pavé des quatre familles, en huit bits signés sur `PORTEE`, et seuil de chacune selon la part de ciel à couvrir.
#[derive(Clone, Debug)]
pub struct Formes {
    /// Niveaux de détail, du plus fin au plus large. Le pavé rapetisse aussi en hauteur.
    pub niveaux: Vec<Vec<i8>>,
    /// Par niveau : un pavé réduit fond ses petits nuages, son seuil baisse pour couvrir la même part de ciel.
    pub seuils: Vec<[[f32; SEUILS]; 4]>,
}

/// Seuils qui couvrent de zéro à toute la surface, à pas égaux.
fn seuils_de(d: &[f32], cote: usize) -> [f32; SEUILS] {
    let mut hauts = d[..cote * cote].to_vec();
    for tranche in d.chunks_exact(cote * cote).skip(1) {
        for (h, x) in hauts.iter_mut().zip(tranche) {
            *h = h.max(*x);
        }
    }
    hauts.sort_by(|a, b| b.total_cmp(a));
    core::array::from_fn(|i| hauts[i * (hauts.len() - 1) / (SEUILS - 1)])
}

pub fn sculpter() -> Formes {
    type Sculpteur = fn(&mut Pave, &mut Sort);
    let sculpteurs: [Sculpteur; 4] = [cumulus, stratocumulus, cumulonimbus, altocumulus];
    let mut familles: Vec<Vec<f32>> = Vec::new();
    for (f, sculpte) in sculpteurs.iter().enumerate() {
        let mut p = Pave {
            d: vec![-PORTEE as f32; COTE * COTE * ETAGES],
            epaisseur: EPAISSEURS[f],
        };
        sculpte(&mut p, &mut Sort(18 + 977 * f as u32));
        familles.push(p.d);
    }
    let mut taille = (COTE, ETAGES);
    let mut niveaux = Vec::new();
    let mut seuils = Vec::new();
    loop {
        let (c, e) = taille;
        seuils.push(core::array::from_fn(|f| seuils_de(&familles[f], c)));
        let point = |i: usize| {
            [0, 1, 2, 3].map(|f| {
                (f64::from(familles[f][i]) / PORTEE * 127.0)
                    .round()
                    .clamp(-127.0, 127.0) as i8
            })
        };
        niveaux.push((0..c * c * e).flat_map(point).collect());
        if c <= 6 {
            return Formes { niveaux, seuils };
        }
        let (m, n) = (c / 2, (e / 2).max(1));
        let dz = usize::from(e > 1);
        familles = familles
            .iter()
            .map(|f| {
                (0..m * m * n)
                    .map(|i| {
                        let (x, y, z) = (2 * (i % m), 2 * (i / m % m), 2 * (i / (m * m)) * dz);
                        let lu = |k: usize| f[((z + (k >> 2) * dz) * c + y + (k >> 1 & 1)) * c + x + (k & 1)];
                        (0..8).map(lu).sum::<f32>() / 8.0
                    })
                    .collect()
            })
            .collect();
        taille = (m, n);
    }
}

/// Points par côté du volume de grain. Une période contient des bourgeons de trois tailles : 5, 11 et 23 par côté.
pub const GRAIN: usize = 96;

/// Grain des nuages, périodique : fond doux, puis bourgeons des trois tailles. Niveaux de détail en huit bits.
pub fn grain() -> Vec<Vec<u8>> {
    let mut v: Vec<[f32; 4]> = Vec::with_capacity(GRAIN * GRAIN * GRAIN);
    let semis = [5, 11, 23].map(crate::bruit::Semis::new);
    for z in 0..GRAIN {
        for y in 0..GRAIN {
            for x in 0..GRAIN {
                let p = [x, y, z].map(|i| (i as f64 + 0.5) / GRAIN as f64);
                let doux = [(4, 0.58), (8, 0.25), (16, 0.12), (32, 0.05)]
                    .map(|(n, w)| w * crate::bruit::volutes(p, n))
                    .iter()
                    .sum::<f64>();
                let [a, b, c] = semis.each_ref().map(|s| s.proche(p) as f32);
                v.push([(0.5 + 0.62 * doux) as f32, a, b, c]);
            }
        }
    }
    let mut n = GRAIN;
    let mut sortie = Vec::new();
    loop {
        sortie.push(
            v.iter()
                .flatten()
                .map(|x| (x * 255.0).round().clamp(0.0, 255.0) as u8)
                .collect(),
        );
        if n <= 3 {
            return sortie;
        }
        let m = n / 2;
        v = (0..m * m * m)
            .map(|i| {
                let (x, y, z) = (2 * (i % m), 2 * (i / m % m), 2 * (i / (m * m)));
                core::array::from_fn(|c| {
                    (0..8)
                        .map(|k| v[((z + (k >> 2)) * n + y + (k >> 1 & 1)) * n + x + (k & 1)][c])
                        .sum::<f32>()
                        / 8.0
                })
            })
            .collect();
        n = m;
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Couper au seuil d'une couverture en garde la part promise, pour chaque famille. Aucune n'est vide ni pleine.
    #[test]
    fn chaque_famille_couvre_ce_qu_on_lui_demande() {
        let f = sculpter();
        let n = &f.niveaux[0];
        assert_eq!(f.niveaux.len(), NIVEAUX);
        for (famille, seuils) in f.seuils[0].iter().enumerate() {
            assert!(seuils.windows(2).all(|s| s[0] >= s[1]), "{seuils:?}");
            for (i, part) in [(4, 0.25), (8, 0.5), (12, 0.75)] {
                let couvertes = (0..COTE * COTE)
                    .filter(|k| {
                        (0..ETAGES).any(|z| {
                            f64::from(n[4 * (z * COTE * COTE + k) + famille]) / 127.0 * PORTEE
                                > f64::from(seuils[i])
                        })
                    })
                    .count();
                let obtenu = couvertes as f64 / (COTE * COTE) as f64;
                assert!(
                    (obtenu - part).abs() < 0.03,
                    "famille {famille}, {part} : {obtenu}, seuil {}",
                    seuils[i]
                );
            }
        }
    }

    /// Le pavé se répète sans couture, et un cumulus a une base plus plate que son sommet.
    #[test]
    fn sans_couture_et_a_base_plate() {
        let f = sculpter();
        let n = &f.niveaux[0];
        let lu = |x: usize, y: usize, z: usize| i32::from(n[4 * ((z * COTE + y) * COTE + x)]);
        let ecart = |a: usize, b: usize| {
            (0..COTE)
                .map(|y| (lu(a, y, 10) - lu(b, y, 10)).abs())
                .sum::<i32>()
        };
        assert!(ecart(COTE - 1, 0) < 2 * ecart(95, 96).max(COTE as i32 / 2));
        let seuil = (f64::from(f.seuils[0][0][5]) / PORTEE * 127.0) as i32;
        let (mut bas, mut hauts) = (Vec::new(), Vec::new());
        for x in 0..COTE {
            for y in 0..COTE {
                let dedans: Vec<usize> = (0..ETAGES).filter(|&z| lu(x, y, z) > seuil).collect();
                if let (Some(&a), Some(&b)) = (dedans.first(), dedans.last()) {
                    bas.push(a as f64);
                    hauts.push(b as f64);
                }
            }
        }
        let ecart_type = |v: &[f64]| {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            racine(v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64)
        };
        assert!(
            ecart_type(&bas) < 0.7 * ecart_type(&hauts),
            "{} et {}",
            ecart_type(&bas),
            ecart_type(&hauts)
        );
    }
}
