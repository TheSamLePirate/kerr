//! Contrat des ordres : validation, atomicité, idempotence, autorité.

mod commun;
use commun::*;
use kerr_mesures::temps::Duree;
use kerr_mesures::unite::{Dimension, Unite};
use kerr_session::*;

fn refuse(i: Issue) -> Refus {
    match i {
        Issue::Refuse(r) => r,
        autre => panic!("attendu un refus, obtenu {autre:?}"),
    }
}

/// SEC-EC130-01 (registre, DL-8). TARS demande un secours au treuil avec un appareil qui n'en a pas. L'ancien
/// jeu changeait la date avant de refuser. Ici la date, le plein et la pose sont intacts.
#[test]
fn sec_ec130_01_un_secours_refuse_ne_change_rien() {
    let mut s = session(1);
    s.inscrire(nom("essai:ec130"), Box::new(Machine::new(false)))
        .unwrap();
    s.inscrire(nom("essai:h145"), Box::new(Machine::new(true)))
        .unwrap();
    s.pas(Duree::secondes(2));
    let avant = s.releve_complet();
    let vue = s.publier();

    let demande = |s: &Session, n, cible| {
        ordre(
            s,
            Canal::Tars,
            n,
            vec![changer_date(date(2026, 7, 14)), secours(cible)],
        )
    };
    let r = refuse(s.soumettre(demande(&s, 1, "essai:ec130")));
    assert_eq!(r, Refus::choix("secours.treuil_absent", vec!["h145"]));
    assert_eq!(r.nature(), NatureRefus::ChoixNecessaire);
    assert_eq!(avant.premier_ecart(&s.releve_complet()), None);
    // Même vue pour le joueur. Seul le compteur d'événements a avancé : le refus est noté à l'audit.
    let apres = Instantane {
        evenements: vue.evenements,
        ..(*s.publier()).clone()
    };
    assert_eq!((&*vue, vue.evenements + 1), (&apres, s.publier().evenements));
    // Le refus n'est visible que dans l'audit, avec sa cause.
    let dernier = s
        .journal()
        .depuis(s.journal().suivant() - 1)
        .unwrap()
        .next()
        .unwrap();
    assert!(matches!(&dernier.nature, Nature::OrdreRefuse(x) if *x == r));
    assert_eq!(dernier.cause.as_ref().unwrap().numero, 1);

    // Témoin sain : le même ordre aboutit avec le bon appareil, date comprise.
    assert!(matches!(
        s.soumettre(demande(&s, 2, "essai:h145")),
        Issue::Accepte { .. }
    ));
    assert_eq!(s.date(), tt(date(2026, 7, 14)));
    // Équiper puis partir dans le même ordre : la seconde action voit l'effet de la première.
    let mut equiper = Action::new(&nom("essai:ec130"), "machine.equiper");
    equiper.version = 2;
    let o = ordre(&s, Canal::Joueur, 1, vec![equiper, secours("essai:ec130")]);
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
}

/// Témoin fautif : une contribution qui écrit pendant la préparation est démasquée par le même contrôle.
#[test]
fn le_controle_detecte_une_ecriture_pendant_la_preparation() {
    let mut s = session(1);
    let m = Machine {
        fuite: Some(Default::default()),
        ..Machine::new(false)
    };
    s.inscrire(nom("essai:ec130"), Box::new(m)).unwrap();
    let avant = s.releve_complet();
    refuse(s.soumettre(ordre(&s, Canal::Tars, 1, vec![secours("essai:ec130")])));
    assert_eq!(avant.premier_ecart(&s.releve_complet()), Some("fuite"));
}

