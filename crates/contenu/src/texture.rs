//! Préparation d'une image pour le moteur graphique : niveaux de détail et compression par blocs.
//!
//! Les niveaux se moyennent en lumière, pas en valeurs codées : une ville vue de loin garde son éclat. Les blocs sont
//! ceux que lisent tous les GPU visés, Apple Silicon et Direct3D 12 : BC7 pour les couleurs, BC4 et BC5 pour une ou deux grandeurs.

use std::sync::LazyLock;

use crate::image::{Canaux, Image};

/// Sens des octets d'une image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codage {
    Srgb,
    Lineaire,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blocs {
    /// Couleur opaque, 16 octets pour 4 × 4 points, mode 6.
    Bc7,
    /// Une grandeur de 0 à 1, 8 octets pour 4 × 4 points.
    Bc4,
    /// Deux grandeurs indépendantes, 16 octets pour 4 × 4 points.
    Bc5,
}

impl Blocs {
    fn pour(c: Canaux) -> Self {
        match c {
            Canaux::Gris => Self::Bc4,
            Canaux::Deux => Self::Bc5,
            Canaux::Rgba => Self::Bc7,
        }
    }
    pub fn octets(self) -> usize {
        match self {
            Self::Bc7 | Self::Bc5 => 16,
            Self::Bc4 => 8,
        }
    }
}

/// Du plus fin au plus grossier, jusqu'au bloc unique.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    pub largeur: usize,
    pub hauteur: usize,
    pub blocs: Blocs,
    pub codage: Codage,
    pub niveaux: Vec<Vec<u8>>,
}

static VERS_LINEAIRE: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let c = i as f64 / 255.0;
        (if c <= 0.04045 {
            c / 12.92
        } else {
            kerr_mesures::math::exp(2.4 * kerr_mesures::math::ln((c + 0.055) / 1.055))
        }) as f32
    })
});

/// Table inverse, assez fine pour que l'aller-retour rende chaque octet.
static VERS_SRGB: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut o = 0usize;
    (0..=FINESSE)
        .map(|i| {
            let l = i as f32 / FINESSE as f32;
            while o < 255 && l >= (VERS_LINEAIRE[o] + VERS_LINEAIRE[o + 1]) * 0.5 {
                o += 1;
            }
            o as u8
        })
        .collect()
});
const FINESSE: usize = 65_535;

/// Moitié de la taille, chaque point étant la moyenne de quatre. Les côtés doivent être pairs, ou valoir un.
pub fn reduire(i: &Image, codage: Codage) -> Image {
    let n = i.canaux.nombre();
    let (l, h) = ((i.largeur / 2).max(1), (i.hauteur / 2).max(1));
    let (dx, dy) = (i.largeur.min(2) - 1, i.hauteur.min(2) - 1);
    let mut octets = Vec::with_capacity(l * h * n);
    for y in 0..h {
        let a = &i.octets[2 * y * dy * i.largeur * n..][..i.largeur * n];
        let b = &i.octets[(2 * y * dy + dy) * i.largeur * n..][..i.largeur * n];
        for x in 0..l {
            let (g, d) = (2 * x * dx * n, (2 * x * dx + dx) * n);
            for c in 0..n {
                let q = [a[g + c], a[d + c], b[g + c], b[d + c]];
                octets.push(if codage == Codage::Srgb && c < 3 {
                    let s: f32 = q.iter().map(|&o| VERS_LINEAIRE[usize::from(o)]).sum();
                    VERS_SRGB[(s * 0.25 * FINESSE as f32 + 0.5) as usize]
                } else {
                    ((q.iter().map(|&o| u32::from(o)).sum::<u32>() + 2) / 4) as u8
                });
            }
        }
    }
    Image {
        largeur: l,
        hauteur: h,
        canaux: i.canaux,
        octets,
    }
}

