//! Le parcours demandé à J03, sans écran : choisir une date, viser la Terre depuis la Lune, changer de corps,
//! sauvegarder et rouvrir.

use std::io;

use kerr_jeu::commande::{Commande, VITESSES, lire_date};
use kerr_jeu::partie::{ErreurOuverture, Partie, RefusPartie};
use kerr_jeu::vol::Allure;
use kerr_jeu::vue::Vue;
use kerr_langue::Langue;
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::math::{atan2, hypot};
use kerr_mesures::temps::{DateUtc, Duree, QualiteUtc};
use kerr_session::{Champ, IdSession};
use kerr_vue::pilote::Geste;
use proptest::prelude::*;

fn lire(f: &str) -> io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../contenu/{f}", env!("CARGO_MANIFEST_DIR")))
}
fn commencer(nom: &str) -> Partie {
    Partie::commencer(nom, IdSession(1), &lire).unwrap()
}
fn image() -> Duree {
    Duree::fraction(1, 60).unwrap()
}
fn faire(p: &mut Partie, commandes: &[&str]) {
    for c in commandes {
        let commande = Commande::lire(c).unwrap_or_else(|| panic!("« {c} » illisible"));
        assert_eq!(p.commander(commande), Ok(()), "{c}");
    }
}
/// Laisse la caméra arriver.
fn attendre(p: &mut Partie, images: u32) -> kerr_vue::cliche::Cliche {
    for _ in 0..images {
        p.avancer(image());
        p.cliche(image()).unwrap();
    }
    p.cliche(Duree::ZERO).unwrap()
}

#[test]
fn parcours_de_j03() {
    let mut p = commencer("terre-lune");
    faire(
        &mut p,
        &["date 2027-02-20T12:00:00Z", "vitesse 60", "aller kerr:lune"],
    );
    attendre(&mut p, 300);
    faire(
        &mut p,
        &[
            "viser kerr:terre",
            "solidaire oui",
            "orbite 0.3 -0.1",
            "approcher 4",
            "loupe 2",
            "exposer 1.5",
        ],
    );
    let c = attendre(&mut p, 300);
    let t = p.tableau(&c);
    assert_eq!(
        (t.ancre.dire(Langue::Francais), t.cible.dire(Langue::Anglais)),
        ("Lune", "Earth")
    );
    assert!(t.solidaire && t.vitesse == 60.0 && t.correction == 1.5);
    assert!((3.5e8..4.1e8).contains(&t.distance), "{t:?}");
    // Dix secondes réelles à soixante fois la vitesse : dix minutes.
    assert_eq!(t.date.to_string(), "2027-02-20T12:10:00.000Z");
    // La Terre est au centre de l'image, à l'aberration près.
    let v = c.axes.appliquer(c.corps[0].vers.unitaire().unwrap());
    assert!(v.z < -0.999_999, "{v:?}");

    let octets = p.sauvegarder();
    let mut q = Partie::rouvrir(&octets, IdSession(2), &lire).unwrap();
    assert_eq!((p.point(), p.date()), (q.point(), q.date()));
    assert_eq!(p.session().empreinte(), q.session().empreinte());
    assert_eq!(
        q.sauvegarder(),
        octets,
        "rouvrir puis sauvegarder rend le même fichier"
    );
    // Les deux continuent à l'identique. La caméra rouverte est déjà arrivée.
    let (a, b) = (attendre(&mut p, 60), attendre(&mut q, 60));
    assert_eq!(a.instant, b.instant);
    for (x, y) in a.corps.iter().zip(&b.corps) {
        assert!((x.vers - y.vers).norme() < 1e-6 * x.vers.norme());
    }
}

/// Une vue prise en plein passage se sauvegarde à destination.
#[test]
fn sauvegarde_en_plein_passage() {
    let mut p = commencer("terre-lune");
    attendre(&mut p, 5);
    faire(&mut p, &["aller kerr:lune"]);
    let en_route = attendre(&mut p, 30);
    let mut q = Partie::rouvrir(&p.sauvegarder(), IdSession(2), &lire).unwrap();
    let arrivee = q.cliche(Duree::ZERO).unwrap();
    assert!(arrivee.corps[1].vers.norme() < 7.0e6);
    assert!(en_route.corps[1].vers.norme() > 2.0 * arrivee.corps[1].vers.norme());
}