#[test]
fn chaque_refus_dit_sa_raison_et_laisse_l_etat_intact() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    s.pas(Duree::secondes(1));
    s.accorder(auteur(Canal::Crew), [Permission::Temps]);
    let cible = nom("essai:m");
    let c = |x, u| consigne("essai:m", x, u);
    let mut vieille = c(1.0, Unite::Metre);
    vieille.version = 7;
    let bornes = Refus::HorsBornes {
        argument: "altitude",
        min: -100.0,
        max: 5000.0,
    };
    let cas: Vec<(Vec<Action>, Refus)> = vec![
        (vec![], Refus::OrdreVide),
        (
            vec![consigne("essai:absent", 1.0, Unite::Metre)],
            Refus::CibleInconnue("essai:absent".into()),
        ),
        (
            vec![Action::new(&cible, "machine.voler")],
            Refus::ActionInconnue("machine.voler".into()),
        ),
        (
            vec![vieille],
            Refus::VersionInconnue {
                action: "machine.consigne".into(),
                connue: 1,
            },
        ),
        (
            vec![Action::new(&cible, "machine.consigne")],
            Refus::ArgumentManquant("altitude"),
        ),
        (
            vec![c(1.0, Unite::Metre).avec("cap", Valeur::Booleen(true))],
            Refus::ArgumentInconnu("cap".into()),
        ),
        (
            vec![Action::new(&cible, "machine.consigne").avec("altitude", Valeur::Texte("haut".into()))],
            Refus::GenreIncorrect("altitude"),
        ),
        (
            vec![c(1.0, Unite::Degre)],
            Refus::DimensionIncorrecte {
                argument: "altitude",
                attendue: Dimension::Longueur,
            },
        ),
        (vec![c(5000.1, Unite::Metre)], bornes.clone()),
        (vec![c(-100.1, Unite::Metre)], bornes.clone()),
        // 5 000 dans l'unité d'un autre pilote : 5 000 pieds passent, 5 000 milles non.
        (vec![c(5000.0, Unite::MilleMarin)], bornes.clone()),
        (vec![c(f64::NAN, Unite::Metre)], bornes.clone()),
        (vec![c(f64::INFINITY, Unite::Metre)], bornes),
        (
            vec![regime(8.001)],
            Refus::HorsBornes {
                argument: "facteur",
                min: 0.001,
                max: 8.0,
            },
        ),
        (
            vec![regime(0.0)],
            Refus::HorsBornes {
                argument: "facteur",
                min: 0.001,
                max: 1e6,
            },
        ),
        (
            vec![regime(1.00005)],
            Refus::impossible("temps.regime_non_representable"),
        ),
        (
            vec![changer_date(date(1969, 7, 20))],
            Refus::impossible("date.avant_1972"),
        ),
        (
            vec![changer_date(date(2026, 1, 1)).avec("ordres_differes", Valeur::Texte("garder".into()))],
            Refus::ChoixInconnu {
                argument: "ordres_differes",
                choix: &["annuler"],
            },
        ),
        // Une première action valide ne survit pas au refus de la seconde.
        (
            vec![pause(true), c(9e9, Unite::Metre)],
            Refus::HorsBornes {
                argument: "altitude",
                min: -100.0,
                max: 5000.0,
            },
        ),
        (
            vec![changer_date(date(2030, 1, 1)), regime(100.0)],
            Refus::HorsBornes {
                argument: "facteur",
                min: 0.001,
                max: 8.0,
            },
        ),
    ];
    let avant = s.releve_complet();
    for (n, (actions, attendu)) in cas.into_iter().enumerate() {
        let obtenu = refuse(s.soumettre(ordre(&s, Canal::Joueur, n as u64, actions)));
        assert_eq!(obtenu, attendu);
        assert_eq!(avant.premier_ecart(&s.releve_complet()), None, "{attendu:?}");
    }
    // Mêmes contrôles pour chaque canal, droits compris.
    let o = ordre(&s, Canal::Crew, 1, vec![c(1.0, Unite::Metre)]);
    assert_eq!(refuse(s.soumettre(o)), Refus::PermissionAbsente);
    let mut o = ordre(&s, Canal::Joueur, 100, vec![pause(true)]);
    o.id.auteur.nom = nom("essai:inconnu");
    assert_eq!(refuse(s.soumettre(o)), Refus::PermissionAbsente);
    let mut o = ordre(&s, Canal::Joueur, 101, vec![pause(true)]);
    o.session = IdSession(2);
    assert_eq!(refuse(s.soumettre(o)), Refus::MauvaiseSession);
    assert_eq!(avant.premier_ecart(&s.releve_complet()), None);
    // Aux bornes exactes, l'ordre passe.
    for (n, x) in [(200, -100.0), (201, 5000.0)] {
        let o = ordre(&s, Canal::Joueur, n, vec![c(x, Unite::Metre)]);
        assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
    }
    let o = ordre(&s, Canal::Joueur, 202, vec![regime(8.0)]);
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
}