/// Comprime une image et ses niveaux. `sauter` niveaux fins sont laissés de côté : la qualité se règle ainsi.
///
/// `None` si un côté n'est pas une puissance de deux d'au moins quatre points une fois réduit.
pub fn comprimer(mut i: Image, codage: Codage, sauter: usize) -> Option<Texture> {
    for _ in 0..sauter {
        i = reduire(&i, codage);
    }
    if i.largeur.min(i.hauteur) < 4 || !i.largeur.is_power_of_two() || !i.hauteur.is_power_of_two() {
        return None;
    }
    let blocs = Blocs::pour(i.canaux);
    let (largeur, hauteur) = (i.largeur, i.hauteur);
    let mut niveaux = Vec::new();
    loop {
        niveaux.push(blocs_de(&i, blocs));
        if i.largeur == 1 && i.hauteur == 1 {
            break;
        }
        i = reduire(&i, codage);
    }
    Some(Texture {
        largeur,
        hauteur,
        blocs,
        codage,
        niveaux,
    })
}

/// Comprime une tuile de côté multiple de quatre, avec ce nombre de niveaux. Chaque niveau garde un côté entier.
pub fn comprimer_tuile(mut i: Image, codage: Codage, niveaux: usize) -> Texture {
    let blocs = Blocs::pour(i.canaux);
    let (largeur, hauteur) = (i.largeur, i.hauteur);
    let mut sortie = Vec::with_capacity(niveaux);
    for n in 0..niveaux {
        if n > 0 {
            i = reduire(&i, codage);
        }
        sortie.push(blocs_de(&i, blocs));
    }
    Texture {
        largeur,
        hauteur,
        blocs,
        codage,
        niveaux: sortie,
    }
}

fn blocs_de(i: &Image, blocs: Blocs) -> Vec<u8> {
    let n = i.canaux.nombre();
    let (bl, bh) = (i.largeur.div_ceil(4), i.hauteur.div_ceil(4));
    let mut sortie = Vec::with_capacity(bl * bh * blocs.octets());
    for by in 0..bh {
        for bx in 0..bl {
            // Un niveau plus petit qu'un bloc répète son bord.
            let place = |k: usize| {
                let x = (bx * 4 + k % 4).min(i.largeur - 1);
                let y = (by * 4 + k / 4).min(i.hauteur - 1);
                (y * i.largeur + x) * n
            };
            match blocs {
                Blocs::Bc4 => sortie.extend(bc4(&std::array::from_fn(|k| i.octets[place(k)]))),
                Blocs::Bc5 => {
                    for c in 0..2 {
                        sortie.extend(bc4(&std::array::from_fn(|k| i.octets[place(k) + c])));
                    }
                }
                Blocs::Bc7 => sortie.extend(bc7(&std::array::from_fn(|k| {
                    let p = place(k);
                    [i.octets[p], i.octets[p + 1], i.octets[p + 2]]
                }))),
            }
        }
    }
    sortie
}

/// BC4 : deux extrêmes et six valeurs entre eux.
fn bc4(v: &[u8; 16]) -> [u8; 8] {
    let (min, max) = v.iter().fold((255, 0), |(a, b), &x| (a.min(x), b.max(x)));
    let mut sortie = [max, min, 0, 0, 0, 0, 0, 0];
    if min == max {
        return sortie;
    }
    let (a, etendue) = (u32::from(min), u32::from(max - min));
    let mut indices = 0u64;
    for (k, &x) in v.iter().enumerate() {
        // Rang de 0 (min) à 7 (max), arrondi. Le format range max en 0, min en 1, puis de max vers min.
        let rang = ((u32::from(x) - a) * 14 + etendue) / (2 * etendue);
        let code = match rang {
            7 => 0,
            0 => 1,
            r => 8 - r,
        };
        indices |= u64::from(code) << (3 * k);
    }
    sortie[2..].copy_from_slice(&indices.to_le_bytes()[..6]);
    sortie
}

const POIDS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

type Rvb = [f32; 3];