/// Descend au ras d'un plateau à mille mètres, comme l'application : elle dit à la partie la hauteur du sol qu'elle montre.
fn se_poser(p: &mut Partie) -> f64 {
    let mut altitude = 0.0;
    for _ in 0..400 {
        p.commander(Commande::Geste(Geste {
            approche: 1.0,
            ..Geste::default()
        }))
        .unwrap();
        altitude = survoler(p);
    }
    assert!((1_001.0..1_004.0).contains(&altitude), "posée à {altitude} m");
    altitude
}
fn survoler(p: &mut Partie) -> f64 {
    p.avancer(image());
    let c = p.cliche(image()).unwrap();
    let altitude = p.tableau(&c).altitude;
    p.survoler(altitude - 1_000.0);
    altitude
}

/// Une vue notée se retrouve au bit près, de l'orbite au sol, à la loupe, le regard ailleurs. Rien n'y dit qui joue.
#[test]
fn une_vue_notee_se_retrouve_au_bit_pres() {
    let mut p = commencer("terre-lune");
    let aller_retour = |p: &mut Partie| {
        let avant = p.cliche(Duree::ZERO).unwrap();
        let mut v = p.noter_vue();
        v.reglages.push(("volume".into(), "20".into()));
        v.notes.push(("taille".into(), "3600x2038".into()));
        let texte = v.ecrire();
        let lue = Vue::lire(&texte).unwrap();
        assert_eq!(lue, v, "{texte}");
        let mut q = Partie::depuis_vue(&lue, IdSession(2), &lire).unwrap();
        assert_eq!(q.cliche(Duree::ZERO).unwrap(), avant, "{texte}");
        // Elle ne bouge pas toute seule, même quand le temps passe.
        assert_eq!(attendre(&mut q, 30), avant);
        assert_eq!(q.noter_vue().point, v.point);
    };
    attendre(&mut p, 7);
    aller_retour(&mut p);
    faire(&mut p, &["vitesse 60", "aller kerr:lune"]);
    attendre(&mut p, 300);
    faire(
        &mut p,
        &["viser kerr:terre", "regard 0.1 0.2", "loupe 3", "exposer 1.5"],
    );
    attendre(&mut p, 211);
    aller_retour(&mut p);
    let mut p = commencer("terre-lune");
    se_poser(&mut p);
    faire(&mut p, &["regard 0.4 2.4"]);
    survoler(&mut p);
    survoler(&mut p);
    // En plein geste : ce que l'image montre, pas ce que la main demande encore.
    aller_retour(&mut p);
}

#[test]
fn une_vue_abimee_se_refuse() {
    let texte = commencer("terre-lune").noter_vue().ecrire();
    assert!(Vue::lire(&texte).is_ok());
    assert!(Vue::lire("").is_err() && Vue::lire(&texte.replace("kerr-vue 1", "kerr-vue 2")).is_err());
    for l in texte.lines().filter(|l| !l.starts_with('#')) {
        let sans = texte.replace(&format!("{l}\n"), "");
        assert!(Vue::lire(&sans).is_err() || l.starts_with("sol "), "sans « {l} »");
        assert!(Vue::lire(&format!("{texte}{l}\n")).is_err(), "deux fois « {l} »");
    }
    for (vrai, faux) in [
        ("scene terre-lune", "scene ../ailleurs"),
        ("pause non", "pause peut-être"),
    ] {
        assert!(Vue::lire(&texte.replace(vrai, faux)).is_err(), "{faux}");
    }
    let loin = Vue::lire(&texte.replace("ancre kerr:terre", "ancre kerr:mars")).unwrap();
    assert!(Partie::depuis_vue(&loin, IdSession(2), &lire).is_err());
}

