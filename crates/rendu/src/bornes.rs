//! Bornes du ciel nuageux : par région, le plus haut sommet et la plus basse base. Un rayon n'y saute que ce qui est
//! vide à coup sûr. Une moyenne ne le dirait pas : elle efface une tour isolée.

use kerr_contenu::image::Image;
use kerr_contenu::relief::Relief;
use kerr_mesures::math::{cos, sin};
use kerr_mesures::repere::Vec3;

/// Points de la carte par case de bornes, le long d'un côté.
const CASE: usize = 4;
/// Couverture, sur 255, sous laquelle le moteur ne dessine rien.
const RIEN: u8 = 2;

/// Sommet le plus bas que le moteur prête à un nuage, sur 255 : 850 m, `EPAISSEUR_BASSE` et 150 m dans `nuages.wgsl`.
const SOMMET_BAS: u8 = 13;

/// Extrême de chaque case d'une face, l'autre grandeur étant ignorée : plus haut sommet, ou plus basse base.
#[derive(Clone, Debug)]
pub struct Extremes {
    pub cote: usize,
    pub valeurs: Vec<u8>,
    /// Plus bas sommet de chaque case. Une base ne reste jamais au-dessus : `interpreter` la descend sous le sommet. Vide
    /// pour une autre grandeur.
    pub creux: Vec<u8>,
}

/// Plus haut sommet de chaque case, zéro si elle est claire.
pub fn sommets(i: &Image) -> Extremes {
    let hauts = extremes(
        i,
        CASE,
        0,
        |c, v, a: u8| if c[0] > RIEN { a.max(v).max(SOMMET_BAS) } else { a },
    );
    let creux = extremes(i, CASE, 255, |c, v, a: u8| {
        if c[0] > RIEN { a.min(v.max(SOMMET_BAS)) } else { a }
    });
    Extremes {
        creux: creux.valeurs,
        ..hauts
    }
}
/// Plus basse base de chaque case. La carte des bases est deux fois plus grossière que celle des sommets.
pub fn bases(i: &Image) -> Extremes {
    extremes(i, CASE / 2, 255, |c, _, a: u8| a.min(c[0]))
}
/// Plus bas et plus haut sommet autour de chaque point, en demi-finesse. Là où ils s'écartent, deux nappes se superposent.
pub fn nappes(i: &Image) -> Image {
    let n = i.largeur / 2;
    let lu = |x: usize, y: usize| i.octets[2 * (y * i.largeur + x) + 1];
    let mut octets = Vec::with_capacity(2 * n * n);
    for y in 0..n {
        for x in 0..n {
            // Le carré de quatre points et ceux qui le touchent.
            let autour = |k: usize| (2 * k).saturating_sub(1)..(2 * k + 3).min(i.largeur);
            let (mut bas, mut haut) = (255, 0);
            for v in autour(y).flat_map(|j| autour(x).map(move |i| (i, j))) {
                let v = lu(v.0, v.1);
                (bas, haut) = (v.min(bas), v.max(haut));
            }
            octets.extend([bas, haut]);
        }
    }
    Image {
        largeur: n,
        hauteur: n,
        canaux: i.canaux,
        octets,
    }
}

fn extremes(i: &Image, case: usize, depart: u8, f: impl Fn(&[u8], u8, u8) -> u8) -> Extremes {
    let cote = i.largeur / case;
    let mut valeurs = vec![depart; cote * cote];
    for (k, c) in i.octets.as_chunks::<2>().0.iter().enumerate() {
        let v = &mut valeurs[k / i.largeur / case * cote + k % i.largeur / case];
        *v = f(c, c[1], *v);
    }
    Extremes {
        cote,
        valeurs,
        creux: Vec::new(),
    }
}

/// Cases d'une face pour les sommets du relief : quarante kilomètres sur la Terre, onze sur la Lune.
const COTE_RELIEF: usize = 256;

