use super::*;
use kerr_jeu::commande::lire_date;
use kerr_mesures::identite::Nom;
use proptest::prelude::*;

const HAUT: f64 = 15_000_000.0;

fn departs() -> Vec<(Titre, Depart)> {
    vec![
        (Titre::partout("Toulon"), Depart::Scene("toulon".into())),
        (
            Titre::nouveau("Toulon, les rayons du soir", "Toulon, evening rays"),
            Depart::Vue("1.txt".into()),
        ),
        (
            Titre::nouveau("Éclipse du 12 août 2026", "Eclipse of 12 August 2026"),
            Depart::Scene("eclipse-2026".into()),
        ),
    ]
}
fn lire(t: &str) -> Result<Vec<Ordre>, Incompris> {
    comprendre(t, &departs(), 2_000.0)
}
fn jeu(c: Commande) -> Ordre {
    Ordre::Jeu(c, None)
}
/// Sans les noms : ce que la phrase fait.
fn nus(o: Vec<Ordre>) -> Vec<Ordre> {
    o.into_iter()
        .map(|o| match o {
            Ordre::Jeu(c, _) => jeu(c),
            Ordre::Partir(_, d) => Ordre::Partir(Titre::default(), d),
            o => o,
        })
        .collect()
}

#[test]
fn des_phrases_comme_on_en_dit() {
    let corps = |n: &str| Nom::new(n).unwrap();
    let date = |t: &str| jeu(Commande::Date(lire_date(t).unwrap()));
    let paris = || jeu(Commande::Lieu(2.35, 48.86));
    let cas: Vec<(&str, Vec<Ordre>)> = vec![
        ("Va sur la Lune", vec![jeu(Commande::Aller(corps("kerr:lune")))]),
        (
            "TARS, emmène-moi vers le Soleil s'il te plaît",
            vec![jeu(Commande::Aller(corps("kerr:soleil")))],
        ),
        (
            "take us to the Moon please",
            vec![jeu(Commande::Aller(corps("kerr:lune")))],
        ),
        (
            "regarde la Terre",
            vec![jeu(Commande::Viser(corps("kerr:terre")))],
        ),
        (
            "look at the Sun",
            vec![jeu(Commande::Viser(corps("kerr:soleil")))],
        ),
        ("Paris", vec![paris()]),
        ("va au-dessus de Paris", vec![paris()]),
        (
            "Fly over Paris at 6 pm, then record",
            vec![paris(), Ordre::Heure(64_800), Ordre::Filmer(true)],
        ),
        (
            "va à Paris à 18 h puis filme",
            vec![paris(), Ordre::Heure(64_800), Ordre::Filmer(true)],
        ),
        (
            "va à Paris à 800 m à 18h30",
            vec![paris(), jeu(Commande::Hauteur(800.0)), Ordre::Heure(66_600)],
        ),
        ("va au Caire", vec![jeu(Commande::Lieu(31.24, 30.04))]),
        ("go to New York", vec![jeu(Commande::Lieu(-74.01, 40.71))]),
        ("au pôle Sud", vec![jeu(Commande::Lieu(0.0, -90.0))]),
        (
            "au-dessus du mont Blanc à 5 km du sol",
            vec![jeu(Commande::Lieu(6.87, 45.83)), jeu(Commande::Hauteur(5000.0))],
        ),
        ("va à 43,1 6,02", vec![jeu(Commande::Lieu(6.02, 43.1))]),
        ("va à 33,9° S, 70,5° O", vec![jeu(Commande::Lieu(-70.5, -33.9))]),
        ("descends à 800 m", vec![jeu(Commande::Hauteur(800.0))]),
        ("monte jusqu'à 1,5 km", vec![jeu(Commande::Hauteur(1500.0))]),
        ("climb to 10000 feet", vec![jeu(Commande::Hauteur(3048.0))]),
        ("mets 18 h 30", vec![Ordre::Heure(66_600)]),
        ("set the time to 18:30", vec![Ordre::Heure(66_600)]),
        ("à midi", vec![Ordre::Heure(43_200)]),
        ("midnight", vec![Ordre::Heure(0)]),
        ("12 am", vec![Ordre::Heure(0)]),
        ("le 12 août", vec![Ordre::Jour(12, 8)]),
        (
            "le 1er janvier à midi",
            vec![Ordre::Jour(1, 1), Ordre::Heure(43_200)],
        ),
        ("le 12 août 2026 à 17 h 46", vec![date("2026-08-12 17:46")]),
        ("August 12, 2026 at 17:46", vec![date("2026-08-12 17:46")]),
        ("2026-08-12", vec![date("2026-08-12 0:0")]),
        ("avance de 3 heures", vec![jeu(Commande::Decaler(10_800))]),
        ("recule d'un jour", vec![jeu(Commande::Decaler(-86_400))]),
        ("skip two weeks", vec![jeu(Commande::Decaler(1_209_600))]),
        ("pause", vec![jeu(Commande::Pause(true))]),
        ("mets la pause", vec![jeu(Commande::Pause(true))]),
        ("mets en pause", vec![jeu(Commande::Pause(true))]),
        ("arrête le temps", vec![jeu(Commande::Pause(true))]),
        ("reprends", vec![jeu(Commande::Pause(false))]),
        ("accélère le temps", vec![jeu(Commande::Accelerer(true))]),
        ("slow down time", vec![jeu(Commande::Accelerer(false))]),
        ("temps réel", vec![jeu(Commande::Vitesse(1.0))]),
        ("back to real time", vec![jeu(Commande::Vitesse(1.0))]),
        ("temps x 100", vec![jeu(Commande::Vitesse(100.0))]),
        ("60 fois plus vite", vec![jeu(Commande::Vitesse(60.0))]),
        ("filme", vec![Ordre::Filmer(true)]),
        ("arrête de filmer", vec![Ordre::Filmer(false)]),
        ("stop recording", vec![Ordre::Filmer(false)]),
        ("prends une photo", vec![Ordre::Photo]),
        ("take a screenshot", vec![Ordre::Photo]),
        ("garde cette vue", vec![Ordre::Noter]),
        ("sauvegarde la partie", vec![Ordre::Sauver]),
        ("rouvre la sauvegarde", vec![Ordre::Rouvrir]),
        ("annule", vec![Ordre::Annuler]),
        ("coupe le son", vec![Ordre::Son(0)]),
        ("mets le son à 30 %", vec![Ordre::Son(30)]),
        ("mute", vec![Ordre::Son(0)]),
        ("parle anglais", vec![Ordre::Langue(Langue::Anglais)]),
        ("switch to French", vec![Ordre::Langue(Langue::Francais)]),
        ("plein écran", vec![Ordre::PleinEcran]),
        ("cache les nuages", vec![Ordre::Effet("nuages", false)]),
        ("turn on the city lights", vec![Ordre::Effet("villes", true)]),
        ("montre le cadran", vec![Ordre::Cadran(true)]),
        ("où suis-je ?", vec![Ordre::Repondre(Question::Place)]),
        ("where am I?", vec![Ordre::Repondre(Question::Place)]),
        ("quelle heure est-il ?", vec![Ordre::Repondre(Question::Heure)]),
        ("how fast are we?", vec![Ordre::Repondre(Question::Vitesse)]),
        ("how high am I", vec![Ordre::Repondre(Question::Hauteur)]),
        ("aide", vec![Ordre::Repondre(Question::Aide)]),
        ("les rayons du soir à Toulon", vec![]),
        ("Toulon, les rayons du soir", vec![]),
    ];
    for (t, voulu) in cas {
        if voulu.is_empty() {
            continue;
        }
        assert_eq!(lire(t).map(nus), Ok(voulu), "« {t} »");
    }
}