/// Posée au sol, la caméra y revient quand la partie se rouvre, avant même que le relief soit chargé.
#[test]
fn une_partie_se_rouvre_au_sol() {
    let mut p = commencer("terre-lune");
    let avant = se_poser(&mut p);
    let mut q = Partie::rouvrir(&p.sauvegarder(), IdSession(2), &lire).unwrap();
    let c = q.cliche(Duree::ZERO).unwrap();
    let apres = q.tableau(&c).altitude;
    assert!(
        (apres - avant).abs() < 0.5,
        "enregistrée à {avant} m, rouverte à {apres} m"
    );
    // Le premier geste ne la fait pas sauter non plus.
    q.commander(Commande::Geste(Geste {
        orbite: (0.1, 0.0),
        ..Geste::default()
    }))
    .unwrap();
    let c = attendre(&mut q, 60);
    assert!((q.tableau(&c).altitude - avant).abs() < 5.0);
    // Le cadran compte depuis le sol, pas depuis l'ellipsoïde.
    let hauteur = q.tableau(&c).hauteur.unwrap();
    assert!((0.5..50.0).contains(&hauteur), "à {hauteur} m du sol");
}

/// Descendre à une hauteur y mène, même de très loin et même si le sol n'est pas encore connu. Le témoin fautif s'arrêtait à cent
/// kilomètres, le plancher d'un sol inconnu.
#[test]
fn une_hauteur_demandee_est_atteinte() {
    for connu in [true, false] {
        let mut p = commencer("terre-lune");
        faire(&mut p, &["lieu 6.865 45.833"]);
        for _ in 0..600 {
            if connu {
                survoler(&mut p);
            } else {
                attendre(&mut p, 1);
            }
        }
        for h in [15_000.0, 3_000.0, 800.0, 20_000.0] {
            p.commander(Commande::Hauteur(h)).unwrap();
            let mut ici = 0.0;
            for _ in 0..900 {
                ici = survoler(&mut p) - 1_000.0;
            }
            assert!(
                (ici - h).abs() < 0.011 * h,
                "{h} m demandés, {ici} m atteints, sol connu : {connu}"
            );
        }
    }
    // Un geste prend le pas : la caméra ne repart pas d'elle-même vers la hauteur demandée avant.
    let mut p = commencer("terre-lune");
    faire(&mut p, &["hauteur 5000"]);
    attendre(&mut p, 10);
    faire(&mut p, &["hauteur 300000", "aller kerr:lune"]);
    attendre(&mut p, 600);
    assert_eq!(p.point().ancre.to_string(), "kerr:lune");
    let avant = p.point().distance;
    p.survoler(1e6);
    assert_eq!(p.point().distance, avant);
}

/// Regarder un autre corps depuis le sol ne déplace pas la caméra, ni pendant le passage ni après.
#[test]
fn viser_depuis_le_sol_y_reste() {
    let mut p = commencer("terre-lune");
    let avant = se_poser(&mut p);
    faire(&mut p, &["viser kerr:lune"]);
    for _ in 0..400 {
        let altitude = survoler(&mut p);
        assert!((altitude - avant).abs() < 5.0, "de {avant} m à {altitude} m");
    }
}

/// L'altitude se compte depuis l'ellipsoïde : au pôle, le sol est 21 km plus près du centre qu'à l'équateur.
#[test]
fn altitude_au_dessus_de_l_ellipsoide() {
    let mut p = commencer("terre-lune");
    faire(&mut p, &["solidaire oui", "orbite 0 40"]);
    let c = attendre(&mut p, 600);
    let distance = c.corps[0].vers.norme();
    let altitude = p.tableau(&c).altitude;
    assert!(
        (distance - altitude - 6_356_752.0).abs() < 500.0,
        "à {distance} m du centre, {altitude} m"
    );
}

#[test]
fn vitesses_et_pause() {
    let mut p = commencer("terre-lune");
    let v = |p: &mut Partie| {
        let c = p.cliche(Duree::ZERO).unwrap();
        (p.tableau(&c).vitesse, p.tableau(&c).pause)
    };
    for attendu in &VITESSES[1..] {
        faire(&mut p, &["plus-vite"]);
        assert_eq!(v(&mut p).0, *attendu);
    }
    faire(&mut p, &["plus-vite", "moins-vite"]);
    assert_eq!(v(&mut p).0, VITESSES[VITESSES.len() - 2]);
    // Entre deux crans, on rejoint le voisin.
    faire(&mut p, &["vitesse 45", "plus-vite"]);
    assert_eq!(v(&mut p).0, 60.0);
    faire(&mut p, &["vitesse 45", "moins-vite"]);
    assert_eq!(v(&mut p).0, 10.0);
    p.commander(Commande::BasculerPause).unwrap();
    let avant = p.date();
    attendre(&mut p, 10);
    assert_eq!((p.date(), v(&mut p).1), (avant, true));
    p.commander(Commande::BasculerPause).unwrap();
    attendre(&mut p, 10);
    assert!(p.date() > avant);
    // Refus sans effet.
    for faux in [0.0, -3.0, 1e9, f64::NAN] {
        assert!(
            matches!(p.commander(Commande::Vitesse(faux)), Err(RefusPartie::Session(_))),
            "{faux}"
        );
        assert_eq!(v(&mut p).0, 10.0);
    }
}

