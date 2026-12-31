//! Problème à deux corps en variables universelles : ellipse, parabole et hyperbole par la même équation.

use kerr_mesures::math::{TAU, atan2, cbrt, hypot, ln, racine, sin, sinh};
use kerr_mesures::repere::Vec3;

/// Constante gravitationnelle de la Terre de WGS 84, atmosphère comprise [m³/s²].
pub const MU_TERRE: f64 = 3.986_004_418e14;

/// Newton converge en 14 itérations au plus sur les orbites courantes. La bissection seule en demanderait plus de
/// cinquante.
const ITERATIONS: usize = 40;
/// Pour une hyperbole rapide suivie longtemps, l'intervalle de départ est bien trop grand et le temps y croît comme une
/// exponentielle : Newton n'y gagne qu'une unité d'anomalie par pas. L'exponentielle déborde vers 700.
const ITERATIONS_LONGUES: usize = 1000;

/// Au-dessous, les fonctions de Stumpff viennent de leurs séries. Les parties enregistrées dépendent de cette valeur
/// au dernier bit : elle ne change pas.
const SERIE: f64 = 0.1;
/// Seuil du second essai. `r − sin r` perd ses chiffres quand z tend vers 0, une soixantaine d'arrondis juste au-dessus
/// de 0,1 : pour quelques orbites presque paraboliques, le temps écoulé tremble plus que la tolérance et Newton ne
/// conclut pas. À 3, la forme fermée est juste et douze termes suffisent encore à la série.
const SERIE_LONGUE: f64 = 3.0;

/// Fonctions de Stumpff C(z) et S(z), par leurs séries si |z| < `serie`.
fn stumpff(z: f64, serie: f64) -> (f64, f64) {
    if z.abs() < serie {
        // Séries : les formules fermées perdent leurs chiffres quand z tend vers 0.
        let (mut c, mut s, mut tc, mut ts) = (0.0, 0.0, 0.5, 1.0 / 6.0);
        let mut k = 0.0;
        for _ in 0..12 {
            c += tc;
            s += ts;
            k += 2.0;
            tc *= -z / ((k + 1.0) * (k + 2.0));
            ts *= -z / ((k + 2.0) * (k + 3.0));
        }
        (c, s)
    } else if z > 0.0 {
        let r = racine(z);
        let d = sin(r / 2.0);
        (2.0 * d * d / z, (r - sin(r)) / (z * r))
    } else {
        let r = racine(-z);
        let d = sinh(r / 2.0);
        (2.0 * d * d / -z, (sinh(r) - r) / (-z * r))
    }
}

/// Position et vitesse après `t` secondes (négatif admis). `None` si l'état est dégénéré (centre, non fini)
/// ou si l'équation n'a pas convergé : l'appelant ne reçoit jamais une trajectoire douteuse.
pub fn propager(mu: f64, r0: Vec3, v0: Vec3, t: f64) -> Option<(Vec3, Vec3)> {
    let rn = r0.norme();
    if !(mu > 0.0 && rn > 0.0 && r0.est_fini() && v0.est_fini() && t.is_finite()) {
        return None;
    }
    if t == 0.0 {
        return Some((r0, v0));
    }
    // Dans cet ordre : une orbite déjà résolue garde ses bits, les essais suivants ne servent qu'aux autres.
    [
        (SERIE, ITERATIONS),
        (SERIE_LONGUE, ITERATIONS),
        (SERIE_LONGUE, ITERATIONS_LONGUES),
    ]
    .into_iter()
    .find_map(|(serie, iterations)| resoudre(mu, r0, v0, t, serie, iterations))
}

