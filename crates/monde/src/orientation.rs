//! Orientation des corps : des axes inertiels (ICRF) vers les axes qui tournent avec le corps.
//!
//! Terre : précession IAU 2006, nutation IAU 2000B, rotation UT1 et pôle mesurés par l'IERS. Écart au modèle
//! complet (2000A) : vérifié sous 2 millisecondes d'arc, soit 6 cm au sol. Hors des mesures, UT1 est prolongé.
//! Lune : modèle de l'IAU (pck00010 du JPL), à environ 150 m des axes de libration de DE440.

use kerr_mesures::math::{PI, TAU, cos, sin};
use kerr_mesures::repere::Matrice3;
use kerr_mesures::temps::{Duree, FLICKS_PAR_SECONDE, Instant, Tai, Ut1};

use crate::rotation_terre::{MESURES, MJD_PREMIER, NUTATION, PAS_JOURS};

const SECONDE_ARC: f64 = PI / 648_000.0;
const DEGRE: f64 = PI / 180.0;
const JOUR: i128 = 86_400 * FLICKS_PAR_SECONDE;

/// Comment un corps tourne. Un contenu nomme son modèle, le noyau en garde les nombres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rotation {
    /// Précession, nutation et rotation mesurée de la Terre, vers l'ITRF.
    Terre,
    /// Modèle de l'Union astronomique internationale pour la Lune.
    Lune,
    /// Modèle de l'Union astronomique internationale pour le Soleil.
    Soleil,
}

impl Rotation {
    /// Des axes inertiels aux axes du corps, à cet instant.
    pub fn matrice(self, t: Instant<Tai>) -> Matrice3 {
        match self {
            Self::Terre => terre(t, &rotation_mesuree(t)),
            Self::Lune => lune(t),
            Self::Soleil => axes_iau(286.13, 63.87, 84.176 + 14.1844 * jours_tdb(t)),
        }
    }
}

/// D'où vient la rotation de la Terre employée.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualiteRotation {
    /// Interpolée entre deux mesures de l'IERS.
    Mesuree,
    /// Avant la première ou après la dernière mesure : la valeur du bord est gardée.
    Prolongee,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RotationMesuree {
    pub ut1: Instant<Ut1>,
    /// Coordonnées du pôle [rad].
    pub pole: (f64, f64),
    pub qualite: QualiteRotation,
}

/// Rotation de la Terre à cet instant. UT1 reste continu à travers les secondes intercalaires.
pub fn rotation_mesuree(t: Instant<Tai>) -> RotationMesuree {
    // Le TAI tient lieu d'UTC pour choisir l'intervalle : en 40 s, UT1 − TAI bouge de moins d'une microseconde.
    let depuis = t.depuis_origine().en_flicks() + JOUR / 2 - i128::from(MJD_PREMIER - 51_544) * JOUR;
    let pas = i128::from(PAS_JOURS) * JOUR;
    let dernier = MESURES.len() as i128 - 1;
    let borne = depuis.clamp(0, dernier * pas);
    let i = (borne / pas).min(dernier - 1);
    let f = Duree::flicks(borne - i * pas).en_secondes() / Duree::flicks(pas).en_secondes();
    let (a, b) = (MESURES[i as usize], MESURES[i as usize + 1]);
    let entre = |a: f64, b: f64| a + (b - a) * f;
    let ecart = entre(a.0.into(), b.0.into()) * 1e-5;
    let pole = |a: i16, b: i16| entre(a.into(), b.into()) * 1e-3 * SECONDE_ARC;
    RotationMesuree {
        ut1: Instant::new(t.depuis_origine() + Duree::depuis_secondes(ecart).unwrap_or(Duree::ZERO)),
        pole: (pole(a.1, b.1), pole(a.2, b.2)),
        qualite: if borne == depuis {
            QualiteRotation::Mesuree
        } else {
            QualiteRotation::Prolongee
        },
    }
}