/// Au bout des dates couvertes, le temps s'arrête au lieu de sortir du monde connu.
#[test]
fn bord_des_dates() {
    let mut p = commencer("terre-lune");
    faire(&mut p, &["date 2149-12-28T00:00:00Z", "vitesse 1000000"]);
    let c = attendre(&mut p, 60);
    let t = p.tableau(&c);
    assert!(t.pause && t.bute, "{t:?}");
    assert_eq!(t.qualite, QualiteUtc::Extrapolee);
    // On en repart en changeant de date.
    faire(&mut p, &["date 2030-01-01T00:00:00Z", "pause non"]);
    let c = attendre(&mut p, 2);
    assert!(!p.tableau(&c).bute);
    let avant = p.date();
    for (d, attendu) in [("2150-06-01", false), ("1972-01-01", false), ("1969-07-20", true)] {
        match p.commander(Commande::Date(lire_date(d).unwrap())) {
            Err(RefusPartie::HorsDates { debut, fin }) => assert!(!attendu && debut < fin, "{d}"),
            Err(RefusPartie::Session(_)) => assert!(attendu, "{d}"),
            autre => panic!("{d} : {autre:?}"),
        }
    }
    assert!(p.commander(Commande::Decaler(-3_000_000_000)).is_err());
    assert_eq!(p.date(), avant);
    faire(&mut p, &["decaler 86400"]);
    assert_eq!(p.date(), avant + Duree::secondes(86_400));
}

#[test]
fn corps_suivants_et_depart() {
    let mut p = commencer("eclipse-2026");
    let initial = (p.point().clone(), p.date());
    let mut vus = Vec::new();
    for _ in 0..3 {
        faire(&mut p, &["suivant"]);
        vus.push(p.point().ancre.to_string());
        attendre(&mut p, 20);
    }
    assert_eq!(vus, ["kerr:lune", "kerr:soleil", "kerr:terre"]);
    let inconnu = Commande::Aller(Nom::new("kerr:mars").unwrap());
    let avant = p.point().clone();
    assert!(matches!(p.commander(inconnu), Err(RefusPartie::Vue(_))));
    assert_eq!(*p.point(), avant);
    faire(&mut p, &["vitesse 600", "depart"]);
    assert_eq!((p.point().clone(), p.date()), initial);
}

#[test]
fn commandes_ecrites() {
    for bon in [
        "pause oui",
        "vitesse 3.5",
        "date 2026-08-12",
        "date 2026-08-12 17:46",
        "decaler -60",
        "regard 0.1 0.2",
        "lieu 6.865 45.833",
        "loupe -1",
        "tenir",
        "tenir avant droite regard-haut vite",
        "depart",
    ] {
        assert!(Commande::lire(bon).is_some(), "{bon}");
    }
    for faux in [
        "",
        "pause",
        "pause peut-être",
        "vitesse",
        "vitesse nan",
        "vitesse 1 2",
        "date 2026-13-01",
        "date 2026-02-30",
        "date 2026-01-01T25:00",
        "date hier",
        "aller",
        "aller Terre!",
        "lieu 6.865",
        "lieu 0 91",
        "orbite 1",
        "orbite inf 0",
        "depart vite",
        "voler",
        "tenir avant partout",
    ] {
        assert!(Commande::lire(faux).is_none(), "{faux}");
    }
    let d = DateUtc::new(2016, 12, 31, 23, 59, 60).unwrap();
    assert_eq!(lire_date("2016-12-31T23:59:60Z"), Some(d));
    assert_eq!(lire_date("2017-12-31T23:59:60Z"), None);
}