fn resoudre(mu: f64, r0: Vec3, v0: Vec3, t: f64, serie: f64, iterations: usize) -> Option<(Vec3, Vec3)> {
    let rn = r0.norme();
    let rmu = racine(mu);
    let sigma = r0.scalaire(v0) / rmu;
    let alpha = 2.0 / rn - v0.scalaire(v0) / mu;
    // Temps écoulé, taille de ses termes et rayon en fonction de l'anomalie universelle. Le temps croît
    // strictement avec chi.
    let evaluer = |chi: f64| {
        let x2 = chi * chi;
        let (c, s) = stumpff(alpha * x2, serie);
        let (t1, t2, t3) = (sigma * x2 * c, (1.0 - alpha * rn) * x2 * chi * s, rn * chi);
        let rayon = x2 * c + sigma * chi * (1.0 - alpha * x2 * s) + rn * (1.0 - alpha * x2 * c);
        (t1 + t2 + t3, t1.abs() + t2.abs() + t3.abs(), rayon, c, s)
    };
    let but = rmu * t;
    let sens = if t > 0.0 { 1.0 } else { -1.0 };
    // Encadrement, puis Newton ramené par bissection quand il sort de l'intervalle.
    let mut bas = 0.0;
    let mut haut = if alpha * rn > 1e-6 {
        // Ellipse : l'avance moyenne, plus un tour.
        sens * (but.abs() * alpha + TAU / racine(alpha))
    } else {
        // Parabole (équation de Barker) ou hyperbole.
        sens * cbrt(6.0 * but.abs())
    };
    while (evaluer(haut).0 - but) * sens < 0.0 {
        bas = haut;
        haut *= 2.0;
    }
    // Premier ordre pour un temps court, milieu de l'intervalle sinon.
    let mut chi = if (but / rn - haut) * sens < 0.0 {
        but / rn
    } else {
        (bas + haut) / 2.0
    };
    let mut converge = None;
    for _ in 0..iterations {
        let (temps, taille, rayon, c, s) = evaluer(chi);
        let ecart = temps - but;
        // Au-dessous de l'arrondi des termes et du dernier bit de chi, une correction de plus n'apprend rien.
        // Un débordement n'est pas une solution : chi est trop grand, l'intervalle se resserre.
        let tolerance = 4.0 * f64::EPSILON * (taille + rayon * chi.abs());
        if tolerance.is_finite() && ecart.abs() <= tolerance {
            converge = Some((rayon, c, s));
            break;
        }
        if ecart * sens < 0.0 {
            bas = chi;
        } else {
            haut = chi;
        }
        let newton = chi - ecart / rayon;
        chi = if (newton - bas) * (newton - haut) < 0.0 {
            newton
        } else {
            (bas + haut) / 2.0
        };
    }
    let (rayon, c, s) = converge?;
    let x2 = chi * chi;
    let f = 1.0 - x2 * c / rn;
    let g = t - x2 * chi * s / rmu;
    let fp = rmu / (rayon * rn) * chi * (alpha * x2 * s - 1.0);
    let gp = 1.0 - x2 * c / rayon;
    let (r, v) = (r0 * f + v0 * g, r0 * fp + v0 * gp);
    (r.est_fini() && v.est_fini()).then_some((r, v))
}

/// Énergie massique [J/kg] et moment cinétique massique [m²/s] : constants sans poussée.
pub fn invariants(mu: f64, r: Vec3, v: Vec3) -> (f64, Vec3) {
    (v.scalaire(v) / 2.0 - mu / r.norme(), r.vectoriel(v))
}

/// Distance du point le plus proche du centre [m].
pub fn periapside(mu: f64, r: Vec3, v: Vec3) -> f64 {
    let (energie, h) = invariants(mu, r, v);
    let h2 = h.scalaire(h);
    let e2 = (1.0 + 2.0 * energie * h2 / (mu * mu)).max(0.0);
    h2 / mu / (1.0 + racine(e2))
}

/// Au-dessous, l'orbite est trop ronde pour que son point bas ait un sens à la précision de l'état.
const EXCENTRICITE_MIN: f64 = 1e-6;

