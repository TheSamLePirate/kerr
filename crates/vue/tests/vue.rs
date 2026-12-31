//! Point de vue, passages et cliché, sur le vrai système Terre, Lune, Soleil.

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{exp, ln};
use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_mesures::temps::{DateUtc, Duree, Instant, Tai};
use kerr_monde::ephemeride::{Corps, Ephemeride};
use kerr_monde::figure::{Figure, WGS84};
use kerr_monde::orientation::Rotation;
use kerr_monde::systeme::{Astre, Systeme};
use kerr_vue::cliche::Cliche;
use kerr_vue::pilote::{Geste, Pilote};
use kerr_vue::point::{CHAMP_MAX, Camera, ErreurVue, LATITUDE_MAX, Point};
use proptest::prelude::*;

const FICHIER: &[u8] = include_bytes!("../../../contenu/ephemerides/de440-1972-2149.keph");

const ALTITUDE_MIN: f64 = 100_000.0;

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
        altitude_min: ALTITUDE_MIN,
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
        cap: Radians(0.0),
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

/// Une caméra liée à la Terre, au-dessus d'un lieu, a ce lieu sous elle et à la bonne distance, à toute heure. Orienter la Terre
/// d'après la lumière de son centre décalait le sol de dix mètres. Corriger l'angle sans la distance le montait ou le descendait
/// de six cents.
#[test]
fn le_sol_est_sous_la_camera() {
    let s = systeme();
    let t = date(2026, 3, 21, 11, 0, 0);
    for longitude in [-1.1, 0.35, 1.76] {
        for altitude in [10.0, 1_000.0, 4.0e5] {
            let p = Point {
                solidaire: true,
                longitude: Radians(longitude),
                latitude: Radians(0.0),
                distance: Metres(6_378_137.0 + altitude),
                ..point("k:terre", "k:terre")
            };
            let c = Cliche::prendre(&s, &p.camera(&s, t).unwrap(), 0.0, t).unwrap();
            let terre = &c.corps[0];
            let ici = terre.axes.appliquer(-terre.vers);
            let est = (kerr_mesures::math::atan2(ici.y, ici.x) - longitude) * 6_378_137.0;
            // La lumière met son temps depuis le sol lui-même, qui tourne à 465 m/s.
            let admis = 0.05 + 1.1 * 465.0 * altitude / 299_792_458.0;
            assert!(
                est.abs() < admis,
                "{altitude} m : le sol est décalé de {est:.2} m"
            );
            let haut = ici.norme() - 6_378_137.0 - altitude;
            assert!(
                ici.z.abs() < 0.05 && haut.abs() < 0.05,
                "{altitude} m : écart de {haut:.2} m en hauteur, {:.2} m au nord",
                ici.z
            );
        }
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

/// Un geste a la même portée à l'écran partout : son effet se calcule d'avance.
/// Le sol connu sous la caméra remplace le plancher de la scène : on descend jusqu'à hauteur d'homme, une montagne la soulève, et
/// l'on repart de tout en bas.
#[test]
fn la_camera_descend_jusqu_au_sol() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let mut p = Pilote::new(
        &s,
        Point {
            solidaire: true,
            distance: Metres(6.5e6),
            ..point("k:terre", "k:terre")
        },
    );
    let rayon = 6_376_000.0;
    let mut relief = 1_000.0;
    let suivre = |p: &mut Pilote, relief: f64, approche: f64| {
        p.geste(
            &s,
            Geste {
                approche,
                ..Geste::default()
            },
        );
        let terre = s.ephemeride().etat(Corps::TERRE, t.vers_tt().vers_tdb()).unwrap();
        let c = p.camera(&s, t, image_60()).unwrap();
        let hauteur = (c.position - terre.position).v.norme() - rayon - relief;
        p.survoler(&s, hauteur);
        hauteur
    };
    let mut hauteur = f64::INFINITY;
    for _ in 0..200 {
        hauteur = suivre(&mut p, relief, 1.0);
    }
    assert!((1.5..3.0).contains(&hauteur), "arrêtée à {hauteur} m du sol");
    // La montagne arrive sous elle : au plus une image de retard.
    relief += 400.0;
    suivre(&mut p, relief, 0.0);
    hauteur = suivre(&mut p, relief, 0.0);
    assert!((1.5..3.0).contains(&hauteur), "sous la montagne : {hauteur} m");
    for _ in 0..60 {
        hauteur = suivre(&mut p, relief, -1.0);
    }
    assert!(hauteur > 1_000.0, "clouée au sol : {hauteur} m");
}

#[test]
fn portee_exacte_des_gestes() {
    let s = systeme();
    let rayon = WGS84.demi_grand_axe().0;
    let proche = |a: f64, b: f64| assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} au lieu de {b}");
    let depuis = |altitude: f64, champ: f64, g: Geste| {
        let mut d = point("k:terre", "k:terre");
        (d.distance, d.champ) = (Metres(rayon + altitude), Radians(champ));
        let mut p = Pilote::new(&s, d);
        p.geste(&s, g);
        let d = p.destination().clone();
        (d.longitude.0 - 0.4, d.latitude.0 - 0.2, d.distance.0 - rayon, d)
    };
    let orbite = Geste {
        orbite: (0.5, 0.25),
        ..Geste::default()
    };
    // À un rayon d'altitude, l'image couvre au sol son propre champ. Deux fois plus bas ou à la loupe, moitié moins.
    for (altitude, champ, angle) in [(rayon, 0.8, 0.8), (rayon / 2.0, 0.8, 0.4), (rayon, 0.4, 0.4)] {
        let (lon, lat, haut, _) = depuis(altitude, champ, orbite);
        proche(lon, -0.5 * angle);
        proche(lat, 0.25 * angle);
        proche(haut / altitude, 1.0);
    }
    // De très loin, un écran entier fait au plus un demi-tour.
    let loin = Geste {
        orbite: (0.1, 0.1),
        ..Geste::default()
    };
    proche(depuis(1e12, 1.0, loin).0, -0.1 * std::f64::consts::PI);
    // Chaque cran retire la même part de l'altitude, et le contraire la rend.
    for (cran, reste) in [(1.0, 0.835_270_211_411_272), (-1.0, 1.197_217_363_121_81)] {
        let g = Geste {
            approche: cran,
            ..Geste::default()
        };
        proche(depuis(1e7, 0.8, g).2 / 1e7, reste);
    }
    let regard = Geste {
        regard: (0.1, -0.2),
        loupe: 1.0,
        ..Geste::default()
    };
    let d = depuis(1e7, 0.8, regard).3;
    proche(d.ecart.0.0, 0.08);
    proche(d.ecart.1.0, -0.16);
    proche(d.champ.0 / 0.8, 0.886_920_436_717_157);
}

