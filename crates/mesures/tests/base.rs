use kerr_mesures::angle::Radians;
use kerr_mesures::identite::{Arene, Generation, Nom};
use kerr_mesures::longueur::*;
use kerr_mesures::math::{self, PI};
use kerr_mesures::releve::{Empreinte, Puits, Releve};
use kerr_mesures::repere::{CorpsFixe, Position, Vec3};
use kerr_mesures::unite::{Dimension, Unite};
use proptest::prelude::*;

#[test]
fn symboles_des_unites() {
    let toutes = [
        "1", "m", "km", "ft", "nmi", "m/s", "km/h", "kn", "rad", "deg", "s", "min", "h",
    ];
    for t in toutes {
        assert_eq!(Unite::depuis_symbole(t).unwrap().symbole(), t);
    }
    assert_eq!(
        (Unite::depuis_symbole("kn"), Unite::depuis_symbole("KN")),
        (Some(Unite::Noeud), None)
    );
}

#[test]
fn unites() {
    assert_eq!(Unite::Pied.vers_si(1000.0), 304.8);
    assert!((Unite::Noeud.vers_si(3600.0) - 1852.0).abs() < 1e-9);
    assert_eq!(Unite::MilleMarin.vers_si(1.0), 1852.0);
    assert_eq!(Unite::Kilometre.vers_si(2.0), 2000.0);
    assert_eq!(Unite::Heure.vers_si(1.0), Unite::Minute.vers_si(60.0));
    assert!((Unite::KilometreParHeure.vers_si(36.0) - 10.0).abs() < 1e-12);
    assert!((Unite::Degre.vers_si(180.0) - PI).abs() < 1e-15);
    assert_eq!(Unite::Noeud.dimension(), Dimension::Vitesse);
    assert_eq!(Unite::Degre.dimension(), Dimension::Angle);
    assert_eq!(Unite::Minute.dimension(), Dimension::Duree);
    assert_eq!(Unite::Pied.dimension(), Dimension::Longueur);
    assert_eq!(Unite::SansUnite.dimension(), Dimension::SansDimension);
}

/// À Nice, le géoïde passe environ 48 m au-dessus de l'ellipsoïde : confondre les deux enterre l'avion.
#[test]
fn hauteurs_de_references_differentes() {
    let n = OndulationGeoide(Metres(48.0));
    let piste = AltitudeOrthometrique(Metres(4.0));
    assert_eq!(piste.vers_ellipsoidale(n), HauteurEllipsoidale(Metres(52.0)));
    assert_eq!(piste.vers_ellipsoidale(n).vers_orthometrique(n), piste);
}

#[test]
fn noms() {
    for bon in ["kerr:session", "kerr:orbite/temoin-1", "a:b.c_d/e"] {
        assert_eq!(
            (
                Nom::new(bon).unwrap().as_str(),
                Nom::new(bon).unwrap().to_string().as_str()
            ),
            (bon, bon)
        );
    }
    for mauvais in [
        "",
        "kerr",
        "kerr:",
        ":a",
        "Kerr:a",
        "kerr:a//b",
        "kerr:é",
        "a:b:c",
        "kerr:a ",
    ] {
        assert!(Nom::new(mauvais).is_err(), "{mauvais:?}");
    }
    assert!(Nom::new(&format!("a:{}", "b".repeat(126))).is_ok());
    assert!(Nom::new(&format!("a:{}", "b".repeat(127))).is_err());
}

#[test]
fn une_reference_perimee_ne_designe_personne() {
    let mut a = Arene::default();
    let premier = a.inserer("F-35");
    assert_eq!(a.retirer(premier), Some("F-35"));
    let second = a.inserer("H145");
    assert_eq!(a.lire(premier), None);
    assert_eq!(a.modifier(premier), None);
    assert_eq!(a.retirer(premier), None);
    assert_eq!(a.lire(second), Some(&"H145"));
    *a.modifier(second).unwrap() = "EC130";
    assert_eq!((a.lire(second), a.nombre()), (Some(&"EC130"), 1));
    a.retirer(second);
    assert_eq!(a.nombre(), 0);
}

#[test]
fn generations_et_entiers() {
    assert_eq!(Generation(4).suivante(), Generation(5));
    let mut r = Releve::default();
    r.entier("n", -2);
    assert_eq!(r.0, vec![("n".to_owned(), (-2i128).to_le_bytes().to_vec())]);
}