fn polynome(c: &[f64], t: f64) -> f64 {
    c.iter().rev().fold(0.0, |s, k| s * t + k)
}

/// Angle de rotation de la Terre (IAU 2000) [rad]. Le tour en cours est calculé en entiers.
fn angle_rotation(ut1: Instant<Ut1>) -> f64 {
    let f = ut1.depuis_origine().en_flicks();
    let jour = Duree::flicks(JOUR).en_secondes();
    let fraction = Duree::flicks(f.rem_euclid(JOUR)).en_secondes() / jour;
    let tu = Duree::flicks(f).en_secondes() / jour;
    TAU * ((fraction + 0.779_057_273_264_0 + 0.002_737_811_911_354_48 * tu) % 1.0)
}

/// Des axes inertiels à l'ITRF, pour une rotation donnée.
pub fn terre(t: Instant<Tai>, r: &RotationMesuree) -> Matrice3 {
    let siecles = t.vers_tt().depuis_origine().en_secondes() / (36_525.0 * 86_400.0);
    // Arguments de Delaunay (Simon et al. 1994) [secondes d'arc].
    let arguments = [
        485_868.249_036 + 1_717_915_923.217_8 * siecles,
        1_287_104.793_05 + 129_596_581.048_1 * siecles,
        335_779.526_232 + 1_739_527_262.847_8 * siecles,
        1_072_260.703_69 + 1_602_961_601.209_0 * siecles,
        450_160.398_036 - 6_962_890.543_1 * siecles,
    ]
    .map(|a| a % 1_296_000.0 * SECONDE_ARC);
    let (mut dpsi, mut deps) = (0.0, 0.0);
    for (n, k) in NUTATION.iter().rev() {
        let a: f64 = n.iter().zip(arguments).map(|(&n, a)| f64::from(n) * a).sum();
        let (s, c) = (sin(a), cos(a));
        dpsi += (k[0] + k[1] * siecles) * s + k[2] * c;
        deps += (k[3] + k[4] * siecles) * c + k[5] * s;
    }
    let dpsi = (dpsi * 1e-7 - 0.135e-3) * SECONDE_ARC;
    let deps = (deps * 1e-7 + 0.388e-3) * SECONDE_ARC;
    // Précession et biais IAU 2006, angles de Fukushima et Williams.
    let angle = |c: [f64; 6]| polynome(&c, siecles) * SECONDE_ARC;
    let gamma = angle([
        -0.052_928,
        10.556_378,
        0.493_204_4,
        -0.000_312_38,
        -0.000_002_788,
        0.000_000_026_0,
    ]);
    let phi = angle([
        84_381.412_819,
        -46.811_016,
        0.051_126_8,
        0.000_532_89,
        -0.000_000_440,
        -0.000_000_017_6,
    ]);
    let psi = angle([
        -0.041_775,
        5_038.481_484,
        1.558_417_5,
        -0.000_185_22,
        -0.000_026_452,
        -0.000_000_014_8,
    ]);
    let eps = angle([
        84_381.406,
        -46.836_769,
        -0.000_183_1,
        0.002_003_40,
        -0.000_000_576,
        -0.000_000_043_4,
    ]);
    let npb = Matrice3::autour_x(-(eps + deps))
        .apres(&Matrice3::autour_z(-(psi + dpsi)))
        .apres(&Matrice3::autour_x(phi))
        .apres(&Matrice3::autour_z(gamma));
    // Temps sidéral apparent de Greenwich.
    let moyen = angle_rotation(r.ut1)
        + angle([
            0.014_506,
            4_612.156_534,
            1.391_581_7,
            -0.000_000_44,
            -0.000_029_956,
            -0.000_000_036_8,
        ]);
    let noeud = arguments[4];
    let complement = (0.002_640_96 * sin(noeud) + 0.000_063_52 * sin(2.0 * noeud)) * SECONDE_ARC;
    let sideral = moyen + dpsi * cos(eps) + complement;
    let (xp, yp) = r.pole;
    Matrice3::autour_y(-xp)
        .apres(&Matrice3::autour_x(-yp))
        .apres(&Matrice3::autour_z(sideral))
        .apres(&npb)
}