/// Plus haut sol de chaque case et de ses voisines, rangé de `bas` à `haut` [m]. `marge` : ce que des tuiles plus fines
/// peuvent ajouter à une hauteur de la carte.
pub fn reliefs(r: &Relief, (bas, haut): (f64, f64), marge: impl Fn(f64) -> f64) -> Vec<Niveau> {
    let mut faces = vec![vec![0u8; COTE_RELIEF * COTE_RELIEF]; 6];
    // Pavés de la carte plus petits qu'une demi-case, posés en neuf points : aucune case touchée n'est oubliée.
    let cote = (r.largeur / 2048).max(1);
    let (l, h) = (r.largeur / cote, r.hauteur / cote);
    let tour = 2.0 * core::f64::consts::PI;
    let colonnes: Vec<_> = (0..=2 * l)
        .map(|x| {
            let a = x as f64 / (2 * l) as f64 * tour - 0.5 * tour;
            (cos(a), sin(a))
        })
        .collect();
    for y in 0..h {
        let lignes = [0, 1, 2].map(|k| {
            let a = 0.25 * tour - (2 * y + k) as f64 / (2 * h) as f64 * 0.5 * tour;
            (cos(a), sin(a))
        });
        for x in 0..l {
            let sommet = (0..cote)
                .flat_map(|j| &r.metres[(y * cote + j) * r.largeur + x * cote..][..cote])
                .max()
                .map_or(0.0, |&m| marge(m.into()));
            let v = ((sommet - bas) / (haut - bas) * 255.0).ceil().clamp(0.0, 255.0) as u8;
            for (cl, sl) in lignes {
                for (cx, sx) in &colonnes[2 * x..=2 * x + 2] {
                    let (f, i, j) = case_de([cl * cx, cl * sx, sl], COTE_RELIEF);
                    let c = &mut faces[f][j * COTE_RELIEF + i];
                    *c = v.max(*c);
                }
            }
        }
    }
    let sommets: Vec<_> = faces
        .into_iter()
        .map(|valeurs| Extremes {
            cote: COTE_RELIEF,
            valeurs,
            creux: Vec::new(),
        })
        .collect();
    let vides = Extremes {
        cote: COTE_RELIEF,
        valeurs: vec![0; COTE_RELIEF * COTE_RELIEF],
        creux: Vec::new(),
    };
    niveaux(&sommets.iter().collect::<Vec<_>>(), &[&vides; 6])
}

/// Face et place d'une direction, dans l'ordre des couches du moteur.
fn case_de(v: [f64; 3], cote: usize) -> (usize, usize, usize) {
    let [x, y, z] = v;
    let a = v.map(f64::abs);
    let (face, s, t, m) = if a[0] >= a[1] && a[0] >= a[2] {
        (usize::from(x < 0.0), if x < 0.0 { z } else { -z }, -y, a[0])
    } else if a[1] >= a[2] {
        (2 + usize::from(y < 0.0), x, if y < 0.0 { -z } else { z }, a[1])
    } else {
        (4 + usize::from(z < 0.0), if z < 0.0 { -x } else { x }, -y, a[2])
    };
    let place = |v: f64| (((v / m + 1.0) * 0.5 * cote as f64) as usize).min(cote - 1);
    (face, place(s), place(t))
}
fn direction(face: usize, s: f64, t: f64) -> [f64; 3] {
    match face {
        0 => [1.0, -t, -s],
        1 => [-1.0, -t, s],
        2 => [s, 1.0, t],
        3 => [s, -1.0, -t],
        4 => [s, -t, 1.0],
        _ => [-s, -t, -1.0],
    }
}

/// Six faces d'un niveau : sommet puis base de chaque case.
pub type Niveau = Vec<Vec<[u8; 2]>>;

/// Niveaux de plus en plus larges. Chaque case borne aussi ses huit voisines, à travers les arêtes du cube : autour d'un
/// point, un rayon d'une case entière est donc couvert.
pub fn niveaux(sommets: &[&Extremes], bases: &[&Extremes]) -> Vec<Niveau> {
    let mut cote = sommets[0].cote;
    let mut brut: Niveau = sommets
        .iter()
        .zip(bases)
        .map(|(s, b)| {
            let creux = s.creux.iter().copied().chain(core::iter::repeat(255));
            let deux = s.valeurs.iter().zip(&b.valeurs).zip(creux);
            deux.map(|((&s, &b), c)| [s, b.min(c)]).collect()
        })
        .collect();
    // Une nappe se prolonge d'une case au plus au-delà de sa mesure : `nappes`.
    brut = elargir(&brut, cote);
    let mut sortie = Vec::new();
    loop {
        sortie.push(elargir(&brut, cote));
        if cote <= 8 {
            return sortie;
        }
        let moitie = cote / 2;
        brut = brut
            .iter()
            .map(|f| {
                (0..moitie * moitie)
                    .map(|k| {
                        let (x, y) = (k % moitie * 2, k / moitie * 2);
                        unir([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| f[(y + j) * cote + x + i]))
                    })
                    .collect()
            })
            .collect();
        cote = moitie;
    }
}