fn melange(a: Rvb, b: Rvb, f: impl Fn(f32, f32) -> f32) -> Rvb {
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
}
fn produit(a: Rvb, b: Rvb) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// BC7 mode 6, opaque : deux couleurs de sept bits et un bit commun, quinze pas entre elles.
fn bc7(v: &[[u8; 3]; 16]) -> [u8; 16] {
    let p = v.map(|c| c.map(f32::from));
    let moyenne = p
        .iter()
        .fold([0.0; 3], |s, &c| melange(s, c, |a, b| a + b / 16.0));
    // Direction de plus grande dispersion, par itérations de la puissance.
    let mut cov = [[0.0f32; 3]; 3];
    for &c in &p {
        let d = melange(c, moyenne, |a, b| a - b);
        for (l, &x) in cov.iter_mut().zip(&d) {
            *l = melange(*l, d, |a, b| a + b * x);
        }
    }
    let mut axe = [cov[0][0] + 1e-3, cov[1][1] + 1.1e-3, cov[2][2] + 0.9e-3];
    for _ in 0..6 {
        let n = cov.map(|l| produit(l, axe));
        let m = n.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        if m < 1e-6 {
            break;
        }
        axe = n.map(|x| x / m);
    }
    let long = produit(axe, axe).max(1e-12);
    let (mut bas, mut haut) = (0.0f32, 0.0f32);
    for &c in &p {
        let t = produit(melange(c, moyenne, |a, b| a - b), axe) / long;
        (bas, haut) = (bas.min(t), haut.max(t));
    }
    let bout = |t: f32| melange(moyenne, axe, |m, a| m + a * t);
    let mut meilleur = essayer(&p, bout(bas), bout(haut));
    // Les extrêmes choisis, un ajustement aux moindres carrés déplace les bouts vers ce que les indices demandent.
    for _ in 0..2 {
        let Some((a, b)) = ajuster(&p, &meilleur.2) else {
            break;
        };
        let e = essayer(&p, a, b);
        if e.3 >= meilleur.3 {
            break;
        }
        meilleur = e;
    }
    let (mut a, mut b, mut i, _) = meilleur;
    // Le premier indice s'écrit sur trois bits : il doit être dans la moitié basse.
    if i[0] >= 8 {
        std::mem::swap(&mut a, &mut b);
        i = i.map(|k| 15 - k);
    }
    let mut bits = 1u128 << 6;
    let mut place = 7;
    let mut ecrire = |v: u8, n: u32| {
        bits |= u128::from(v) << place;
        place += n;
    };
    for c in 0..3 {
        ecrire(a[c], 7);
        ecrire(b[c], 7);
    }
    ecrire(127, 7);
    ecrire(127, 7);
    ecrire(1, 1);
    ecrire(1, 1);
    ecrire(i[0], 3);
    for &k in &i[1..] {
        ecrire(k, 4);
    }
    bits.to_le_bytes()
}

/// Bouts en sept bits, indices et erreur quadratique pour ces deux couleurs.
fn essayer(p: &[Rvb; 16], a: Rvb, b: Rvb) -> ([u8; 3], [u8; 3], [u8; 16], f32) {
    // Le bit commun vaut un : la valeur rendue est 2v + 1, et l'opacité atteint exactement 255.
    // Une valeur paire tombe entre deux codes : un bout descend, l'autre monte, et le milieu la rend exactement.
    // Arrondir les deux vers le haut éclaircirait toute la carte d'un demi-niveau.
    let qa = a.map(|x| ((x * 0.5).ceil() - 1.0).clamp(0.0, 127.0) as u8);
    let qb = b.map(|x| (x * 0.5).clamp(0.0, 127.0) as u8);
    let (ra, rb) = (qa.map(|x| i32::from(x) * 2 + 1), qb.map(|x| i32::from(x) * 2 + 1));
    let palette: [Rvb; 16] = std::array::from_fn(|k| {
        std::array::from_fn(|c| (((64 - POIDS[k]) * ra[c] + POIDS[k] * rb[c] + 32) >> 6) as f32)
    });
    let d = melange(palette[15], palette[0], |x, y| x - y);
    let n = produit(d, d);
    let mut erreur = 0.0;
    let indices = std::array::from_fn(|k| {
        let ecart = |i: usize| {
            let e = melange(p[k], palette[i], |x, y| x - y);
            produit(e, e)
        };
        let t = if n > 0.0 {
            produit(melange(p[k], palette[0], |x, y| x - y), d) / n
        } else {
            0.0
        };
        // La projection donne le bon indice à une unité près : les poids ne sont pas tout à fait réguliers.
        let i = (t * 15.0 + 0.5).clamp(0.0, 15.0) as usize;
        let (mut m, mut e) = (i, ecart(i));
        for j in [i.saturating_sub(1), (i + 1).min(15)] {
            let f = ecart(j);
            if f < e {
                (m, e) = (j, f);
            }
        }
        erreur += e;
        m as u8
    });
    (qa, qb, indices, erreur)
}

