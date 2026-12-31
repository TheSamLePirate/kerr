//! Propagation comparée à une solution à 50 chiffres obtenue par une autre méthode (éléments orbitaux).

use kerr_mesures::repere::Vec3;
use kerr_simulation::deux_corps::{MU_TERRE, invariants, periapside, propager};
use proptest::prelude::*;

const TABLE: &str = include_str!("../../../oracles/orbite.tsv");

/// Pire écart relatif, corrigé de la sensibilité au dernier bit des données d'entrée.
fn pire(mu: f64) -> (f64, usize) {
    let (mut pire, mut n) = (0f64, 0);
    for l in TABLE.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<f64> = l.split('\t').map(|x| x.parse().unwrap()).collect();
        let v = |i: usize| Vec3::new(c[i], c[i + 1], c[i + 2]);
        let (r, w) = propager(mu, v(0), v(3), c[6]).unwrap_or_else(|| panic!("non convergé : {l}"));
        // Une erreur relative u sur l'énergie décale la phase de l'ordre de u × (chemin parcouru).
        let chemin = v(3).norme() * c[6].abs() + v(0).norme();
        pire = pire.max((r - v(7)).norme() / (chemin + v(7).norme()));
        pire = pire.max((w - v(10)).norme() / v(10).norme() / (1.0 + chemin / v(7).norme()));
        n += 1;
    }
    (pire, n)
}

#[test]
fn conforme_a_la_solution_de_reference() {
    let (ecart, n) = pire(MU_TERRE);
    assert!(n > 70);
    assert!(ecart < 1e-13, "{ecart:e}");
}

/// Défaut injecté : µ faux de 2 milliardièmes.
#[test]
fn un_mu_voisin_est_detecte() {
    assert!(pire(3.986_004_41e14).0 > 1e-12);
}

#[test]
fn etats_degeneres_refuses() {
    let (r, v) = (Vec3::new(7e6, 0.0, 0.0), Vec3::new(0.0, 7500.0, 0.0));
    assert_eq!(propager(MU_TERRE, Vec3::NUL, v, 10.0), None);
    assert_eq!(propager(MU_TERRE, r, Vec3::new(f64::NAN, 0.0, 0.0), 10.0), None);
    assert_eq!(propager(MU_TERRE, r, v, f64::INFINITY), None);
    assert_eq!(propager(0.0, r, v, 10.0), None);
    assert_eq!(propager(-1.0, r, v, 10.0), None);
    assert_eq!(propager(MU_TERRE, r, v, 0.0), Some((r, v)));
}

#[test]
fn periapside_connu() {
    // Vitesse perpendiculaire au rayon : ce point est un apside.
    let r = Vec3::new(7e6, 0.0, 0.0);
    assert!((periapside(MU_TERRE, r, Vec3::new(0.0, 8000.0, 0.0)) - 7e6).abs() < 1e-3);
    let bas = periapside(MU_TERRE, r, Vec3::new(0.0, 7000.0, 0.0));
    let demi_grand_axe = 1.0 / (2.0 / 7e6 - 7000.0 * 7000.0 / MU_TERRE);
    assert!((bas - (2.0 * demi_grand_axe - 7e6)).abs() < 1e-3);
}

fn etat() -> impl Strategy<Value = (Vec3, Vec3)> {
    (
        6.6e6..1e9f64,
        -1.0..1.0f64,
        -1.0..1.0f64,
        0.05..1.6f64,
        -1.0..1.0f64,
        0.1..1.0f64,
    )
        .prop_map(|(r, a, b, k, c, d)| {
            let p = Vec3::new(1.0, a, b).unitaire().unwrap() * r;
            let liberation = (2.0 * MU_TERRE / r).sqrt();
            (p, Vec3::new(c, d, 0.3).unitaire().unwrap() * (liberation * k))
        })
}