#[test]
fn le_releve_nomme_le_premier_ecart() {
    let etat = |z: f64, extra: bool| {
        let (mut r, mut e) = (Releve::default(), Empreinte::default());
        for p in [&mut r as &mut dyn Puits, &mut e] {
            p.texte("nom", "témoin");
            p.reel("x", 1.0);
            p.reel("z", z);
            if extra {
                p.booleen("extra", true);
            }
        }
        (r, e)
    };
    assert_eq!(etat(2.0, true).0.0.len(), 4);
    let (sain, e0) = etat(2.0, false);
    assert_eq!(
        (sain.premier_ecart(&etat(2.0, false).0), etat(2.0, false).1),
        (None, e0)
    );
    let (touche, e1) = etat(2.0 + f64::EPSILON * 2.0, false);
    assert_eq!(sain.premier_ecart(&touche), Some("z"));
    assert_ne!(e0, e1);
    assert_eq!(sain.premier_ecart(&etat(2.0, true).0), Some("extra"));
    assert_eq!(etat(2.0, true).0.premier_ecart(&sain), Some("extra"));
}

#[test]
fn empreinte_des_champs_separes() {
    let e = |c: &str, v: &[u8]| {
        let mut e = Empreinte::default();
        e.octets(c, v);
        e
    };
    assert_ne!(e("ab", b"c"), e("a", b"bc"));
    assert_ne!(e("a", b""), Empreinte::default());
}

/// Bits attendus, identiques sur chaque cible. Un changement ici change toutes les relectures.
#[test]
fn les_fonctions_rendent_les_memes_bits_partout() {
    let mut e = Empreinte::default();
    for i in 0..2000 {
        let x = f64::from(i) * 0.137 - 100.0;
        for v in [
            math::sin(x),
            math::cos(x),
            math::tan(x),
            math::atan2(x, 3.0),
            math::exp(x / 50.0),
            math::hypot(x, 7.0),
        ] {
            e.reel("v", v);
        }
        for v in [
            math::cbrt(x),
            math::sinh(x / 40.0),
            math::cosh(x / 40.0),
            math::asin(x / 200.0),
            math::acos(x / 200.0),
            math::ln(x + 101.0),
            math::racine(x + 101.0),
        ] {
            e.reel("v", v);
        }
    }
    assert_eq!(e.to_string(), "6b76cda088e651b176dca3932320c60e");
}

#[test]
fn vecteurs() {
    let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
    assert_eq!(x.vectoriel(y), Vec3::new(0.0, 0.0, 1.0));
    assert_eq!(y.vectoriel(Vec3::new(0.0, 0.0, 1.0)), x);
    assert_eq!(
        Vec3::new(1.0, 2.0, 3.0).vectoriel(Vec3::new(4.0, 5.0, 7.0)),
        Vec3::new(-1.0, 5.0, -3.0)
    );
    assert_eq!(Vec3::new(3.0, 4.0, 12.0).norme(), 13.0);
    assert_eq!(
        (-Vec3::new(1.0, -2.0, 3.0)) + Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(0.0, 3.0, -2.0)
    );
    let (a, b) = (Vec3::new(1.0, 2.0, 3.0), Vec3::new(10.0, 30.0, 50.0));
    assert_eq!(
        (b - a, a * 4.0),
        (Vec3::new(9.0, 28.0, 47.0), Vec3::new(4.0, 8.0, 12.0))
    );
    let (p, q) = (Position::<CorpsFixe>::new(a), Position::<CorpsFixe>::new(b));
    assert_eq!(((q - p).v, p + (q - p)), (b - a, q));
    assert!(a.est_fini());
    assert_eq!(Vec3::NUL.unitaire(), None);
    assert_eq!(
        Vec3::new(0.0, 0.0, 5.0).unitaire(),
        Some(Vec3::new(0.0, 0.0, 1.0))
    );
    for v in [
        Vec3::new(f64::NAN, 0.0, 0.0),
        Vec3::new(0.0, f64::INFINITY, 0.0),
        Vec3::new(0.0, 0.0, f64::NAN),
    ] {
        assert!(!v.est_fini() && v.unitaire().is_none());
    }
}

#[test]
fn angle_au_bord() {
    // Le réel juste sous -π : la somme arrondit à un tour entier.
    assert_eq!(Radians((-PI).next_down()).centre(), Radians(-PI));
    assert_eq!(Radians(PI).centre(), Radians(-PI));
    assert_eq!(Radians(1.0).centre().0, (1.0 + PI) - PI);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..Default::default() })]

    #[test]
    fn angle_centre(d in -1e6..1e6f64) {
        let r = Radians::depuis_degres(d).centre();
        prop_assert!((-PI..PI).contains(&r.0));
        prop_assert!((math::sin(r.0) - math::sin(d * PI / 180.0)).abs() < 1e-8);
        prop_assert!((math::cos(r.0) - math::cos(d * PI / 180.0)).abs() < 1e-8);
        prop_assert!((Radians::depuis_degres(d).en_degres() - d).abs() < 1e-9);
    }
}