fn jours_tdb(t: Instant<Tai>) -> f64 {
    t.vers_tt().vers_tdb().depuis_origine().en_secondes() / 86_400.0
}

/// Pôle nord (ascension droite, déclinaison) et méridien origine, en degrés.
fn axes_iau(ascension: f64, declinaison: f64, meridien: f64) -> Matrice3 {
    Matrice3::autour_z(meridien % 360.0 * DEGRE)
        .apres(&Matrice3::autour_x((90.0 - declinaison) * DEGRE))
        .apres(&Matrice3::autour_z((90.0 + ascension) * DEGRE))
}

/// Angles E1 à E13 de l'IAU : origine [deg] et vitesse [deg/siècle], puis leur part dans le pôle et le méridien.
const LIBRATION: [[f64; 5]; 13] = [
    [125.045, -1_935.536_452_5, -3.8787, 1.5419, 3.5610],
    [250.089, -3_871.072_905, -0.1204, 0.0239, 0.1208],
    [260.008, 475_263.332_872_5, 0.0700, -0.0278, -0.0642],
    [176.625, 487_269.629_985, -0.0172, 0.0068, 0.0158],
    [357.529, 35_999.050_957_5, 0.0, 0.0, 0.0252],
    [311.589, 964_468.499_31, 0.0072, -0.0029, -0.0066],
    [134.963, 477_198.869_325, 0.0, 0.0009, -0.0047],
    [276.617, 12_006.300_765, 0.0, 0.0, -0.0046],
    [34.226, 63_863.513_242_5, 0.0, 0.0, 0.0028],
    [15.134, -5_806.609_357_5, -0.0052, 0.0008, 0.0052],
    [119.743, 131.840_64, 0.0, 0.0, 0.0040],
    [239.961, 6_003.150_382_5, 0.0, 0.0, 0.0019],
    [25.053, 473_327.796_42, 0.0043, -0.0009, -0.0044],
];

fn lune(t: Instant<Tai>) -> Matrice3 {
    let d = jours_tdb(t);
    let siecles = d / 36_525.0;
    let mut ascension = 269.9949 + 0.0031 * siecles;
    let mut declinaison = 66.5392 + 0.0130 * siecles;
    let mut meridien = 38.3213 + 13.176_358_15 * d - 1.4e-12 * d * d;
    for [origine, vitesse, a, dec, m] in LIBRATION {
        let e = (origine + vitesse * siecles) % 360.0 * DEGRE;
        ascension += a * sin(e);
        declinaison += dec * cos(e);
        meridien += m * sin(e);
    }
    axes_iau(ascension, declinaison, meridien)
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_mesures::releve::{Empreinte, Puits};

    /// Les tables recopiées de l'ERFA et de l'IERS gardent chaque chiffre. Un terme de nutation faux d'un signe peut
    /// rester sous la tolérance des essais d'orientation. Une nouvelle table change ces empreintes, après contrôle.
    #[test]
    fn tables_intactes() {
        let mut nutation = Empreinte::default();
        for (n, k) in &NUTATION {
            n.iter().for_each(|&n| nutation.entier("n", n.into()));
            k.iter().for_each(|&k| nutation.reel("k", k));
        }
        let mut mesures = Empreinte::default();
        for &(ut1, x, y) in &MESURES {
            [ut1, x.into(), y.into()]
                .iter()
                .for_each(|&v| mesures.entier("m", v.into()));
        }
        assert_eq!(
            [nutation.to_string(), mesures.to_string()],
            [
                "a5fc16741a2390ebf4fd5da0694d0cf4",
                "2bbdd402093ccd7c7583bb55330053cf"
            ]
        );
    }
}
