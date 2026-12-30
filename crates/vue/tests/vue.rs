//! Point de vue, passages et cliché, sur le vrai système Terre, Lune, Soleil.

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_mesures::temps::{DateUtc, Duree, Instant, Tai};
use kerr_monde::ephemeride::{Corps, Ephemeride};
use kerr_monde::figure::{Figure, WGS84};
use kerr_monde::orientation::Rotation;
use kerr_monde::systeme::{Astre, Systeme};
use kerr_vue::cliche::Cliche;
use kerr_vue::pilote::{Geste, Pilote};
use kerr_vue::point::{ALTITUDE_MIN, CHAMP_MAX, Camera, ErreurVue, LATITUDE_MAX, Point};
use proptest::prelude::*;

const FICHIER: &[u8] = include_bytes!("../../../contenu/ephemerides/de440-1972-2149.keph");

fn nom(t: &str) -> Nom {
    Nom::new(t).unwrap()
}
fn systeme() -> Systeme {
    let sphere = |r| Figure::new(Metres(r), 0.0).unwrap();
    let astre = |n: &str, corps, figure, rotation| Astre {
        nom: nom(n),
        corps,
        figure,
        rotation,
    };
    let astres = vec![
        astre("k:terre", Corps::TERRE, WGS84, Rotation::Terre),
        astre("k:lune", Corps::LUNE, sphere(1.7374e6), Rotation::Lune),
        astre("k:soleil", Corps::SOLEIL, sphere(6.957e8), Rotation::Soleil),
    ];
    Systeme::new(Ephemeride::lire(FICHIER).unwrap(), astres).unwrap()
}
fn date(a: i32, m: u8, j: u8, h: u8, min: u8, s: u8) -> Instant<Tai> {
    DateUtc::new(a, m, j, h, min, s).unwrap().vers_tai().unwrap().0
}
fn point(ancre: &str, cible: &str) -> Point {
    Point {
        ancre: nom(ancre),
        cible: nom(cible),
        solidaire: false,
        longitude: Radians(0.4),
        latitude: Radians(0.2),
        distance: Metres(2.0e7),
        champ: Radians(0.8),
        ecart: (Radians(0.0), Radians(0.0)),
        correction: 0.0,
    }
}
/// Direction de l'image [droite, haut, avant] d'un vecteur inertiel.
fn image(c: &Matrice3, v: Vec3) -> Vec3 {
    let r = c.appliquer(v.unitaire().unwrap());
    Vec3::new(r.x, r.y, -r.z)
}
fn image_60() -> Duree {
    Duree::fraction(1, 60).unwrap()
}

#[test]
fn la_cible_est_au_centre_de_l_image() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    for (a, c) in [
        ("k:terre", "k:terre"),
        ("k:lune", "k:terre"),
        ("k:terre", "k:soleil"),
        ("k:terre", "k:lune"),
    ] {
        let camera = point(a, c).camera(&s, t).unwrap();
        let cl = Cliche::prendre(&s, &camera, 0.0, t).unwrap();
        let v = image(&camera.axes, cl.corps[s.rang(&nom(c)).unwrap()].vers);
        // Vingt secondes d'arc au plus : l'aberration déplace la cible, pas le regard.
        assert!(
            v.z > 1.0 - 1e-8 && v.x.abs() < 1.1e-4 && v.y.abs() < 1.1e-4,
            "{a} {c} {v:?}"
        );
    }
}

#[test]
fn le_regard_s_ecarte_du_bon_cote() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = point("k:terre", "k:terre");
    p.ecart = (Radians(0.1), Radians(0.0));
    let vers = |p: &Point| {
        let c = p.camera(&s, t).unwrap();
        image(&c.axes, Cliche::prendre(&s, &c, 0.0, t).unwrap().corps[0].vers)
    };
    // Regarder à droite fait passer la cible à gauche ; vers le haut, en bas.
    assert!(
        (vers(&p).x + 0.1).abs() < 1e-3 && vers(&p).y.abs() < 1e-3,
        "{:?}",
        vers(&p)
    );
    p.ecart = (Radians(0.0), Radians(0.1));
    assert!(
        (vers(&p).y + 0.1).abs() < 1e-3 && vers(&p).x.abs() < 1e-3,
        "{:?}",
        vers(&p)
    );
}

