//! Quantités de lumière : étoiles, planètes, clairs de Terre et de Lune, ombre d'un corps entouré d'air.
//!
//! Le blanc de référence est la lumière du Soleil hors de l'air.

use kerr_contenu::scene::Atmosphere;
use kerr_mesures::math::{PI, acos, asin, cos, exp, ln, racine, sin};

/// Éclairement d'une étoile de magnitude visuelle nulle [lux].
const MAGNITUDE_ZERO: f64 = 2.54e-6;
const TEMPERATURE_SOLEIL: f64 = 5772.0;

pub fn eclairement(magnitude: f64) -> f64 {
    MAGNITUDE_ZERO * exp(-0.4 * core::f64::consts::LN_10 * magnitude)
}

/// Température effective d'une étoile d'après son indice B − V (Ballesteros, 2012) [K].
pub fn temperature(bv: f64) -> f64 {
    let c = 0.92 * bv.clamp(-0.4, 2.0);
    4600.0 * (1.0 / (c + 1.7) + 1.0 / (c + 0.62))
}

/// Couleur d'un corps noir rapportée à celle du Soleil, de luminance un.
pub fn couleur(temperature: f64) -> [f64; 3] {
    // Longueurs d'onde moyennes des trois primaires [m].
    let planck = |l: f64, t: f64| 1.0 / (exp(1.438_776_877e-2 / (l * t)) - 1.0);
    let c = [611e-9, 549e-9, 465e-9].map(|l| planck(l, temperature) / planck(l, TEMPERATURE_SOLEIL));
    let y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    c.map(|x| x / y)
}

/// Magnitude d'une planète réduite à un point (Mallama et Hilton, 2018, termes principaux). Distances en unités
/// astronomiques, phase en degrés. `None` : pas de loi connue ici.
pub fn magnitude_planete(
    naif: i32,
    distance: f64,
    distance_soleil: f64,
    phase: f64,
) -> Option<([f64; 3], f64)> {
    let g = phase;
    let (v, bv) = match naif {
        1 => (
            -0.613
                + g * (6.328e-2
                    + g * (-1.6336e-3
                        + g * (3.3644e-5 + g * (-3.4265e-7 + g * (1.6893e-9 - g * 3.0334e-12))))),
            0.97,
        ),
        2 if g < 163.7 => (
            -4.384 + g * (-1.044e-3 + g * (3.687e-4 + g * (-2.814e-6 + g * 8.938e-9))),
            0.81,
        ),
        2 => (236.058_28 + g * (-2.819_14 + g * 8.390_34e-3), 0.81),
        4 => (-1.601 + 0.022_67 * g, 1.43),
        5 => (-9.395 + g * (-3.7e-4 + g * 6.16e-4), 0.87),
        // Anneaux vus à leur ouverture moyenne : l'erreur atteint une demi-magnitude.
        6 => (-9.3 + 0.044 * g, 1.04),
        _ => return None,
    };
    let m = v + 5.0 * ln(distance * distance_soleil) / core::f64::consts::LN_10;
    // La couleur d'une planète est celle du Soleil qu'elle renvoie, modifiée par sa surface.
    Some((couleur(temperature(bv)), m))
}

/// Éclat d'un corps sans air selon la phase, relativement à la pleine phase : loi mesurée sur la Lune (Allen, 1976).
fn eclat_lunaire(degres: f64) -> f64 {
    let g2 = degres * degres;
    exp(-0.4 * core::f64::consts::LN_10 * (0.026 * degres + 4.0e-9 * g2 * g2))
}

/// Loi de réflexion du sol poudreux, la même que dans `roche.wgsl`. Angles en radians.
fn reflexion(mu0: f64, mu: f64, g: f64) -> f64 {
    let d = g.to_degrees();
    let part = (1.0 + d * (-0.019 + d * (2.42e-4 - 1.46e-6 * d))).clamp(0.0, 1.0);
    part * 2.0 * mu0 / (mu0 + mu) + (1.0 - part) * mu0
}