/// Chutes presque paraboliques : la CI y a trouvé un état où le calcul s'arrêtait sans conclure.
#[test]
fn presque_parabolique_converge() {
    let r = Vec3::new(150433072.54057413, -43137064.20432497, -91095459.05190258);
    let v = Vec3::new(-1879.7219680239841, 468.90239295493694, 799.5937319856573);
    assert!(propager(MU_TERRE, r, v, 918548.2234523356).is_some());
    let mut x = 0.5f64;
    let mut suivant = || {
        x = (x + 0.618_033_988_749_894_9).fract();
        x
    };
    let mut echecs = 0;
    for _ in 0..200_000 {
        let r = Vec3::new(6.6e6 + 1e9 * suivant() * suivant(), 0.0, 0.0);
        let k = 0.95 + 0.1 * suivant();
        let sens = Vec3::new(2.0 * suivant() - 1.0, suivant(), 0.1)
            .unitaire()
            .unwrap();
        let v = sens * ((2.0 * MU_TERRE / r.x).sqrt() * k);
        echecs += usize::from(propager(MU_TERRE, r, v, 2e6 * suivant() - 1e6).is_none());
    }
    assert_eq!(echecs, 0);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..Default::default() })]

    #[test]
    fn energie_et_moment_conserves((r, v) in etat(), t in -1e6..1e6f64) {
        if let Some((r1, v1)) = propager(MU_TERRE, r, v, t) {
            let ((e0, h0), (e1, h1)) = (invariants(MU_TERRE, r, v), invariants(MU_TERRE, r1, v1));
            let taille = v1.scalaire(v1) + MU_TERRE / r1.norme() + v.scalaire(v) + MU_TERRE / r.norme();
            prop_assert!((e1 - e0).abs() < 1e-10 * taille, "énergie");
            prop_assert!((h1 - h0).norme() < 1e-10 * (r1.norme() * v1.norme() + h0.norme()), "moment");
        } else {
            prop_assert!(false, "non convergé");
        }
    }

    #[test]
    fn aller_puis_retour((r, v) in etat(), t in 1.0..2e4f64) {
        let (r1, v1) = propager(MU_TERRE, r, v, t).unwrap();
        // Près du centre, l'aller-retour amplifie l'arrondi : on ne juge que les passages éloignés.
        prop_assume!(periapside(MU_TERRE, r, v) > 1e6);
        let (r2, _) = propager(MU_TERRE, r1, v1, -t).unwrap();
        prop_assert!((r2 - r).norme() < 1e-8 * (r.norme() + v.norme() * t), "{}", (r2 - r).norme());
    }
}

/// Trouvé en figeant la loi : loin sur une hyperbole rapide, la résolution s'arrêtait avant d'aboutir.
#[test]
fn hyperbole_rapide_suivie_longtemps() {
    let r0 = Vec3::new(6.6e6, 0.0, 0.0);
    for facteur in [2.0, 3.0, 10.0, 100.0] {
        let v0 = Vec3::new(1.0e3, facteur * 7_771.4, 0.0);
        for jours in [1.0, 231.0, 3_650.0, 36_500.0] {
            for sens in [-1.0, 1.0] {
                let t = sens * jours * 86_400.0;
                let (r, v) = propager(MU_TERRE, r0, v0, t).unwrap_or_else(|| panic!("{facteur} {jours}"));
                let ((e0, h0), (e, h)) = (invariants(MU_TERRE, r0, v0), invariants(MU_TERRE, r, v));
                assert!(
                    (e / e0 - 1.0).abs() < 1e-12,
                    "{facteur} {jours} : énergie {e} au lieu de {e0}"
                );
                assert!((h - h0).norme() / h0.norme() < 1e-6, "{facteur} {jours} : moment");
                // Très loin, l'attraction ne compte plus : la distance suit la vitesse restante, au logarithme près.
                let loin = r.norme() / (v.norme() * t.abs());
                assert!((loin - 1.0).abs() < 0.02, "{facteur} {jours} : {loin}");
            }
        }
    }
}