#[test]
fn les_unites_de_l_auteur_sont_converties() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    let mut t = s.copier(IdSession(2));
    s.soumettre(ordre(
        &s,
        Canal::Joueur,
        1,
        vec![consigne("essai:m", 1000.0, Unite::Pied)],
    ));
    t.soumettre(ordre(
        &t,
        Canal::Joueur,
        1,
        vec![consigne("essai:m", 304.8, Unite::Metre)],
    ));
    assert_eq!(s.empreinte(), t.empreinte());
}

#[test]
fn repeter_un_ordre_ne_repete_pas_son_effet() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    let o = ordre(&s, Canal::Tars, 7, vec![secours("essai:m")]);
    let premiere = s.soumettre(o.clone());
    s.pas(Duree::secondes(5));
    let (avant, journal) = (s.releve_complet(), s.journal().suivant());
    assert_eq!(s.soumettre(o.clone()), premiere);
    assert_eq!(
        (avant.premier_ecart(&s.releve_complet()), s.journal().suivant()),
        (None, journal)
    );
    // Même numéro, autre contenu : ni l'ancien résultat ni le nouvel effet.
    let autre = ordre(&s, Canal::Tars, 7, vec![pause(true)]);
    assert_eq!(refuse(s.soumettre(autre)), Refus::IdentifiantReutilise);
    // Un refus répété reste ce refus, même si la situation a changé entre-temps.
    let trop_haut = ordre(&s, Canal::Tars, 8, vec![regime(50.0)]);
    let r = s.soumettre(trop_haut.clone());
    s.retirer(&nom("essai:m")).unwrap();
    assert_eq!(s.soumettre(trop_haut), r);
}

#[test]
fn un_resultat_oublie_n_est_jamais_rejoue() {
    let mut s = session(1);
    let premier = ordre(&s, Canal::Joueur, 0, vec![pause(true)]);
    let differe = a(ordre(&s, Canal::Joueur, 1, vec![pause(true)]), sim(1e6));
    s.soumettre(premier.clone());
    s.soumettre(differe.clone());
    for n in 2..=600 {
        s.soumettre(ordre(&s, Canal::Joueur, n, vec![pause(false)]));
    }
    assert_eq!(refuse(s.soumettre(premier)), Refus::OrdreOublie);
    assert!(!s.en_pause());
    // Un ordre encore en attente n'est pas oublié.
    assert_eq!(s.soumettre(differe), Issue::Differe { a: sim(1e6) });
    assert_eq!(s.ordres_en_attente(), 1);
    // La mémoire d'un auteur n'efface pas celle d'un autre.
    let o = ordre(&s, Canal::Crew, 0, vec![pause(true)]);
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
}

#[test]
fn la_coupure_revoque_tout_ce_que_les_automates_avaient_prevu() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    s.soumettre(ordre(
        &s,
        Canal::Tars,
        1,
        vec![consigne("essai:m", 100.0, Unite::Metre)],
    ));
    let futur = a(
        ordre(
            &s,
            Canal::Automatisation,
            1,
            vec![consigne("essai:m", 200.0, Unite::Metre)],
        ),
        sim(10.0),
    );
    let id = futur.id.clone();
    s.soumettre(futur.clone());
    // Une suite préparée avant la coupure, qui arrive après.
    let en_route = ordre(&s, Canal::Tars, 2, vec![consigne("essai:m", 300.0, Unite::Metre)]);
    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![pause(true)]));

    // Acceptée même en pause.
    assert!(matches!(
        s.soumettre(ordre(&s, Canal::Joueur, 2, vec![couper()])),
        Issue::Accepte { .. }
    ));
    assert_eq!((s.ordres_en_attente(), s.sort(&id)), (0, Some(&Issue::Annule)));
    assert_eq!(refuse(s.soumettre(en_route)), Refus::AutoriteRevoquee);
    assert_eq!(s.soumettre(futur), Issue::Annule);
    // Un automate qui tait sa génération n'est pas cru.
    let mut muet = ordre(&s, Canal::Tars, 3, vec![pause(false)]);
    muet.attendu.autorite = None;
    assert_eq!(refuse(s.soumettre(muet)), Refus::AutoriteRevoquee);

    // L'aide est coupée : la machine ne poursuit plus la consigne.
    let mut r = kerr_mesures::releve::Releve::default();
    s.decrire(&mut r);
    assert!(r.0.contains(&("aide".into(), vec![0])));
    // Une nouvelle demande, faite après la coupure, est recevable.
    let o = ordre(&s, Canal::Tars, 4, vec![consigne("essai:m", 50.0, Unite::Metre)]);
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
}