/// Flux d'une sphère unie suivant cette loi, à la phase g, relativement à la pleine phase.
fn flux_sphere(g: f64) -> f64 {
    const N: usize = 128;
    let mut somme = 0.0;
    for i in 0..N {
        // Longitude comptée depuis l'observateur, latitude photométrique : seule la part éclairée et vue compte.
        let l = g - PI / 2.0 + (PI - g) * (i as f64 + 0.5) / N as f64;
        for j in 0..N {
            let b = PI * ((j as f64 + 0.5) / N as f64 - 0.5);
            let (mu0, mu) = (cos(b) * cos(l - g), cos(b) * cos(l));
            somme += reflexion(mu0, mu, g) * mu * cos(b);
        }
    }
    somme * (PI - g) / N as f64 * PI / N as f64 / PI
}

/// Facteur de phase du sol, degré par degré, qui donne au globe entier l'éclat mesuré. Au-delà de 150°, où la mesure
/// manque, la dernière valeur est gardée.
pub(crate) fn phases() -> [f32; 184] {
    let mut dernier = 1.0;
    std::array::from_fn(|i| {
        if i <= 150 {
            let g = i as f64;
            dernier = eclat_lunaire(g) / flux_sphere(g.to_radians());
        }
        dernier as f32
    })
}

/// Éclairement que renvoie un corps vers un voisin, par couleur [lux].
///
/// `eclairement` : celui de l'étoile au corps. `rapport` : rayon du corps divisé par la distance au voisin.
pub fn clair(eclairement: f64, albedo: [f64; 3], air: bool, phase: f64, rapport: f64) -> [f64; 3] {
    let loi = if air {
        // Sphère mate.
        (sin(phase) + (PI - phase) * cos(phase)) / PI
    } else {
        eclat_lunaire(phase.to_degrees())
    };
    albedo.map(|a| eclairement * a * loi * rapport * rapport)
}

/// Albédo géométrique de la Terre par couleur, nuages et air compris : 0,242 en visuel (Robinson, 2025), 0,21 à 0,22 en
/// rouge et 0,27 à 0,28 en bleu (EPIC, Yang et al., 2018). La valeur courante de 0,434 vient d'un angle mal calculé.
pub const ALBEDO_TERRE: [f64; 3] = [0.215, 0.245, 0.280];

/// Aire commune à deux disques de rayons 1 et r, centres distants de d, en part du premier.
fn commun(r: f64, d: f64) -> f64 {
    if d >= 1.0 + r {
        return 0.0;
    }
    if d <= (r - 1.0).abs() {
        return r.min(1.0) * r.min(1.0);
    }
    let a = acos(((d * d + 1.0 - r * r) / (2.0 * d)).clamp(-1.0, 1.0));
    let b = acos(((d * d + r * r - 1.0) / (2.0 * d * r)).clamp(-1.0, 1.0));
    let t = ((1.0 + r - d) * (d + 1.0 - r) * (d - 1.0 + r) * (d + 1.0 + r)).max(0.0);
    (a + r * r * b - 0.5 * racine(t)) / PI
}

/// Part visible d'une étoile de rayon apparent `etoile` derrière un disque de rayon `ecran`, centres séparés de `ecart`.
pub fn part_visible(etoile: f64, ecran: f64, ecart: f64) -> f64 {
    1.0 - commun(ecran / etoile, ecart / etoile)
}