/// Une phrase qu'on ne comprend pas en entier ne fait rien, même si un de ses mots est un ordre.
#[test]
fn a_moitie_compris_ne_fait_rien() {
    let mut faux = Vec::new();
    for (t, mot) in [
        ("pourquoi la pause ?", "pourquoi"),
        ("annule la mission", "mission"),
        ("va à Atlantis", "Atlantis"),
        ("va à Paris en vélo", "vélo"),
        ("filme le chat", "chat"),
        ("monte de 500 m", "500"),
        ("descends à 800", "800"),
        ("mets 25 h", "25"),
        ("le 30 février", "février"),
        ("cache la Lune", "Lune"),
        ("avance de 3", "3"),
        ("son à 300 %", "%"),
        ("va à Paris, puis explose", "explose"),
        ("va à 95° N, 10° E", "10°"),
        ("va au-dessus de Paris en sous-marin", "sous-marin"),
    ] {
        match lire(t) {
            Err(Incompris::Mot(m)) => {
                faux.extend((m != mot).then(|| format!("« {t} » : {m}, attendu {mot}")))
            }
            r => panic!("« {t} » : {r:?}"),
        }
    }
    assert!(faux.is_empty(), "{faux:#?}");
    for t in ["", "   ", "?!", "s'il te plaît", "TARS"] {
        assert_eq!(lire(t), Err(Incompris::Rien), "« {t} »");
    }
    assert_eq!(lire(&"photo, ".repeat(20)), Err(Incompris::TropLong));
}

/// Venir de loin s'arrête à une hauteur d'où le lieu se voit ; une hauteur dite l'emporte ; de près, on garde la sienne.
#[test]
fn on_arrive_ou_l_on_voit() {
    let hauteurs = |t: &str, altitude| -> Vec<f64> {
        let o = comprendre(t, &[], altitude).unwrap();
        o.iter()
            .filter_map(|o| match o {
                Ordre::Jeu(Commande::Hauteur(h), _) => Some(*h),
                _ => None,
            })
            .collect()
    };
    assert_eq!(hauteurs("Tokyo", HAUT), [15_000.0]);
    assert_eq!(hauteurs("Tokyo à 300 km", HAUT), [300_000.0]);
    assert!(hauteurs("Tokyo", 3_000.0).is_empty());
}