#[test]
fn les_droits_sont_relus_a_l_echeance() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    let o = a(
        ordre(&s, Canal::Crew, 1, vec![consigne("essai:m", 1.0, Unite::Metre)]),
        sim(1.0),
    );
    let id = o.id.clone();
    s.soumettre(o);
    s.accorder(auteur(Canal::Crew), []);
    s.pas(Duree::secondes(2));
    assert_eq!(s.sort(&id), Some(&Issue::Refuse(Refus::PermissionAbsente)));
}

#[test]
fn ordres_differes() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    s.pas(Duree::secondes(1));
    let c = |x| vec![consigne("essai:m", x, Unite::Metre)];
    assert_eq!(
        refuse(s.soumettre(a(ordre(&s, Canal::Joueur, 1, c(1.0)), sim(0.5)))),
        Refus::InstantPasse
    );
    // Une faute de forme est dite tout de suite, pas à l'échéance.
    assert!(matches!(
        s.soumettre(a(ordre(&s, Canal::Joueur, 2, c(9e9)), sim(2.0))),
        Issue::Refuse(_)
    ));
    let mut o = a(ordre(&s, Canal::Joueur, 3, c(1.0)), sim(2.0));
    o.expire = Some(sim(1.5));
    assert_eq!(refuse(s.soumettre(o)), Refus::Expire);
    let mut o = ordre(&s, Canal::Joueur, 4, c(1.0));
    o.expire = Some(sim(0.9));
    assert_eq!(refuse(s.soumettre(o)), Refus::Expire);
    let mut o = ordre(&s, Canal::Joueur, 5, c(1.0));
    o.expire = Some(sim(1.0));
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));

    // Engagés à l'instant exact, hors grille, dans l'ordre de réception.
    let t = sim(1.501);
    let (o1, o2) = (
        a(ordre(&s, Canal::Joueur, 6, c(10.0)), t),
        a(ordre(&s, Canal::Crew, 1, c(20.0)), t),
    );
    let (i1, i2) = (o1.id.clone(), o2.id.clone());
    assert_eq!(s.soumettre(o1), Issue::Differe { a: t });
    s.soumettre(o2);
    let annule = a(ordre(&s, Canal::Joueur, 7, c(30.0)), t);
    let i3 = annule.id.clone();
    s.soumettre(annule);
    assert!(s.annuler(&i3) && !s.annuler(&i3) && !s.annuler(&i1.clone().tap(|i| i.numero = 99)));
    s.pas(Duree::secondes(1));
    assert_eq!(s.sort(&i1), Some(&Issue::Accepte { a: t }));
    assert_eq!(s.sort(&i2), Some(&Issue::Accepte { a: t }));
    assert_eq!(s.sort(&i3), Some(&Issue::Annule));
    let mut r = kerr_mesures::releve::Releve::default();
    s.decrire(&mut r);
    assert!(r.0.contains(&("consigne".into(), 20f64.to_bits().to_le_bytes().to_vec())));
    assert_eq!(s.instant(), sim(2.0));
}