/// Lumière courbée par l'air d'un corps dans son ombre, selon la distance au centre de 0 à 1,5 rayon apparent.
///
/// `rayon` et `distance` en mètres, `etoile` : rayon apparent de l'étoile. Chaque couche d'air dévie la lumière d'autant
/// plus qu'elle est dense, l'étale et la rougit. Les nuages arrêtent une part des huit premiers kilomètres.
pub(crate) fn penombre(air: &Atmosphere, rayon: f64, distance: f64, etoile: f64) -> [[f32; 4]; 64] {
    // Double de la réfraction à l'horizon, 34 minutes d'arc, pour une traversée entière au ras du sol.
    let deviation = 2.0 * 34.0 / 60.0 * PI / 180.0;
    let taille = asin((rayon / distance).min(1.0));
    let mut table = [[0.0f32; 4]; 64];
    const COUCHES: usize = 400;
    let couche = |k: usize| {
        // Couches serrées vers le sol, d'où vient la lumière du centre de l'ombre.
        let u = k as f64 / COUCHES as f64;
        let h = air.sommet * u * u;
        // Direction où sort le rayon entré parallèle à l'axe, vue du point éclairé, en rayons apparents.
        let x =
            (asin(((rayon + h) / distance).min(1.0)) - deviation * exp(-h / air.hauteur_molecules)) / taille;
        (h, x)
    };
    for k in 0..COUCHES {
        let ((h0, x0), (h1, x1)) = (couche(k), couche(k + 1));
        let h = 0.5 * (h0 + h1);
        // Épaisseur traversée par une corde rasante dans une couche exponentielle.
        let corde = |hauteur: f64| racine(2.0 * PI * rayon * hauteur) * exp(-h / hauteur);
        let ozone = {
            // Triangle intégré le long de la corde.
            let n = 40;
            let demi = racine(2.0 * rayon * (air.sommet - h).max(1.0));
            (0..n)
                .map(|i| {
                    let s = demi * (f64::from(i) + 0.5) / f64::from(n);
                    let z = h + s * s / (2.0 * rayon);
                    (1.0 - (z - air.altitude_ozone).abs() / air.demi_epaisseur_ozone).max(0.0)
                })
                .sum::<f64>()
                * 2.0
                * demi
                / f64::from(n)
        };
        let aerosols = (air.aerosols_diffusion + air.aerosols_absorption) * corde(air.hauteur_aerosols);
        let degage = (0.35 + 0.65 * h / 8_000.0).min(1.0);
        let passe: [f64; 3] = std::array::from_fn(|c| {
            degage * exp(-(air.molecules[c] * corde(air.hauteur_molecules) + aerosols + air.ozone[c] * ozone))
        });
        // L'anneau d'air a une aire fixe. Sa lumière part vers l'anneau de directions entre x0 et x1.
        let r = (rayon + h) / rayon;
        let anneau = 2.0 * r * (h1 - h0) / rayon;
        for (i, t) in table.iter_mut().enumerate() {
            let d = i as f64 / 63.0 * 1.5;
            // Un point à la distance d reçoit cette couche si l'étoile, élargie à son disque, recouvre l'anneau.
            let s = etoile / taille;
            let (a, b) = (x0.abs().min(x1.abs()), x0.abs().max(x1.abs()));
            let b = b.max(a + 1e-6);
            let recouvre = (commun(b / s, d / s) - commun(a / s, d / s)).max(0.0);
            let part = anneau * recouvre / (b * b - a * a);
            for c in 0..3 {
                t[c] += (part * passe[c]) as f32;
            }
        }
    }
    table
}