/// Le lieu demandé, lu sur une carte, passe au milieu de l'image. Confondre sa latitude avec l'angle au centre de la Terre le
/// manquerait de 21 km.
#[test]
fn un_lieu_se_rejoint() {
    let mut p = commencer("terre-lune");
    let distance = p.point().distance;
    faire(&mut p, &["lieu 6.865 45.833"]);
    let c = attendre(&mut p, 600);
    assert_eq!(p.point().distance, distance);
    let vue = &c.corps[0];
    let v = vue.axes.appliquer(-vue.vers).unitaire().unwrap();
    let (a, b) = vue.rayons;
    // Normale de l'ellipsoïde au point visé : c'est elle qui donne la latitude d'une carte.
    let normale = atan2(v.z / (b * b), hypot(v.x, v.y) / (a * a)).to_degrees();
    let longitude = atan2(v.y, v.x).to_degrees();
    assert!(
        (normale - 45.833).abs() < 1e-3 && (longitude - 6.865).abs() < 1e-3,
        "{normale} {longitude}"
    );
    let au_centre = atan2(v.z, hypot(v.x, v.y)).to_degrees();
    assert!((au_centre - 45.833).abs() > 0.15, "{au_centre}");
}

/// Une partie d'avant le cap se rouvre le nord en haut. Un cap abîmé est refusé.
#[test]
fn un_cap_absent_vaut_le_nord() {
    let mut p = commencer("terre-lune");
    faire(&mut p, &["approcher 60", "regard 0.3 1.1"]);
    assert!(p.point().cap.0 != 0.0);
    let d = Champ::decoder(&p.sauvegarder()).unwrap();
    let avec = |cap: Option<Champ>| {
        let mut d = d.clone();
        let Champ::Objet(partie) = &mut d else { panic!() };
        let Some(Champ::Objet(vue)) = partie.get_mut("vue") else {
            panic!()
        };
        match cap {
            Some(c) => vue.insert("cap".into(), c),
            None => vue.remove("cap"),
        };
        Partie::rouvrir(&d.encoder(), IdSession(2), &lire)
    };
    assert_eq!(avec(None).unwrap().point().cap.0, 0.0);
    assert!(avec(Some(Champ::Texte("nord".into()))).is_err());
}

#[test]
fn sauvegardes_fautives_refusees() {
    let p = commencer("terre-lune");
    let bon = p.sauvegarder();
    let refus = |o: &[u8]| Partie::rouvrir(o, IdSession(2), &lire).err();
    assert!(matches!(
        refus(&bon[..bon.len() - 1]),
        Some(ErreurOuverture::Document(_))
    ));
    assert!(matches!(
        refus(b"autre chose"),
        Some(ErreurOuverture::Document(_))
    ));
    // Une session seule est un document valide, pas une partie.
    assert_eq!(
        refus(&p.session().sauvegarder()),
        Some(ErreurOuverture::Illisible)
    );
    // La scène a disparu du disque : dit comme tel.
    let sans = |f: &str| {
        if f.starts_with("scenes/") {
            Err(io::ErrorKind::NotFound.into())
        } else {
            lire(f)
        }
    };
    assert!(matches!(
        Partie::rouvrir(&bon, IdSession(2), &sans).err(),
        Some(ErreurOuverture::Contenu(_))
    ));
    let change = |cle: &str, v: kerr_session::Champ| {
        let kerr_session::Champ::Objet(mut d) = kerr_session::Champ::decoder(&bon).unwrap() else {
            panic!()
        };
        match cle.strip_prefix("vue.") {
            None => {
                d.insert(cle.into(), v);
            }
            Some(k) => {
                let Some(kerr_session::Champ::Objet(vue)) = d.get_mut("vue") else {
                    panic!()
                };
                vue.insert(k.into(), v);
            }
        }
        kerr_session::Champ::Objet(d).encoder()
    };
    use kerr_session::Champ::{Entier, Reel, Texte};
    for (cle, v) in [
        ("version", Entier(2)),
        ("scene", Entier(1)),
        ("vue", Entier(1)),
        ("vue.ancre", Texte("kerr:mars".into())),
        ("vue.cible", Texte("n'importe quoi".into())),
        ("vue.distance", Reel(f64::NAN)),
        ("vue.solidaire", Entier(1)),
    ] {
        assert_eq!(refus(&change(cle, v)), Some(ErreurOuverture::Illisible), "{cle}");
    }
    // Une distance absurde mais finie est ramenée dans les bornes de la vue.
    let q = Partie::rouvrir(&change("vue.distance", Reel(1.0)), IdSession(2), &lire).unwrap();
    assert!(q.point().distance.0 > 6.4e6);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 300, failure_persistence: None, ..ProptestConfig::default() })]

    /// Suites quelconques de commandes : jamais de panique, une image à chaque pas, et une sauvegarde qui se rouvre.
    #[test]
    fn suites_quelconques(gestes in prop::collection::vec((0u8..15, -2.0f64..2.0, -2.0f64..2.0), 1..40)) {
        let mut p = commencer("clair-de-terre");
        for (g, a, b) in gestes {
            let c = match g {
                0 => Commande::BasculerPause,
                1 => Commande::Accelerer(a > 0.0),
                2 => Commande::Decaler((a * 1e9) as i64),
                3 => Commande::Suivant,
                4 => Commande::Viser(Nom::new(["kerr:terre", "kerr:lune", "kerr:soleil", "kerr:rien"][(b.abs() * 1.99) as usize]).unwrap()),
                5 => Commande::Solidaire(a > 0.0),
                6 => Commande::Exposer(a * 20.0),
                7 => Commande::Depart,
                8 => Commande::Vitesse(a * 1e6),
                9 => Commande::Lieu(a * 100.0, b * 50.0),
                _ => Commande::Geste(Geste { orbite: (a, b), approche: a * 9.0, regard: (b, a), loupe: b * 9.0 }),
            };
            let _ = p.commander(c);
            p.avancer(image());
            prop_assert!(p.cliche(image()).is_ok());
        }
        let q = Partie::rouvrir(&p.sauvegarder(), IdSession(2), &lire).unwrap();
        prop_assert_eq!(p.point(), q.point());
        prop_assert_eq!(p.date(), q.date());
    }
}