/// Une case claire ne dit rien de la base.
fn unir<const N: usize>(cases: [[u8; 2]; N]) -> [u8; 2] {
    cases.iter().fold([0, 255], |a, c| {
        if c[0] == 0 {
            a
        } else {
            [a[0].max(c[0]), a[1].min(c[1])]
        }
    })
}

/// Plus basse base et plus haut sommet des nuages à moins de `rayon` [rad] d'une direction. Rien : le ciel y est clair.
pub fn autour(niveaux: &[Niveau], v: Vec3, rayon: f64) -> Option<(u8, u8)> {
    let cote = |n: &Niveau| n[0].len().isqrt();
    // Des cases d'un quart de rayon au plus : l'union déborde peu du disque.
    let n = niveaux
        .iter()
        .rfind(|n| 2.0 / cote(n) as f64 <= 0.25 * rayon)
        .or(niveaux.first())?;
    let c = cote(n);
    let v = v.unitaire()?;
    let est = Vec3::new(-v.y, v.x, 0.0)
        .unitaire()
        .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let nord = v.vectoriel(est);
    // Une case couvre ses voisines : des points écartés de moins de sa largeur n'en oublient aucune.
    let pas = 0.6 / c as f64;
    let k = (rayon / pas).ceil() as i32;
    let [sommet, base] = (-k..=k)
        .flat_map(|i| (-k..=k).map(move |j| (i, j)))
        .fold([0, 255], |a, (i, j)| {
            let p = v + est * (f64::from(i) * pas) + nord * (f64::from(j) * pas);
            let (f, x, y) = case_de([p.x, p.y, p.z], c);
            unir([a, n[f][y * c + x]])
        });
    (sommet > 0).then_some((base, sommet))
}

