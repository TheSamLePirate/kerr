//! Bruit en trois dimensions, périodique : le détail des nuages que la carte ne montre pas.

use kerr_mesures::math::racine;

/// Points par côté. Une période contient des formes de quatre tailles : 4, 8, 16 et 32 par côté.
pub const COTE: usize = 64;

fn hacher(x: i32, y: i32, z: i32, sel: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(1_597_334_677)
        ^ (y as u32).wrapping_mul(3_812_015_801)
        ^ (z as u32).wrapping_mul(2_798_796_415)
        ^ sel.wrapping_mul(1_103_515_245);
    h ^= h >> 15;
    h = h.wrapping_mul(2_246_822_519);
    h ^= h >> 13;
    h.wrapping_mul(3_266_489_917) ^ (h >> 16)
}

/// Bourgeons arrondis serrés les uns contre les autres : proximité du plus proche de points semés un par maille.
fn bourgeons(p: [f64; 3], n: i32) -> f64 {
    let q = p.map(|v| v * f64::from(n));
    let i = q.map(|v| v.floor() as i32);
    let mut proche = 9.0f64;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let c = [i[0] + dx, i[1] + dy, i[2] + dz];
                let m = c.map(|v| v.rem_euclid(n));
                let mut d2 = 0.0;
                for k in 0..3 {
                    let h = hacher(m[0], m[1], m[2], n as u32 * 3 + k as u32);
                    let graine = f64::from(c[k]) + f64::from(h & 0xffff) / 65_536.0;
                    d2 += (graine - q[k]) * (graine - q[k]);
                }
                proche = proche.min(d2);
            }
        }
    }
    1.0 - racine(proche)
}

/// Points semés un par maille, tirés d'avance : le même voisinage sert à des milliers de lectures.
pub(crate) struct Semis {
    n: i32,
    points: Vec<[f64; 3]>,
}
impl Semis {
    pub(crate) fn new(n: i32) -> Self {
        let points = (0..n * n * n)
            .map(|i| {
                let m = [i % n, i / n % n, i / (n * n)];
                [0, 1, 2].map(|k| f64::from(hacher(m[0], m[1], m[2], n as u32 * 3 + k) & 0xffff) / 65_536.0)
            })
            .collect();
        Self { n, points }
    }

    /// Un au centre d'un bourgeon, zéro à une maille de tous.
    pub(crate) fn proche(&self, p: [f64; 3]) -> f64 {
        let q = p.map(|v| v * f64::from(self.n));
        let i = q.map(|v| v.floor() as i32);
        let mut d2 = 9.0f64;
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let c = [i[0] + dx, i[1] + dy, i[2] + dz];
                    let m = c.map(|v| v.rem_euclid(self.n));
                    let g = self.points[((m[2] * self.n + m[1]) * self.n + m[0]) as usize];
                    let e = [0, 1, 2].map(|k| f64::from(c[k]) + g[k] - q[k]);
                    d2 = d2.min(e[0] * e[0] + e[1] * e[1] + e[2] * e[2]);
                }
            }
        }
        (1.0 - racine(d2)).max(0.0)
    }
}

/// Formes douces, sans arrondi marqué : pentes tirées aux coins de chaque maille, reliées sans cassure (Perlin).
pub(crate) fn volutes(p: [f64; 3], n: i32) -> f64 {
    let q = p.map(|v| v * f64::from(n));
    let i = q.map(|v| v.floor() as i32);
    let w = [0, 1, 2].map(|k| {
        let f = q[k] - f64::from(i[k]);
        f * f * f * (f * (f * 6.0 - 15.0) + 10.0)
    });
    let mut s = 0.0;
    for coin in 0..8 {
        let d = [coin & 1, coin >> 1 & 1, coin >> 2];
        let mut poids = 1.0;
        for k in 0..3 {
            poids *= if d[k] == 1 { w[k] } else { 1.0 - w[k] };
        }
        let m = [0, 1, 2].map(|k| (i[k] + d[k]).rem_euclid(n));
        // Une pente tirée au sort à chaque coin, de longueur un : aucune direction n'est favorisée.
        let g = [0, 1, 2]
            .map(|k| f64::from(hacher(m[0], m[1], m[2], n as u32 * 7 + k) & 0xffff) / 32_768.0 - 1.0);
        let long = racine(g.iter().map(|v| v * v).sum::<f64>()).max(1e-3);
        let pente: f64 = (0..3).map(|k| g[k] * (q[k] - f64::from(i[k] + d[k]))).sum();
        s += poids * pente / long;
    }
    1.6 * s
}