/// L'image comble la même part de l'écart à chaque instant : 1 − 1/e en 60 ms.
#[test]
fn l_image_suit_la_main() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let part = 0.632_120_558_828_558;
    let mut depart = point("k:terre", "k:terre");
    depart.longitude = Radians(3.0);
    let mut p = Pilote::new(&s, depart.clone());
    // Par-dessus le demi-tour, au plus court.
    p.geste(
        &s,
        Geste {
            orbite: (-0.4, -0.1),
            approche: 5.0,
            loupe: 4.0,
            regard: (0.1, 0.05),
        },
    );
    p.corriger_exposition(&s, 2.0);
    p.corriger_exposition(&s, 1.0);
    let but = p.destination().clone();
    assert!((but.correction, p.correction()) == (3.0, 0.0) && but.longitude.0 < 0.0);
    let vue = p.camera(&s, t, Duree::fraction(60, 1000).unwrap()).unwrap();
    let entre = |a: f64, b: f64| a + (b - a) * part;
    let en_proportion = |a: f64, b: f64| exp(entre(ln(a), ln(b)));
    let tour = std::f64::consts::TAU;
    let mut voulu = but.clone();
    voulu.longitude = Radians(entre(3.0, but.longitude.0 + tour));
    voulu.latitude = Radians(entre(0.2, but.latitude.0));
    voulu.distance = Metres(en_proportion(depart.distance.0, but.distance.0));
    voulu.champ = Radians(en_proportion(depart.champ.0, but.champ.0));
    voulu.ecart = (Radians(but.ecart.0.0 * part), Radians(but.ecart.1.0 * part));
    let voulu = voulu.camera(&s, t).unwrap();
    assert!((vue.position.v - voulu.position.v).norme() < 1.0);
    assert!((vue.champ.0 - voulu.champ.0).abs() < 1e-9);
    assert!((0..3).all(|i| (vue.axes.0[i] - voulu.axes.0[i]).norme() < 1e-7));
    assert!((p.correction() - 3.0 * part).abs() < 1e-9);
    // Un nouveau point de vue garde l'exposition montrée, puis la rejoint. Une coupe la prend tout de suite.
    let montree = p.correction();
    p.aller(&s, point("k:lune", "k:lune"), false).unwrap();
    assert!(p.en_passage() && p.correction() == montree);
    p.aller(
        &s,
        Point {
            correction: -1.0,
            ..point("k:lune", "k:lune")
        },
        true,
    )
    .unwrap();
    assert!(!p.en_passage() && p.correction() == -1.0);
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