/// Vue de la Terre : le nord en haut, l'est à droite.
#[test]
fn le_nord_est_en_haut() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = point("k:terre", "k:terre");
    p.solidaire = true;
    let c = p.camera(&s, t).unwrap();
    let axes = Rotation::Terre.matrice(t).transposee();
    let nord = image(&c.axes, axes.appliquer(Vec3::new(0.0, 0.0, 1.0)));
    let est = image(
        &c.axes,
        axes.appliquer(Vec3::new(
            -kerr_mesures::math::sin(0.4),
            kerr_mesures::math::cos(0.4),
            0.0,
        )),
    );
    assert!(nord.y > 0.9 && nord.x.abs() < 1e-9, "{nord:?}");
    assert!(est.x > 0.999999, "{est:?}");
}

/// Éclipse totale du 12 août 2026 : à 17 h 46 UTC au large de l'Islande, la Lune couvre le Soleil.
#[test]
fn eclipse_du_12_aout_2026() {
    let s = systeme();
    let t = date(2026, 8, 12, 17, 46, 0);
    let mut p = point("k:terre", "k:soleil");
    p.solidaire = true;
    // Maximum publié par la NASA : 65,2° N, 25,2° O.
    p.latitude = Radians::depuis_degres(65.2);
    p.longitude = Radians::depuis_degres(-25.2);
    let separation = |p: &Point| {
        let mut c = p.camera(&s, t).unwrap();
        // Au ras du sol, plus bas que la vue ne l'admet.
        let centre = s
            .ephemeride()
            .etat(Corps::TERRE, t.vers_tt().vers_tdb())
            .unwrap()
            .position
            .v;
        let d = c.position.v - centre;
        c.position = kerr_mesures::repere::Position::new(centre + d * (6_362_000.0 / d.norme()));
        let cl = Cliche::prendre(&s, &c, 0.0, t).unwrap();
        let (l, so) = (&cl.corps[1], &cl.corps[2]);
        let u = l.vers.unitaire().unwrap() - so.vers.unitaire().unwrap();
        (
            u.norme(),
            l.rayons.0 / l.vers.norme() - so.rayons.0 / so.vers.norme(),
        )
    };
    let (ecart, marge) = separation(&p);
    assert!(marge > 0.0 && ecart < marge, "écart {ecart}, marge {marge}");
    // Témoin : à Paris, l'éclipse n'est que partielle.
    p.latitude = Radians::depuis_degres(48.85);
    p.longitude = Radians::depuis_degres(2.35);
    let (ecart, marge) = separation(&p);
    assert!(ecart > marge && ecart < 9e-3, "écart {ecart}, marge {marge}");
}

#[test]
fn planetes_en_points() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let c = point("k:terre", "k:terre").camera(&s, t).unwrap();
    let cl = Cliche::prendre(&s, &c, 0.0, t).unwrap();
    assert_eq!(cl.planetes.len(), 5);
    for p in &cl.planetes {
        assert!((p.direction.norme() - 1.0).abs() < 1e-12);
        // Triangle Soleil, planète, observateur : la phase redonne la distance du Soleil.
        let (a, b) = (p.distance, p.distance_soleil);
        let c2 = a * a + b * b - 2.0 * a * b * kerr_mesures::math::cos(p.phase);
        assert!((c2.sqrt() / 1.471e11 - 1.0).abs() < 2e-3, "{p:?}");
    }
}

#[test]
fn point_borne() {
    let s = systeme();
    let bon = point("k:lune", "k:lune");
    let mut p = bon.clone();
    p.latitude = Radians(9.0);
    p.distance = Metres(3.0);
    p.champ = Radians(f64::NAN);
    p.longitude = Radians(f64::INFINITY);
    p.correction = 99.0;
    p.borner(&s, &bon);
    assert_eq!(p.latitude.0, LATITUDE_MAX);
    assert_eq!(p.distance.0, 1.7374e6 + ALTITUDE_MIN);
    assert_eq!(
        (p.champ, p.longitude, p.correction),
        (bon.champ, bon.longitude, 16.0)
    );
    p.champ = Radians(9.0);
    p.borner(&s, &bon);
    assert_eq!(p.champ.0, CHAMP_MAX);
}

#[test]
fn corps_inconnu_refuse_sans_effet() {
    let s = systeme();
    let mut pilote = Pilote::new(&s, point("k:terre", "k:terre"));
    let avant = pilote.destination().clone();
    let e = pilote.aller(&s, point("k:terre", "k:mars"), false).unwrap_err();
    assert_eq!(e, ErreurVue::CorpsInconnu(nom("k:mars")));
    assert_eq!(*pilote.destination(), avant);
}