/// Viser la Lune depuis une orbite haute, puis tenir la touche avant : on y arrive, et on s'y arrête. L'élan qui restait au
/// moment de viser détournait le regard : la caméra passait à 30 000 km de la Lune et filait sans fin.
#[test]
fn tenir_avant_mene_a_la_lune_et_s_y_arrete() {
    let mut p = commencer("terre-lune");
    faire(
        &mut p,
        &["date 2026-06-21T09:00:00Z", "aller kerr:terre", "lieu 6.87 45.75"],
    );
    attendre(&mut p, 240);
    faire(&mut p, &["tenir monter vite"]);
    attendre(&mut p, 120);
    faire(&mut p, &["tenir", "viser kerr:lune"]);
    attendre(&mut p, 240);
    faire(&mut p, &["tenir avant vite"]);
    attendre(&mut p, 900);
    let d = p.point();
    assert!(
        d.ancre.to_string() == "kerr:lune" && d.distance.0 < 1.8e6,
        "{d:?}"
    );
}

/// Chaque départ proposé à l'accueil s'ouvre, porte un titre, et ne touche pas aux réglages du joueur.
#[test]
fn chaque_depart_s_ouvre() {
    let dossier = format!("{}/../../contenu/departs", env!("CARGO_MANIFEST_DIR"));
    let mut n = 0;
    for e in std::fs::read_dir(dossier).unwrap() {
        let f = e.unwrap().path();
        let v = Vue::lire(&std::fs::read_to_string(&f).unwrap()).unwrap();
        for cle in ["titre", "titre-en"] {
            assert!(v.note(cle).is_some_and(|t| !t.is_empty()), "{f:?} : {cle}");
        }
        assert!(v.reglages.is_empty(), "{f:?}");
        let mut p = Partie::depuis_vue(&v, IdSession(1), &lire).unwrap();
        attendre(&mut p, 2);
        n += 1;
    }
    assert!(n >= 4, "{n} départs");
}

fn vue_de_depart(f: &str) -> Vue {
    let f = format!("{}/../../contenu/departs/{f}", env!("CARGO_MANIFEST_DIR"));
    Vue::lire(&std::fs::read_to_string(f).unwrap()).unwrap()
}