/// Tous les lieux, tous les départs, dans les deux langues, et chaque annonce se lit dans les deux.
#[test]
fn tout_ce_qui_a_un_nom_se_demande() {
    for (fr, en, lon, lat) in crate::lieux::LIEUX {
        for t in [
            format!("va à {fr}"),
            format!("fly to {en}"),
            fr.to_uppercase(),
            en.into(),
        ] {
            let o = lire(&t).unwrap_or_else(|e| panic!("« {t} » : {e:?}"));
            assert!(
                matches!(&o[..], [Ordre::Jeu(Commande::Lieu(a, b), Some(_))] if (*a, *b) == (lon, lat)),
                "« {t} » : {o:?}"
            );
        }
        assert!(lon.abs() <= 180.0 && lat.abs() <= 90.0);
    }
    for (t, d) in departs()
        .iter()
        .filter(|(_, d)| matches!(d, Depart::Vue(_)) || d == &Depart::Scene("eclipse-2026".into()))
    {
        for l in Langue::TOUTES {
            for p in [t.dire(l).to_owned(), format!("ouvre {}", t.dire(l))] {
                let va = Ordre::Partir(t.clone(), d.clone());
                assert_eq!(lire(&p), Ok(vec![va.clone()]), "« {p} »");
                // Un titre à virgule se laisse précéder et suivre.
                let p = format!("pause, {p}, puis cache les nuages et filme");
                let voulu = vec![
                    jeu(Commande::Pause(true)),
                    va,
                    Ordre::Effet("nuages", false),
                    Ordre::Filmer(true),
                ];
                assert_eq!(lire(&p), Ok(voulu), "« {p} »");
            }
        }
    }
    // Un nom seul est un lieu : on y va sans quitter la partie.
    assert!(matches!(
        &lire("Toulon").unwrap()[..],
        [Ordre::Jeu(Commande::Lieu(..), _)]
    ));
}

#[test]
fn le_lieu_d_a_cote() {
    let nom = |lon, lat| proche(lon, lat).map(|t| t.dire(Langue::Francais).to_owned());
    assert_eq!(nom(5.95, 43.10), Some("Toulon".into()));
    assert_eq!(nom(7.3, 43.6), Some("Nice".into()));
    // Au large de Bordeaux, personne. De part et d'autre de la ligne de changement de date non plus.
    assert_eq!((nom(-4.0, 45.0), nom(179.9, -36.0)), (None, None));
}

#[test]
fn les_annonces() {
    for (t, fr, en) in [
        (
            "va à Londres à 18 h, puis filme",
            "Londres · 18:00 UTC · je filme",
            "London · 18:00 UTC at the clock · recording",
        ),
        ("regarde la Lune", "regard vers la Lune", "looking at the Moon"),
        ("recule de 2 jours", "plus tôt de 2 jours", "2 days earlier"),
        ("avance d'une heure", "plus tard de 1 heure", "1 hour later"),
        ("le 12 août", "le 12 août", "on 12 August"),
        ("monte à 12 km", "à 12 km du sol", "12 km above the ground"),
        ("cache les nuages", "Nuages : non", "Clouds: no"),
        ("où suis-je", "", ""),
    ] {
        let o = lire(t).unwrap();
        assert_eq!(annoncer(&o, Langue::Francais), fr, "« {t} »");
        assert_eq!(annoncer(&o, Langue::Anglais), en, "« {t} »");
    }
}

proptest! {
    /// N'importe quelle suite de mots du jeu, ou de signes : une réponse, jamais une panne, jamais plus d'ordres que permis.
    #[test]
    fn rien_ne_le_casse(
        mots in prop::collection::vec(prop::sample::select(vec![
            "va", "à", "Paris", "18", "h", "30", "-5", "999999999999", "1e400", "12", "août", "2026", "filme", "puis", ",", "de", "km",
            "m", "monte", "x", "temps", "lune", "go", "the", "son", "%", "°", "N", "fois", "le", "recule", "jours", "24:61", "2026-13-40",
            "--", "é", "🚀", "nan", "inf",
        ]), 0..14),
        signes in "\\PC{0,40}",
    ) {
        for t in [mots.join(" "), signes] {
            if let Ok(o) = comprendre(&t, &departs(), HAUT) {
                prop_assert!(!o.is_empty() && o.len() <= ORDRES_MAX, "{:?}", o);
                for l in Langue::TOUTES {
                    annoncer(&o, l);
                }
            }
        }
    }
}