#[test]
fn gestes() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = Pilote::new(&s, point("k:terre", "k:terre"));
    let avant = p.destination().clone();
    p.geste(
        &s,
        Geste {
            orbite: (0.5, 0.25),
            approche: 2.0,
            ..Geste::default()
        },
    );
    let d = p.destination().clone();
    // Tirer vers la droite amène l'ouest sous la caméra ; vers le bas de l'image... le nord.
    assert!(
        d.longitude.0 < avant.longitude.0
            && d.latitude.0 > avant.latitude.0
            && d.distance.0 < avant.distance.0
    );
    p.geste(
        &s,
        Geste {
            loupe: 3.0,
            regard: (0.1, -0.1),
            ..Geste::default()
        },
    );
    assert!(
        p.destination().champ.0 < avant.champ.0
            && p.destination().ecart.0.0 > 0.0
            && p.destination().ecart.1.0 < 0.0
    );
    // Un geste qui n'est pas un nombre ne change rien.
    let avant = p.destination().clone();
    p.geste(
        &s,
        Geste {
            orbite: (f64::NAN, f64::NAN),
            approche: f64::NAN,
            ..Geste::default()
        },
    );
    assert_eq!(*p.destination(), avant);
    // L'image rejoint la main en moins d'une demi-seconde, sans dépasser.
    for _ in 0..30 {
        p.camera(&s, t, image_60()).unwrap();
    }
    let (vu, voulu) = (
        p.camera(&s, t, Duree::ZERO).unwrap(),
        p.destination().camera(&s, t).unwrap(),
    );
    assert!((vu.position.v - voulu.position.v).norme() < 1e-3 * voulu.position.v.norme());
}

/// Passe d'un point à un autre et rend toutes les caméras montrées.
fn passage(s: &Systeme, pilote: &mut Pilote, vers: Point, t0: Instant<Tai>, images: i32) -> Vec<Camera> {
    pilote.aller(s, vers, false).unwrap();
    (0..images)
        .map(|_| pilote.camera(s, t0, image_60()).unwrap())
        .collect()
}

fn verifier_continuite(s: &Systeme, t: Instant<Tai>, cameras: &[Camera]) {
    let tdb = t.vers_tt().vers_tdb();
    for (i, p) in cameras.windows(2).enumerate() {
        let tourne = image(
            &p[0].axes,
            p[1].axes.transposee().appliquer(Vec3::new(0.0, 0.0, -1.0)),
        );
        assert!(tourne.z > 0.985, "image {i} : le regard saute, {tourne:?}");
        for a in s.astres() {
            let c = s.ephemeride().etat(a.corps, tdb).unwrap().position.v;
            let (d0, d1) = ((p[0].position.v - c).norme(), (p[1].position.v - c).norme());
            assert!(
                d1 > a.figure.demi_petit_axe().0 + 0.99 * ALTITUDE_MIN,
                "image {i} : dans {}",
                a.nom
            );
            assert!(
                (0.6..1.67).contains(&(d1 / d0)),
                "image {i} : bond de {} près de {}",
                d1 / d0,
                a.nom
            );
        }
    }
}

#[test]
fn passages_continus_et_hors_des_corps() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut lune = point("k:lune", "k:terre");
    lune.distance = Metres(1.9e6);
    let mut opposee = point("k:terre", "k:terre");
    opposee.longitude = Radians(0.4 + std::f64::consts::PI);
    opposee.latitude = Radians(-0.2);
    opposee.distance = Metres(6.6e6);
    let mut p = Pilote::new(&s, point("k:terre", "k:terre"));
    let mut vues = vec![p.camera(&s, t, image_60()).unwrap()];
    // Dont un aller de la Terre à la Lune depuis la face opposée, à travers la planète.
    for but in [
        opposee.clone(),
        lune.clone(),
        point("k:soleil", "k:soleil"),
        lune,
        opposee,
        point("k:terre", "k:lune"),
    ] {
        let mut but = but;
        if but.ancre == nom("k:soleil") {
            but.distance = Metres(5.0e9);
        }
        vues.extend(passage(&s, &mut p, but.clone(), t, 260));
        assert!(!p.en_passage());
        let fin = but.camera(&s, t).unwrap();
        assert!((vues.last().unwrap().position.v - fin.position.v).norme() < 1.0);
    }
    verifier_continuite(&s, t, &vues);
}

/// Changer d'avis en plein passage repart de l'image montrée, sans saut.
#[test]
fn passage_interrompu() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    for arret in [5, 40, 70, 100, 150] {
        let mut p = Pilote::new(&s, point("k:terre", "k:terre"));
        let mut vues = vec![p.camera(&s, t, image_60()).unwrap()];
        let mut lune = point("k:lune", "k:lune");
        lune.distance = Metres(3.0e6);
        vues.extend(passage(&s, &mut p, lune, t, arret));
        vues.extend(passage(&s, &mut p, point("k:terre", "k:lune"), t, 260));
        verifier_continuite(&s, t, &vues);
    }
}

