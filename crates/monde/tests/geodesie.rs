//! Géodésie comparée à PROJ. Tolérance du plan (M01) : 1 mm près de la Terre.

use kerr_mesures::angle::Radians;
use kerr_mesures::longueur::{HauteurEllipsoidale, Metres};
use kerr_mesures::repere::{EstNordHaut, Position, Vec3};
use kerr_monde::figure::{ErreurGeodesie, Figure, Geodesique, WGS84};
use proptest::prelude::*;

const TABLE: &str = include_str!("../../../oracles/geodesie.tsv");

fn lieu(lat: f64, lon: f64, h: f64) -> Geodesique {
    Geodesique {
        latitude: Radians::depuis_degres(lat),
        longitude: Radians::depuis_degres(lon),
        hauteur: HauteurEllipsoidale(Metres(h)),
    }
}

/// Pire écart au tableau de PROJ, rapporté à la distance au centre quand elle dépasse le rayon terrestre.
fn pire_ecart(figure: Figure) -> (f64, f64, usize) {
    let (mut direct, mut inverse, mut n) = (0f64, 0f64, 0);
    for l in TABLE.lines().filter(|l| !l.starts_with('#')) {
        let v: Vec<f64> = l.split('\t').map(|x| x.parse().unwrap()).collect();
        let g = lieu(v[0], v[1], v[2]);
        let attendu = Position::new(Vec3::new(v[3], v[4], v[5]));
        let echelle = (attendu.v.norme() / 6.4e6).max(1.0);
        direct = direct.max((figure.vers_corps_fixe(g).v - attendu.v).norme() / echelle);
        // L'inverse est jugé en position : la longitude n'est pas unique au pôle.
        let retour = figure.depuis_corps_fixe(attendu).unwrap();
        inverse = inverse.max((figure.vers_corps_fixe(retour).v - attendu.v).norme() / echelle);
        assert!(
            (retour.hauteur.0.0 - v[2]).abs() / echelle < 1e-3,
            "hauteur : {l}"
        );
        n += 1;
    }
    (direct, inverse, n)
}

#[test]
fn conforme_a_proj_sous_le_dixieme_de_millimetre() {
    let (direct, inverse, n) = pire_ecart(WGS84);
    assert!(n > 300);
    assert!(
        direct < 1e-4 && inverse < 1e-4,
        "direct {direct} m, inverse {inverse} m"
    );
}

/// Défaut injecté : l'aplatissement de GRS 80, voisin de celui de WGS 84, déplace le pôle de 0,1 mm.
#[test]
fn une_figure_voisine_est_detectee() {
    let grs80 = Figure::new(Metres(6_378_137.0), 1.0 / 298.257222101).unwrap();
    let sphere = Figure::new(Metres(6_371_008.8), 0.0).unwrap();
    assert!(pire_ecart_direct(grs80) > 5e-5);
    assert!(pire_ecart_direct(sphere) > 1e3);
    assert!(pire_ecart_direct(WGS84) < 5e-6);
}

fn pire_ecart_direct(f: Figure) -> f64 {
    TABLE
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let v: Vec<f64> = l.split('\t').map(|x| x.parse().unwrap()).collect();
            let attendu = Vec3::new(v[3], v[4], v[5]);
            (f.vers_corps_fixe(lieu(v[0], v[1], v[2])).v - attendu).norme()
                / (attendu.norme() / 6.4e6).max(1.0)
        })
        .fold(0.0, f64::max)
}

#[test]
fn centre_et_valeurs_non_finies_refuses() {
    let essai = |x, y, z| WGS84.depuis_corps_fixe(Position::new(Vec3::new(x, y, z)));
    assert_eq!(essai(0.0, 0.0, 0.0), Err(ErreurGeodesie::PresDuCentre));
    assert_eq!(essai(1000.0, 0.0, 40_000.0), Err(ErreurGeodesie::PresDuCentre));
    assert_eq!(essai(f64::NAN, 0.0, 7e6), Err(ErreurGeodesie::NonFini));
    assert!(essai(0.0, 0.0, 200_000.0).is_ok());
}

#[test]
fn figures_impossibles_refusees() {
    for (a, f) in [
        (0.0, 0.0),
        (-1.0, 0.0),
        (f64::NAN, 0.0),
        (1.0, -0.1),
        (1.0, 0.6),
        (1.0, f64::NAN),
    ] {
        assert_eq!(Figure::new(Metres(a), f), None);
    }
    assert_eq!(WGS84.demi_grand_axe(), Metres(6_378_137.0));
    assert!((WGS84.demi_petit_axe().0 - 6_356_752.314245).abs() < 1e-6);
}

#[test]
fn le_repere_tangent_est_direct_et_pointe_vers_le_haut() {
    let nice = lieu(43.6584, 7.2159, 3.7);
    let t = WGS84.tangent(nice);
    let cent_metres_plus_haut = WGS84.vers_corps_fixe(lieu(43.6584, 7.2159, 103.7));
    let p = t.vers_local(cent_metres_plus_haut).v;
    assert!((p - Vec3::new(0.0, 0.0, 100.0)).norme() < 1e-8);
    let au_nord = t.vers_local(WGS84.vers_corps_fixe(lieu(43.6585, 7.2159, 3.7))).v;
    let a_l_est = t.vers_local(WGS84.vers_corps_fixe(lieu(43.6584, 7.2160, 3.7))).v;
    assert!(au_nord.y > 11.0 && au_nord.x.abs() < 1e-3);
    assert!(a_l_est.x > 8.0 && a_l_est.y.abs() < 1e-3);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..Default::default() })]

    #[test]
    fn aller_retour_geodesique(lat in -90.0..=90.0f64, lon in -180.0..180.0f64, h in -5e6..4e8f64) {
        let p = WGS84.vers_corps_fixe(lieu(lat, lon, h));
        let g = WGS84.depuis_corps_fixe(p).unwrap();
        let ecart = (WGS84.vers_corps_fixe(g).v - p.v).norme();
        prop_assert!(ecart < 1e-6 * (p.v.norme() / 6.4e6).max(1.0), "{ecart} m");
        prop_assert!((g.hauteur.0.0 - h).abs() < 1e-6 * (p.v.norme() / 6.4e6).max(1.0));
    }

    #[test]
    fn aller_retour_tangent(lat in -90.0..=90.0f64, lon in -180.0..180.0f64, x in -1e5..1e5f64, y in -1e5..1e5f64, z in -1e4..1e4f64) {
        let t = WGS84.tangent(lieu(lat, lon, 0.0));
        let p = Position::<EstNordHaut>::new(Vec3::new(x, y, z));
        prop_assert!((t.vers_local(t.vers_corps_fixe(p)).v - p.v).norme() < 1e-7);
    }
}