fn ajuster(p: &[Rvb; 16], indices: &[u8; 16]) -> Option<(Rvb, Rvb)> {
    let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    let (mut pa, mut pb) = ([0.0; 3], [0.0; 3]);
    for (&c, &i) in p.iter().zip(indices) {
        let b = POIDS[usize::from(i)] as f32 / 64.0;
        let a = 1.0 - b;
        (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
        pa = melange(pa, c, |s, x| s + a * x);
        pb = melange(pb, c, |s, x| s + b * x);
    }
    let det = aa * bb - ab * ab;
    (det > 1e-3).then(|| {
        (
            melange(pa, pb, |x, y| (x * bb - y * ab) / det),
            melange(pa, pb, |x, y| (y * aa - x * ab) / det),
        )
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    use proptest::prelude::*;

    /// Des couleurs posées exactement aux seize poids rendent les deux bouts dont elles viennent.
    #[test]
    fn l_ajustement_retrouve_les_bouts() {
        let (a, b) = ([10.0f32, 200.0, 90.0], [250.0f32, 20.0, 91.0]);
        let entre = |i: u8| {
            let t = POIDS[usize::from(i)] as f32 / 64.0;
            std::array::from_fn(|c| a[c] * (1.0 - t) + b[c] * t)
        };
        let suites: [[u8; 16]; 3] = [
            std::array::from_fn(|k| k as u8),
            std::array::from_fn(|k| (k as u8 * 7) % 5),
            std::array::from_fn(|k| if k == 0 { 15 } else { 2 }),
        ];
        for indices in suites {
            let (x, y) = ajuster(&indices.map(entre), &indices).unwrap();
            for c in 0..3 {
                assert!(
                    (x[c] - a[c]).abs() < 0.01 && (y[c] - b[c]).abs() < 0.01,
                    "{x:?} {y:?}"
                );
            }
        }
        // Un seul indice ne dit rien de deux bouts.
        for i in [0, 6, 15] {
            assert_eq!(ajuster(&[entre(i); 16], &[i; 16]), None);
        }
    }

    /// Décodeurs écrits depuis la spécification, sans rien partager avec les codeurs.
    fn decoder_bc4(b: &[u8]) -> [u8; 16] {
        let (r0, r1) = (u32::from(b[0]), u32::from(b[1]));
        let mut t = [0u8; 8];
        t[..6].copy_from_slice(&b[2..8]);
        let bits = u64::from_le_bytes(t);
        std::array::from_fn(|k| {
            let c = (bits >> (3 * k) & 7) as u32;
            let v = match (c, r0 > r1) {
                (0, _) => r0,
                (1, _) => r1,
                (c, true) => ((8 - c) * r0 + (c - 1) * r1 + 3) / 7,
                (6, false) => 0,
                (7, false) => 255,
                (c, false) => ((6 - c) * r0 + (c - 1) * r1 + 2) / 5,
            };
            v as u8
        })
    }
    fn decoder_bc7(b: &[u8]) -> [[u8; 4]; 16] {
        let bits = u128::from_le_bytes(b.try_into().unwrap());
        assert_eq!(bits & 0x7f, 0x40, "mode 6");
        let champ = |place: u32, n: u32| (bits >> place & ((1 << n) - 1)) as u32;
        let (pa, pb) = (champ(63, 1), champ(64, 1));
        let a: [u32; 4] = std::array::from_fn(|c| champ(7 + 14 * c as u32, 7) << 1 | pa);
        let b: [u32; 4] = std::array::from_fn(|c| champ(14 + 14 * c as u32, 7) << 1 | pb);
        std::array::from_fn(|k| {
            let i = if k == 0 {
                champ(65, 3)
            } else {
                champ(64 + 4 * k as u32, 4)
            };
            let w = POIDS[i as usize] as u32;
            std::array::from_fn(|c| (((64 - w) * a[c] + w * b[c] + 32) >> 6) as u8)
        })
    }
    fn image(l: usize, h: usize, canaux: Canaux, f: impl Fn(usize, usize, usize) -> u8) -> Image {
        let n = canaux.nombre();
        let octets = (0..l * h * n).map(|i| f(i / n % l, i / n / l, i % n)).collect();
        Image {
            largeur: l,
            hauteur: h,
            canaux,
            octets,
        }
    }

    #[test]
    fn aller_retour_srgb() {
        for o in 0..=255usize {
            let l = VERS_LINEAIRE[o];
            assert_eq!(usize::from(VERS_SRGB[(l * FINESSE as f32 + 0.5) as usize]), o);
        }
    }

    /// Un damier noir et blanc renvoie la moitié de la lumière : 188 en sRGB, et non 128.
    #[test]
    fn moyenne_en_lumiere() {
        let damier = |c| {
            image(
                4,
                4,
                c,
                |x, y, k| if k == 3 || (x + y) % 2 == 0 { 255 } else { 0 },
            )
        };
        let r = reduire(&damier(Canaux::Rgba), Codage::Srgb);
        assert_eq!(&r.octets[..4], &[188, 188, 188, 255]);
        assert_eq!((r.largeur, r.hauteur), (2, 2));
        assert_eq!(reduire(&damier(Canaux::Gris), Codage::Lineaire).octets, [128; 4]);
        let ligne = image(2, 1, Canaux::Gris, |x, _, _| if x == 0 { 10 } else { 20 });
        assert_eq!(reduire(&ligne, Codage::Lineaire).octets, [15]);
    }

    #[test]
    fn niveaux_complets() {
        let t = comprimer(image(16, 8, Canaux::Rgba, |_, _, _| 255), Codage::Srgb, 0).unwrap();
        let tailles: Vec<usize> = t.niveaux.iter().map(Vec::len).collect();
        assert_eq!(tailles, [128, 32, 16, 16, 16]);
        assert_eq!((t.largeur, t.hauteur, t.blocs), (16, 8, Blocs::Bc7));
        let t = comprimer(image(16, 8, Canaux::Gris, |_, _, _| 7), Codage::Lineaire, 1).unwrap();
        assert_eq!((t.largeur, t.niveaux.len(), t.niveaux[0].len()), (8, 4, 16));
        assert!(comprimer(image(12, 8, Canaux::Gris, |_, _, _| 7), Codage::Lineaire, 0).is_none());
        assert!(comprimer(image(8, 8, Canaux::Gris, |_, _, _| 7), Codage::Lineaire, 2).is_none());
    }

    #[test]
    fn unis_et_degrades_fideles() {
        for g in [0u8, 1, 2, 127, 254, 255] {
            assert_eq!(decoder_bc4(&bc4(&[g; 16])), [g; 16]);
            // Une couleur unie revient exacte. Seul le noir remonte d'un niveau, faute de code pour lui.
            for p in decoder_bc7(&bc7(&[[g, 255 - g, 90]; 16])) {
                assert_eq!(p, [g.max(1), (255 - g).max(1), 90, 255]);
            }
        }
        // Un dégradé de couleur sur une droite : deux niveaux d'écart au plus.
        let d: [[u8; 3]; 16] =
            std::array::from_fn(|k| [40 + 4 * k as u8, 200 - 3 * k as u8, 30 + 6 * k as u8]);
        for (p, v) in decoder_bc7(&bc7(&d)).iter().zip(d) {
            assert!((0..3).all(|c| p[c].abs_diff(v[c]) <= 2), "{p:?} {v:?}");
        }
    }

    /// Vraie carte : la compression garde l'image. 40 dB, soit 2,5 niveaux d'écart quadratique moyen.
    #[test]
    fn photographie_fidele() {
        let f = format!("{}/../../contenu/terre/jour/xp.jpg", env!("CARGO_MANIFEST_DIR"));
        let i = crate::image::jpeg("xp", &std::fs::read(f).unwrap(), Canaux::Rgba).unwrap();
        let t = comprimer(i.clone(), Codage::Srgb, 0).unwrap();
        assert_eq!((t.niveaux.len(), t.niveaux[0].len()), (13, 4096 * 4096));
        let (mut carres, mut glissement) = (0.0f64, [0i64; 3]);
        for (n, b) in t.niveaux[0].as_chunks::<16>().0.iter().enumerate() {
            let (bx, by) = (n % 1024 * 4, n / 1024 * 4);
            for (k, p) in decoder_bc7(b).iter().enumerate() {
                let o = ((by + k / 4) * 4096 + bx + k % 4) * 4;
                for (c, g) in glissement.iter_mut().enumerate() {
                    *g += i64::from(p[c]) - i64::from(i.octets[o + c]);
                }
                carres += (0..3)
                    .map(|c| f64::from(p[c].abs_diff(i.octets[o + c])))
                    .map(|e| e * e)
                    .sum::<f64>();
            }
        }
        let moyenne = carres / (3.0 * 4096.0 * 4096.0);
        assert!(moyenne < 6.5, "erreur quadratique moyenne {moyenne}");
        // La carte ne s'éclaircit ni ne se teinte.
        let glissement = glissement.map(|g| g as f64 / (4096.0 * 4096.0));
        assert!(glissement.iter().all(|g| g.abs() < 0.2), "{glissement:?}");
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..ProptestConfig::default() })]

        /// L'erreur ne dépasse jamais un demi-pas entre les extrêmes du bloc, plus l'arrondi du décodeur.
        #[test]
        fn bc4_borne(v in prop::array::uniform16(any::<u8>())) {
            let (min, max) = (*v.iter().min().unwrap(), *v.iter().max().unwrap());
            for (a, b) in decoder_bc4(&bc4(&v)).iter().zip(v) {
                prop_assert!(f32::from(a.abs_diff(b)) <= f32::from(max - min) / 14.0 + 1.0);
            }
        }

        /// Bruit quelconque : la couleur reste entre les extrêmes du bloc, et l'erreur sous la dispersion.

        /// Jamais pire qu'un bloc uni à sa couleur moyenne, à l'arrondi près. Seize couleurs au hasard ne tiennent pas
        /// sur une droite : leur moyenne peut glisser. Sur une vraie carte, `photographie_fidele` la contrôle.
        #[test]
        fn bc7_borne(v in prop::collection::vec(prop::array::uniform3(any::<u8>()), 16)) {
            let v: [[u8; 3]; 16] = v.try_into().unwrap();
            let r = decoder_bc7(&bc7(&v));
            let somme = |f: &dyn Fn(usize, usize) -> f32| (0..48).map(|i| f(i / 3, i % 3)).map(|x| x * x).sum::<f32>();
            let moyenne: [f32; 3] = std::array::from_fn(|c| v.iter().map(|p| f32::from(p[c])).sum::<f32>() / 16.0);
            let erreur = somme(&|k, c| f32::from(r[k][c]) - f32::from(v[k][c]));
            let dispersion = somme(&|k, c| moyenne[c] - f32::from(v[k][c]));
            prop_assert!(erreur <= dispersion + 60.0, "{erreur} {dispersion}");
        }
    }
}