/// Du vide à l'air, puis une vitesse par rapport au sol : la rotation de la Terre ne compte pas.
#[test]
fn le_vol_dit_l_air_et_la_vitesse() {
    let voler = |p: &mut Partie| {
        let c = p.cliche(Duree::ZERO).unwrap();
        p.vol(&c).unwrap()
    };
    // Loin au-dessus, puis sur un corps sans air : rien.
    let mut p = Partie::commencer("terre-lune", IdSession(1), &lire).unwrap();
    assert_eq!(voler(&mut p).air, 0.0);
    let mut lune = Partie::commencer("lune-seule", IdSession(1), &lire).unwrap();
    assert_eq!(voler(&mut lune).air, 0.0);
    // Près du sol de Toulon : presque tout l'air, et la place des cartes.
    let mut bas =
        Partie::depuis_vue(&vue_de_depart("1-toulon-rayons-du-soir.txt"), IdSession(1), &lire).unwrap();
    let v = voler(&mut bas);
    assert!((0.9..=1.0).contains(&v.air), "{v:?}");
    assert!(
        (v.latitude - 43.12).abs() < 0.1 && (v.longitude - 6.05).abs() < 0.1,
        "{v:?}"
    );
    let mut a = Allure::default();
    a.suivre(Some(&v), 1.0, false);
    assert_eq!(a.vitesse.norme(), 0.0, "la première image ne dit pas de vitesse");
    bas.commander(Commande::Pause(false)).unwrap();
    attendre(&mut bas, 2);
    a.suivre(Some(&voler(&mut bas)), 2.0, false);
    assert!(a.vitesse.norme() < 0.2, "{a:?}");
}

/// Un lieu, un regard et un geste connus d'avance, lus sur le cadran.
#[test]
fn le_cadran_dit_vrai() {
    use kerr_mesures::longueur::Metres;
    let mut v = vue_de_depart("1-toulon-rayons-du-soir.txt");
    v.pause = true;
    let lire_a = |cap: f64, leve: f64, nord: f64, distance: f64| {
        let mut w = v.clone();
        w.point.cap = Radians(cap.to_radians());
        // Zéro regarde le centre du corps ; un quart de tour, l'horizon.
        w.point.ecart = (Radians(0.0), Radians((90.0 + leve).to_radians()));
        w.point.latitude = Radians(w.point.latitude.0 + nord);
        w.point.distance = Metres(w.point.distance.0 + distance);
        let mut p = Partie::depuis_vue(&w, IdSession(1), &lire).unwrap();
        let c = p.cliche(Duree::ZERO).unwrap();
        p.vol(&c).unwrap()
    };
    let depart = lire_a(0.0, 0.0, 0.0, 0.0);
    // Le cap de la caméra se compte depuis le nord, vers l'est : le cadran lit le même, même presque à la verticale.
    for (cap, leve) in [
        (0.0, 20.0),
        (90.0, 0.0),
        (200.0, -45.0),
        (300.0, -89.0),
        (45.0, 89.0),
    ] {
        let l = lire_a(cap, leve, 0.0, 0.0);
        let ecart = (l.cap - cap + 180.0).rem_euclid(360.0) - 180.0;
        assert!(ecart.abs() < 0.3, "{cap}, {leve} : {}", l.cap);
        // La verticale des cartes n'est pas tout à fait celle du centre : jusqu'à 0,2°.
        assert!((l.assiette - leve).abs() < 0.3, "{leve} : {}", l.assiette);
    }
    // Cent mètres au nord en une seconde, puis dix mètres plus haut.
    let mut a = Allure::default();
    a.suivre(Some(&depart), 1.0, false);
    a.suivre(Some(&lire_a(0.0, 0.0, 100.0 / 6_368_000.0, 0.0)), 1.0, false);
    assert!(
        (a.vitesse.y - 100.0).abs() < 1.0 && a.vitesse.x.abs() < 0.1,
        "{a:?}"
    );
    assert!(a.lue.y > 90.0 && a.lue.y < a.vitesse.y, "{a:?}");
    let mut a = Allure::default();
    a.suivre(Some(&depart), 1.0, false);
    a.suivre(Some(&lire_a(0.0, 0.0, 0.0, 10.0)), 1.0, false);
    assert!((a.vitesse.z - 10.0).abs() < 0.1, "{a:?}");
    // Un saut n'est pas un mouvement.
    a.suivre(Some(&depart), 1.0, true);
    assert_eq!(a.lue.norme(), 0.0);
}