/// Niveaux de détail, du plus fin au plus large, quatre grandeurs de moyenne nulle par point, en huit bits signés :
/// formes mêlées, rang de cette forme parmi toutes, bourgeons à 8 par côté, bourgeons à 16 par côté.
///
/// Le rang prend chaque valeur aussi souvent qu'une autre : garder ce qui dépasse un seuil garde une part connue de ciel.
/// Première composante du bruit, et ce dont elle change au point suivant dans chaque sens. Le grain du sol lit sa pente d'un coup.
pub fn avec_pentes(niveaux: &[Vec<i8>]) -> Vec<Vec<u8>> {
    niveaux
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let n = COTE >> k;
            let lu = |x: usize, y: usize, z: usize| i32::from(v[4 * ((z % n * n + y % n) * n + x % n)]);
            (0..n * n * n)
                .flat_map(|i| {
                    let (x, y, z) = (i % n, i / n % n, i / (n * n));
                    let h = lu(x, y, z);
                    [h, lu(x + 1, y, z) - h, lu(x, y + 1, z) - h, lu(x, y, z + 1) - h]
                        .map(|d| (d.clamp(-127, 127) as i8).cast_unsigned())
                })
                .collect()
        })
        .collect()
}

pub fn niveaux() -> Vec<Vec<i8>> {
    let mut v: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(COTE * COTE * COTE));
    for z in 0..COTE {
        for y in 0..COTE {
            for x in 0..COTE {
                let p = [x, y, z].map(|i| (i as f64 + 0.5) / COTE as f64);
                let doux = volutes(p, 4) + 0.6 * volutes(p, 8) + 0.36 * volutes(p, 16) + 0.2 * volutes(p, 32);
                let b = [bourgeons(p, 8), bourgeons(p, 16)];
                v[0].push(doux + 0.35 * b[0] + 0.2 * b[1]);
                v[2].push(b[0]);
                v[3].push(b[1]);
            }
        }
    }
    let mut ordre: Vec<usize> = (0..v[0].len()).collect();
    ordre.sort_by(|&a, &b| v[0][a].total_cmp(&v[0][b]));
    v[1] = vec![0.0; ordre.len()];
    for (rang, &i) in ordre.iter().enumerate() {
        v[1][i] = rang as f64;
    }
    for c in &mut v {
        let moyenne = c.iter().sum::<f64>() / c.len() as f64;
        let pic = c.iter().fold(0.0f64, |a, x| a.max((x - moyenne).abs()));
        for x in c {
            *x = (*x - moyenne) / pic;
        }
    }
    let mut n = COTE;
    let mut sortie = Vec::new();
    loop {
        let point = |i: usize| v.each_ref().map(|c| (c[i] * 127.0).round() as i8);
        sortie.push((0..n * n * n).flat_map(point).collect());
        if n == 1 {
            return sortie;
        }
        let m = n / 2;
        v = v.each_ref().map(|c| {
            let lu = |x: usize, y: usize, z: usize| c[(z * n + y) * n + x];
            let mut w = Vec::with_capacity(m * m * m);
            for z in 0..m {
                for y in 0..m {
                    for x in 0..m {
                        let s: f64 = (0..8)
                            .map(|k| lu(2 * x + (k & 1), 2 * y + (k >> 1 & 1), 2 * z + (k >> 2)))
                            .sum();
                        w.push(s / 8.0);
                    }
                }
            }
            w
        });
        n = m;
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn moyenne_nulle_et_sans_couture() {
        let n = niveaux();
        assert_eq!(n.len(), 7);
        assert!(n[6].iter().all(|m| m.abs() <= 1), "{:?}", n[6]);
        // D'un bord à l'autre, l'écart moyen entre voisins est le même qu'au milieu.
        let ecart = |a: usize, b: usize| {
            let s: i32 = (0..COTE * COTE)
                .map(|i| (i32::from(n[0][4 * (i * COTE + a)]) - i32::from(n[0][4 * (i * COTE + b)])).abs())
                .sum();
            f64::from(s) / (COTE * COTE) as f64
        };
        let (bord, milieu) = (ecart(COTE - 1, 0), ecart(31, 32));
        assert!((bord / milieu - 1.0).abs() < 0.25, "{bord} et {milieu}");
        // Une part de ciel demandée est une part de ciel obtenue.
        for part in [0.1, 0.35, 0.8] {
            let seuil = (1.0 - 2.0 * part) * 127.0;
            let garde = n[0]
                .iter()
                .skip(1)
                .step_by(4)
                .filter(|&&r| f64::from(r) > seuil)
                .count();
            let obtenu = garde as f64 / (COTE * COTE * COTE) as f64;
            assert!((obtenu - part).abs() < 0.01, "{part} : {obtenu}");
        }
        for p in [0.0, 0.31, 0.99] {
            assert!((bourgeons([p, 0.0, 0.5], 4) - bourgeons([p, 1.0, 0.5], 4)).abs() < 1e-12);
            assert!((volutes([p, 0.0, 0.5], 4) - volutes([p, 1.0, 0.5], 4)).abs() < 1e-12);
        }
    }
}