/// Près du sol, tourner la tête garde l'horizon droit, lever les yeux dépasse l'horizon et avancer suit le regard. De loin,
/// l'image s'écarte dans son propre plan. Entre les deux, descendre ne détourne pas le regard.
#[test]
fn l_horizon_reste_droit_au_sol() {
    let s = systeme();
    let t = date(2026, 12, 30, 21, 0, 0);
    let rayon = WGS84.demi_grand_axe().0;
    // Droite, haut et avant de l'image, chacun vers l'est, le nord et le zénith du lieu.
    let local = |p: &Point| {
        let c = p.camera(&s, t).unwrap();
        let m = p.repere(&s, t).unwrap().transposee();
        let vers = |lon: f64, lat: f64| m.appliquer(kerr_vue::point::direction(Radians(lon), Radians(lat)));
        let zenith = vers(p.longitude.0, p.latitude.0);
        let est = vers(p.longitude.0 + std::f64::consts::FRAC_PI_2, 0.0);
        let nord = zenith.vectoriel(est);
        [c.axes.0[0], c.axes.0[1], -c.axes.0[2]]
            .map(|v| [v.scalaire(est), v.scalaire(nord), v.scalaire(zenith)])
    };
    let azimut = |p: &Point| {
        let [_, _, a] = local(p);
        kerr_mesures::math::atan2(a[0], a[1])
    };
    let regard = |x: f64, y: f64| Geste {
        regard: (x, y),
        ..Geste::default()
    };
    let mut d = point("k:terre", "k:terre");
    (d.distance, d.champ) = (Metres(rayon + 1.0e7), Radians(1.0));
    let mut p = Pilote::new(&s, d);
    // De loin : à droite puis en haut, le nord reste en haut de l'image et le cap ne bouge pas.
    p.geste(&s, regard(0.4, 0.9));
    assert_eq!((p.destination().ecart.0.0, p.destination().cap.0), (0.4, 0.0));
    let avant = local(p.destination())[2];
    // La descente redresse l'image sans détourner le regard.
    for _ in 0..60 {
        p.geste(
            &s,
            Geste {
                approche: 1.0,
                ..Geste::default()
            },
        );
        let ici = local(p.destination())[2];
        assert!(
            (0..3).all(|i| (ici[i] - avant[i]).abs() < 1e-9),
            "{ici:?} au lieu de {avant:?}"
        );
    }
    assert!(local(p.destination())[0][2].abs() < 1e-12 && local(p.destination())[1][2] > 0.0);
    // Un tour complet, vers la droite : l'azimut suit le geste, l'horizon ne penche jamais.
    p.geste(&s, regard(0.0, 0.6));
    for _ in 0..70 {
        let a = azimut(p.destination());
        p.geste(&s, regard(0.1, 0.0));
        let tourne = (azimut(p.destination()) - a).rem_euclid(std::f64::consts::TAU);
        assert!((tourne - 0.1).abs() < 1e-9, "{tourne}");
        let [droite, haut, vers] = local(p.destination());
        assert!(droite[2].abs() < 1e-12 && haut[2] > 0.99 && vers[2].abs() < 0.2);
    }
    // Lever les yeux : le ciel, jusqu'au zénith et pas au-delà.
    p.geste(&s, regard(0.0, 9.0));
    let [_, haut, vers] = local(p.destination());
    assert!(vers[2] > 0.999 && haut[2] > 0.0, "{vers:?}");
    p.geste(&s, regard(0.0, -1.57));
    // Tirer le sol vers soi fait avancer droit devant.
    let (a, avant) = (azimut(p.destination()), p.destination().clone());
    p.geste(
        &s,
        Geste {
            orbite: (0.0, 0.01),
            ..Geste::default()
        },
    );
    let ici = p.destination();
    let est = (ici.longitude.0 - avant.longitude.0) * kerr_mesures::math::cos(avant.latitude.0);
    let chemin = kerr_mesures::math::atan2(est, ici.latitude.0 - avant.latitude.0);
    assert!((chemin - a).abs() < 1e-6, "{chemin} au lieu de {a}");
    // Baisser les yeux s'arrête à la verticale : au-delà, le sol passerait en haut.
    p.geste(&s, regard(0.0, -9.0));
    assert!(p.destination().ecart.1.0 == 0.0);
}