/// Lit [`penombre`] à `ecart` rayons apparents du centre, comme `eclairee` dans `roche.wgsl`.
pub(crate) fn lire_penombre(table: &[[f32; 4]; 64], ecart: f64) -> [f64; 3] {
    let x = (ecart / 1.5).clamp(0.0, 1.0) * 63.0;
    let i = (x as usize).min(62);
    let part = x - i as f64;
    [0, 1, 2].map(|c| f64::from(table[i][c]) * (1.0 - part) + f64::from(table[i + 1][c]) * part)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn eclairements_connus() {
        // Pleine Lune, magnitude −12,73 : un quart à un tiers de lux.
        assert!((0.25..0.35).contains(&eclairement(-12.73)));
        let lune = clair(133_000.0, [0.12; 3], false, 0.0, 1737.4 / 384_400.0);
        assert!((0.28..0.36).contains(&lune[1]), "{lune:?}");
        // Pleine Terre vue de la Lune : une petite dizaine de lux.
        let terre = clair(133_000.0, ALBEDO_TERRE, true, 0.0, 6371.0 / 384_400.0);
        assert!((8.0..10.0).contains(&terre[1]), "{terre:?}");
    }

    #[test]
    fn couleurs_d_etoiles() {
        assert!(
            (temperature(0.656) - 5772.0).abs() < 60.0,
            "{}",
            temperature(0.656)
        );
        let soleil = couleur(TEMPERATURE_SOLEIL);
        assert!(soleil.iter().all(|c| (c - 1.0).abs() < 1e-12));
        let (rigel, betelgeuse) = (couleur(12_000.0), couleur(3_500.0));
        assert!(rigel[2] > rigel[0] && betelgeuse[0] > betelgeuse[2]);
    }

    /// Vénus à son plus brillant, Jupiter et Mars à l'opposition : magnitudes d'almanach à 0,15 près.
    #[test]
    fn planetes() {
        let m = |n, d, r, g| magnitude_planete(n, d, r, g).unwrap().1;
        assert!(
            (m(2, 0.43, 0.723, 118.0) + 4.9).abs() < 0.15,
            "{}",
            m(2, 0.43, 0.723, 118.0)
        );
        assert!(
            (m(5, 4.2, 5.2, 0.0) + 2.70).abs() < 0.15,
            "{}",
            m(5, 4.2, 5.2, 0.0)
        );
        assert!(
            (m(4, 0.38, 1.38, 3.0) + 2.9).abs() < 0.2,
            "{}",
            m(4, 0.38, 1.38, 3.0)
        );
        assert!(magnitude_planete(9, 1.0, 1.0, 0.0).is_none());
    }

    #[test]
    fn phases_de_la_lune() {
        // À pleine phase, chaque point du sol poudreux a le même éclat : le globe en a un unité.
        assert!((flux_sphere(1e-6) - 1.0).abs() < 1e-3, "{}", flux_sphere(1e-6));
        let p = phases();
        assert!((p[0] - 1.0).abs() < 1e-2);
        assert!(p.iter().all(|x| x.is_finite() && *x > 0.0 && *x < 2.0), "{p:?}");
        // Au premier quartier, la Lune entière éclaire onze fois moins qu'à la pleine Lune.
        assert!((1.0 / eclat_lunaire(90.0) - 11.0).abs() < 2.0);
    }

    /// Éclipse de Lune : bord d'ombre sombre mais visible, centre rouge, et rien hors de l'ombre que l'air n'ajoute.
    #[test]
    fn ombre_rouge() {
        let air = Atmosphere {
            sommet: 1e5,
            molecules: [5.802e-6, 13.558e-6, 33.1e-6],
            hauteur_molecules: 8e3,
            aerosols_diffusion: 3.996e-6,
            aerosols_absorption: 0.444e-6,
            hauteur_aerosols: 1.2e3,
            asymetrie: 0.8,
            ozone: [0.65e-6, 1.881e-6, 0.085e-6],
            altitude_ozone: 2.5e4,
            demi_epaisseur_ozone: 1.5e4,
        };
        let t = penombre(&air, 6.371e6, 3.844e8, 0.004_65);
        let centre = t[0];
        // Une Lune totalement éclipsée est dix mille à un million de fois moins éclairée.
        assert!((1e-6..1e-3).contains(&centre[0]), "{centre:?}");
        assert!(centre[0] > 3.0 * centre[1] && centre[1] > centre[2], "{centre:?}");
        assert!(
            t[30][0] > t[0][0] * 0.5 && t[63][0] < 0.2,
            "{:?} {:?}",
            t[30],
            t[63]
        );
    }
}