/// Délai jusqu'à un passage au périapside [s] (négatif : déjà passé), et période s'il y en a une. `None` pour une
/// orbite presque ronde ou presque parabolique.
pub fn passage_periapside(mu: f64, r: Vec3, v: Vec3) -> Option<(f64, Option<f64>)> {
    let rn = r.norme();
    let alpha = 2.0 / rn - v.scalaire(v) / mu;
    if (alpha * rn).abs() < 1e-6 {
        return None;
    }
    let a = 1.0 / alpha.abs();
    let n = racine(mu / a) / a;
    // e·cos E et e·sin E (ellipse), ou e·cosh H et e·sinh H (hyperbole).
    let (c, s) = (1.0 - alpha * rn, r.scalaire(v) / racine(mu * a));
    if alpha > 0.0 {
        (hypot(c, s) >= EXCENTRICITE_MIN).then(|| ((s - atan2(s, c)) / n, Some(TAU / n)))
    } else {
        // th H = s / c.
        let h = 0.5 * ln((c + s) / (c - s));
        Some(((h - s) / n, None))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use core::f64::consts::SQRT_2;
    use kerr_mesures::math::{cos, cosh};
    use kerr_mesures::releve::{Empreinte, Puits};

    #[test]
    fn stumpff_continue_au_raccord() {
        for z in [0.1f64, -0.1, 3.0, -3.0] {
            let (a, b) = (stumpff(z, z.abs() * 1.000_000_1), stumpff(z, 0.0));
            assert!(
                (a.0 - b.0).abs() < 2e-16 && (a.1 - b.1).abs() < 2e-15,
                "{a:?} {b:?}"
            );
        }
        assert_eq!(stumpff(0.0, SERIE), (0.5, 1.0 / 6.0));
        let z: f64 = -4.0;
        assert!((stumpff(z, SERIE).0 - (cosh(2.0) - 1.0) / 4.0).abs() < 1e-15);
        let z: f64 = 4.0;
        assert!((stumpff(z, SERIE).0 - (1.0 - cos(2.0)) / 4.0).abs() < 1e-15);
    }

    /// Une partie enregistrée se relit au bit près : la loi ne change pas, même au dernier chiffre (D-029).
    /// Cette empreinte ne se met jamais à jour. Une loi meilleure prend un autre nom.
    #[test]
    fn la_loi_garde_tous_ses_bits() {
        let mut e = Empreinte::default();
        let mut trouves = 0;
        for rayon in [6.6e6, 4.2e7, 3.8e8] {
            // De la chute presque droite à l'hyperbole, parabole comprise.
            for part in [0.05, 0.4, 0.8, 1.0, 1.2, 1.41, SQRT_2, 1.415, 1.6, 3.0] {
                for pente in [-1.3, -0.3, 0.0, 0.7, 1.5] {
                    let v = part * racine(MU_TERRE / rayon);
                    let r0 = Vec3::new(rayon * 0.6, rayon * -0.48, rayon * 0.64);
                    let radial = r0 * (1.0 / r0.norme());
                    let travers = radial.vectoriel(Vec3::new(0.0, 0.0, 1.0)).unitaire().unwrap();
                    let v0 = radial * (v * sin(pente)) + travers * (v * cos(pente));
                    for t in [
                        -3.0e6,
                        -700.0,
                        -0.02,
                        0.0,
                        1.0 / 60.0,
                        5.0,
                        5_400.0,
                        86_400.0,
                        2.0e7,
                    ] {
                        let vu = propager(MU_TERRE, r0, v0, t);
                        trouves += i32::from(vu.is_some());
                        let (r, v) = vu.unwrap_or((Vec3::NUL, Vec3::NUL));
                        for x in [r.x, r.y, r.z, v.x, v.y, v.z] {
                            e.reel("x", x);
                        }
                    }
                    let (delai, periode) = passage_periapside(MU_TERRE, r0, v0).unwrap_or((0.0, None));
                    e.reel("d", delai);
                    e.reel("p", periode.unwrap_or(0.0));
                }
            }
        }
        assert_eq!(
            (trouves, e.to_string().as_str()),
            (1350, "509961e44aa26bb6c54134a5dfd417f2")
        );
    }
}