trait Tap: Sized {
    fn tap(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}
impl<T> Tap for T {}

/// Les cas limites entre « maintenant », « plus tard » et « trop tard ».
#[test]
fn bornes_des_instants() {
    let mut s = session(1);
    s.pas(Duree::secondes(2));
    // Un ordre daté de l'instant présent s'engage tout de suite.
    let o = a(ordre(&s, Canal::Joueur, 1, vec![pause(true)]), sim(2.0));
    assert_eq!(s.soumettre(o), Issue::Accepte { a: sim(2.0) });
    assert!(s.en_pause());
    // Sans génération déclarée, un humain est cru.
    let mut o = ordre(&s, Canal::Joueur, 2, vec![pause(false)]);
    o.attendu = Attendu::default();
    assert_eq!(s.soumettre(o), Issue::Accepte { a: sim(2.0) });
    // Une expiration égale à l'échéance laisse passer l'ordre.
    let mut o = a(ordre(&s, Canal::Joueur, 3, vec![pause(true)]), sim(3.0));
    o.expire = Some(sim(3.0));
    let id = o.id.clone();
    assert_eq!(s.soumettre(o), Issue::Differe { a: sim(3.0) });
    s.pas(Duree::secondes(5));
    assert_eq!(s.sort(&id), Some(&Issue::Accepte { a: sim(3.0) }));
}

#[test]
fn la_file_des_differes_est_bornee_sans_bloquer_la_securite() {
    let mut s = session(1);
    for n in 0..256 {
        assert!(matches!(
            s.soumettre(a(ordre(&s, Canal::Tars, n, vec![pause(true)]), sim(9.0))),
            Issue::Differe { .. }
        ));
    }
    let r = refuse(s.soumettre(a(ordre(&s, Canal::Tars, 256, vec![pause(true)]), sim(9.0))));
    assert_eq!(
        (r.clone(), r.nature()),
        (Refus::FilePleine, NatureRefus::EnAttente)
    );
    assert!(matches!(
        s.soumettre(ordre(&s, Canal::Joueur, 1, vec![couper()])),
        Issue::Accepte { .. }
    ));
    assert_eq!(s.ordres_en_attente(), 0);
}

#[test]
fn changer_de_date_avec_des_manoeuvres_prevues_demande_un_choix() {
    let mut s = session(1);
    s.pas(Duree::secondes(3));
    let futur = a(ordre(&s, Canal::Joueur, 1, vec![pause(true)]), sim(50.0));
    let prepare_avant = ordre(&s, Canal::Joueur, 9, vec![pause(true)]);
    s.soumettre(futur);
    let r = refuse(s.soumettre(ordre(&s, Canal::Joueur, 2, vec![changer_date(date(2067, 1, 1))])));
    assert_eq!(r, Refus::choix("date.ordres_differes", vec!["annuler"]));
    let choix = changer_date(date(2067, 1, 1)).avec("ordres_differes", Valeur::Texte("annuler".into()));
    let numero = s.journal().suivant();
    assert!(matches!(
        s.soumettre(ordre(&s, Canal::Joueur, 3, vec![choix])),
        Issue::Accepte { .. }
    ));
    assert_eq!((s.ordres_en_attente(), s.date()), (0, tt(date(2067, 1, 1))));
    // Le temps accepté ne saute pas, seule la date du scénario change.
    assert_eq!(s.instant(), sim(3.0));
    let effets: Vec<_> = s
        .journal()
        .depuis(numero)
        .unwrap()
        .map(|e| e.nature.clone())
        .collect();
    assert!(effets.contains(&Nature::Effet {
        entite: cible_session(),
        code: "date.utc_extrapolee"
    }));
    // Un ordre préparé pour l'ancien monde arrive trop tard.
    assert_eq!(refuse(s.soumettre(prepare_avant)), Refus::GenerationPerimee);
}

#[test]
fn entites() {
    let mut s = session(1);
    let m = || Box::new(Machine::new(false));
    assert_eq!(
        s.inscrire(cible_session(), m()).err(),
        Some(ErreurEntite::DejaPresente)
    );
    s.inscrire(nom("essai:m"), m()).unwrap();
    assert_eq!(
        s.inscrire(nom("essai:m"), m()).err(),
        Some(ErreurEntite::DejaPresente)
    );
    let g = s.generation_monde();
    let o = a(
        ordre(&s, Canal::Joueur, 1, vec![consigne("essai:m", 1.0, Unite::Metre)]),
        sim(5.0),
    );
    let autre = a(ordre(&s, Canal::Joueur, 2, vec![pause(true)]), sim(5.0));
    let id = o.id.clone();
    s.soumettre(o);
    s.soumettre(autre);
    s.retirer(&nom("essai:m")).unwrap();
    // Seul l'ordre qui visait l'entité retirée tombe.
    assert_eq!((s.sort(&id), s.ordres_en_attente()), (Some(&Issue::Annule), 1));
    assert!(s.generation_monde() > g);
    assert_eq!(s.retirer(&nom("essai:m")).err(), Some(ErreurEntite::Absente));
    assert!(s.catalogue(&nom("essai:m")).is_none() && s.catalogue(&cible_session()).is_some());
}