#[test]
fn coupe_immediate() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = Pilote::new(&s, point("k:terre", "k:terre"));
    p.camera(&s, t, image_60()).unwrap();
    let but = point("k:terre", "k:soleil");
    p.aller(&s, but.clone(), true).unwrap();
    assert!(!p.en_passage());
    assert_eq!(p.camera(&s, t, Duree::ZERO).unwrap(), but.camera(&s, t).unwrap());
}

/// Passer des étoiles au sol ne bouge pas l'image. Ensuite, la vue tourne avec la Terre.
#[test]
fn changer_d_axes_ne_bouge_pas_l_image() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = Pilote::new(&s, point("k:terre", "k:terre"));
    let avant = p.camera(&s, t, Duree::ZERO).unwrap();
    p.solidariser(&s, t, true).unwrap();
    let apres = p.camera(&s, t, Duree::ZERO).unwrap();
    assert!((avant.position.v - apres.position.v).norme() < 1e-2);
    let six_heures = t + Duree::secondes(21_600);
    let sol = |c: &Camera, t: Instant<Tai>| {
        let e = s.ephemeride().etat(Corps::TERRE, t.vers_tt().vers_tdb()).unwrap();
        Rotation::Terre.matrice(t).appliquer(c.position.v - e.position.v)
    };
    let plus_tard = p.camera(&s, six_heures, Duree::ZERO).unwrap();
    assert!((sol(&plus_tard, six_heures) - sol(&apres, t)).norme() < 1.0);
    p.solidariser(&s, six_heures, false).unwrap();
    let c = p.camera(&s, six_heures, Duree::ZERO).unwrap();
    assert!((c.position.v - plus_tard.position.v).norme() < 1e-2);
}

/// Trouvé par le tirage au sort de la CI : viser un corps presque au zénith ne déforme pas l'image.
#[test]
fn visee_presque_verticale() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = point("k:lune", "k:terre");
    let e = |c| s.ephemeride().etat(c, t.vers_tt().vers_tdb()).unwrap().position.v;
    let vers = p
        .repere(&s, t)
        .unwrap()
        .appliquer(e(Corps::TERRE) - e(Corps::LUNE));
    let (lon, lat) = kerr_vue::point::angles(vers);
    for ecart in [0.0, 1e-9, 1e-7, 3e-6, 1e-4, 1e-3] {
        (p.longitude, p.latitude) = (Radians(lon.0 + ecart), lat);
        let [x, y, z] = p.camera(&s, t).unwrap().axes.0;
        assert!(
            (x.vectoriel(y) - z).norme() < 1e-14 && x.scalaire(y).abs() < 1e-14,
            "{ecart}"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..ProptestConfig::default() })]

    /// Tout point borné donne une caméra finie, hors du corps, aux axes orthonormés.
    #[test]
    fn camera_toujours_valide(
        a in 0usize..3, c in 0usize..3, sol: bool,
        v in prop::array::uniform6(prop_oneof![-1.0e14f64..1.0e14, -4.0f64..4.0, Just(f64::NAN), Just(f64::INFINITY)]),
        jour in 0i64..60_000,
    ) {
        thread_local!(static S: Systeme = systeme());
        S.with(|s| {
            let n = |i: usize| s.astres()[i].nom.clone();
            let bon = Point { ancre: n(a), cible: n(c), ..point("k:terre", "k:terre") };
            let mut p = Point {
                solidaire: sol,
                longitude: Radians(v[0]),
                latitude: Radians(v[1]),
                distance: Metres(v[2]),
                champ: Radians(v[3]),
                ecart: (Radians(v[4]), Radians(v[5])),
                ..bon.clone()
            };
            p.borner(s, &bon);
            let t = Instant::new(Duree::secondes(-880_000_000 + jour * 86_400));
            let k = p.camera(s, t).unwrap();
            let cl = Cliche::prendre(s, &k, 0.0, t).unwrap();
            let [x, y, z] = k.axes.0;
            prop_assert!(k.position.v.est_fini() && (x.vectoriel(y) - z).norme() < 1e-12 && (x.norme() - 1.0).abs() < 1e-12);
            prop_assert!(cl.corps[a].vers.norme() > cl.corps[a].rayons.0);
            Ok(())
        })?;
    }
}