fn elargir(n: &Niveau, cote: usize) -> Niveau {
    let lire = |face: usize, x: i64, y: i64| {
        let c = cote as i64;
        if (0..c).contains(&x) && (0..c).contains(&y) {
            return n[face][y as usize * cote + x as usize];
        }
        let place = |v: i64| (v as f64 + 0.5) / cote as f64 * 2.0 - 1.0;
        let (f, x, y) = case_de(direction(face, place(x), place(y)), cote);
        n[f][y * cote + x]
    };
    (0..6)
        .map(|face| {
            (0..cote * cote)
                .map(|k| {
                    let (x, y) = ((k % cote) as i64, (k / cote) as i64);
                    unir(std::array::from_fn::<_, 9, _>(|i| {
                        lire(face, x + i as i64 % 3 - 1, y + i as i64 / 3 - 1)
                    }))
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_contenu::image::Canaux;

    fn image(cote: usize, points: &[(usize, usize, [u8; 2])], fond: [u8; 2]) -> Image {
        let mut octets: Vec<u8> = (0..cote * cote).flat_map(|_| fond).collect();
        for &(x, y, v) in points {
            octets[2 * (y * cote + x)..][..2].copy_from_slice(&v);
        }
        Image {
            largeur: cote,
            hauteur: cote,
            canaux: Canaux::Deux,
            octets,
        }
    }

    /// Une tour d'un seul point, dans le coin d'une face, se voit à tous les niveaux et depuis les faces voisines.
    #[test]
    fn une_tour_isolee_reste_dans_les_bornes() {
        let claire = sommets(&image(64, &[], [0, 90]));
        let tour = sommets(&image(64, &[(63, 5, [200, 180])], [0, 90]));
        let plate = bases(&image(32, &[], [40, 0]));
        let creuse = bases(&image(32, &[(31, 2, [10, 0])], [40, 0]));
        let s = [&tour, &claire, &claire, &claire, &claire, &claire];
        let b = [&creuse, &plate, &plate, &plate, &plate, &plate];
        let n = niveaux(&s, &b);
        assert_eq!(n.len(), 2);
        assert_eq!(n[0][0][16 + 15], [180, 10]);
        // La face +x touche −z par ce bord : la tour y est, la face opposée reste vide.
        assert!(n[0][5].contains(&[180, 10]));
        assert!(n[0][1].iter().all(|c| c[0] == 0));
        for niveau in &n {
            assert!(niveau[0].contains(&[180, 10]));
        }
    }

    /// La carte des bases, plus grossière, peut annoncer une base plus haute que le sommet d'à côté. Le moteur la descend
    /// alors sous ce sommet, et la borne avec elle.
    #[test]
    fn une_base_ne_depasse_pas_le_sommet() {
        let carte = sommets(&image(64, &[(20, 20, [200, 25])], [200, 150]));
        let plate = bases(&image(32, &[], [120, 0]));
        let n = niveaux(&[&carte; 6], &[&plate; 6]);
        assert_eq!(n[0][0][5 * 16 + 5], [150, 25]);
        assert_eq!(n[0][0][12 * 16 + 12], [150, 120]);
    }

    /// Une nappe se prolonge au-delà de sa mesure : un saut d'une case ne doit pas la traverser.
    #[test]
    fn deux_nappes_restent_dans_les_bornes() {
        // Un point sur sept très haut, à des places sans ordre.
        let points: Vec<_> = (0..64 * 64)
            .filter(|k| (k * 2_654_435_761_usize % 4_294_967_296 / 65_536).is_multiple_of(7))
            .map(|k| (k % 64, k / 64, [200, 180]))
            .take(40)
            .collect();
        let carte = image(64, &points, [200, 30]);
        let deux = nappes(&carte);
        assert_eq!((deux.largeur, deux.hauteur), (32, 32));
        let (x, y, _) = points[7];
        assert_eq!(deux.octets[2 * (y / 2 * 32 + x / 2)..][..2], [30, 180]);
        assert!(deux.octets.as_chunks::<2>().0.contains(&[30, 30]));
        let hauts = sommets(&carte);
        let plate = bases(&image(32, &[], [20, 0]));
        let n = niveaux(&[&hauts; 6], &[&plate; 6]);
        // Case par case, loin des bords de la face : la case et ses huit voisines.
        for case in 0..14 * 14 {
            let (cx, cy) = (1 + case % 14, 1 + case / 14);
            // Les huit cases voisines : un saut s'y arrête au plus loin.
            for (x, y) in (2 * cx - 2..2 * cx + 4).flat_map(|x| (2 * cy - 2..2 * cy + 4).map(move |y| (x, y)))
            {
                let (x, y) = (x.min(31), y.min(31));
                assert!(
                    deux.octets[2 * (y * 32 + x) + 1] <= n[0][0][cy * 16 + cx][0],
                    "{cx} {cy} {x} {y}"
                );
            }
        }
    }

    /// Un nuage à portée compte, un nuage deux fois plus loin ne compte pas.
    #[test]
    fn autour_d_un_lieu_seuls_comptent_les_nuages_proches() {
        let claire = sommets(&image(4096, &[], [0, 90]));
        let tour = sommets(&image(4096, &[(2048, 2048, [200, 180])], [0, 90]));
        let plate = bases(&image(2048, &[], [40, 0]));
        let n = niveaux(
            &[&tour, &claire, &claire, &claire, &claire, &claire],
            &[&plate; 6],
        );
        let vers = |a: f64| Vec3::new(1.0, a, 0.0);
        assert_eq!(autour(&n, vers(0.009), 0.01), Some((40, 180)));
        assert_eq!(autour(&n, vers(0.020), 0.01), None);
    }

    #[test]
    fn une_direction_retrouve_sa_case() {
        for face in 0..6 {
            for (x, y) in [(0, 0), (3, 7), (7, 2)] {
                let place = |v: usize| (v as f64 + 0.5) / 8.0 * 2.0 - 1.0;
                assert_eq!(case_de(direction(face, place(x), place(y)), 8), (face, x, y));
            }
        }
    }
}
