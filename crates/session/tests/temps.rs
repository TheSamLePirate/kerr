//! Contrat du temps : cadences, pause, gel, pas explicite, retard, relecture, isolation.

mod commun;
use commun::*;
use kerr_mesures::temps::Duree;
use kerr_mesures::unite::Unite;
use kerr_session::*;

fn avec_machine(id: u64) -> Session {
    let mut s = session(id);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    s
}

/// Ordres prévus : consigne hors grille, accélération, ralenti, puis coupure.
fn prevoir(s: &mut Session) {
    let plan = [
        (0.7003, consigne("essai:m", 12.0, Unite::Metre)),
        (2.0, regime(4.0)),
        (6.31, regime(0.25)),
        (6.5, couper()),
    ];
    for (n, (t, action)) in plan.into_iter().enumerate() {
        let o = a(ordre(s, Canal::Joueur, n as u64, vec![action]), sim(t));
        assert!(matches!(s.soumettre(o), Issue::Differe { .. }));
    }
}

/// La même partie affichée à des cadences différentes, dont une irrégulière avec un à-coup.
#[test]
fn la_cadence_d_affichage_ne_change_pas_le_vol() {
    let cadences: [&[i64]; 5] = [&[60], &[144], &[30], &[24, 60, 4, 240, 100], &[1]];
    let etats: Vec<_> = cadences
        .iter()
        .map(|c| {
            let mut s = avec_machine(1);
            prevoir(&mut s);
            for hz in c.iter().cycle() {
                s.avancer(Duree::fraction(1, *hz).unwrap());
                if s.instant() >= sim(6.5) {
                    break;
                }
            }
            // Au-delà de l'ordre commun, chaque hôte s'arrête sur un pas différent : on aligne l'instant.
            s.pas(sim(9.0) - s.instant());
            (s.instant(), s.empreinte())
        })
        .collect();
    assert!(etats.iter().all(|e| *e == etats[0]), "{etats:?}");
}

/// Témoin fautif : sans la grille, un pas égal à l'image donnerait un autre vol. Le test ci-dessus le verrait.
#[test]
fn un_pas_lie_a_l_image_serait_detecte() {
    let vol = |hz: i64| {
        let mut s = avec_machine(1);
        s.soumettre(ordre(
            &s,
            Canal::Joueur,
            1,
            vec![consigne("essai:m", 12.0, Unite::Metre)],
        ));
        for _ in 0..hz {
            s.pas(Duree::fraction(1, hz).unwrap());
        }
        (s.instant(), s.empreinte())
    };
    let (a, b) = (vol(144), vol(240));
    assert_eq!(a.0, b.0);
    assert_ne!(a.1, b.1);
}

#[test]
fn l_accumulateur_ne_perd_ni_n_invente_de_temps() {
    let mut s = avec_machine(1);
    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![regime(0.333)]));
    for _ in 0..7_001 {
        s.avancer(Duree::flicks(1_000_003));
    }
    // 7 001 × 1 000 003 × 0,333 flicks, au pas de grille inférieur.
    let du = 7_001i128 * 1_000_003 * 333 / 1000;
    let pas = Duree::fraction(1, 120).unwrap().en_flicks();
    assert_eq!(s.instant().depuis_origine().en_flicks(), du / pas * pas);
}

#[test]
fn pause_gel_et_pas_explicite() {
    let mut s = avec_machine(1);
    let image = Duree::fraction(1, 60).unwrap();
    assert_eq!(s.avancer(image).arret, Arret::Termine);
    let e = s.empreinte();
    let cr = s.avancer(-image);
    assert_eq!((cr.arret, s.empreinte()), (Arret::DureeInvalide, e));

    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![pause(true)]));
    let t = s.instant();
    assert_eq!(
        (s.avancer(image).arret, s.pas(image).arret, s.instant()),
        (Arret::Pause, Arret::Pause, t)
    );
    // Les commandes restent reçues pendant la pause.
    s.soumettre(ordre(&s, Canal::Joueur, 2, vec![pause(false)]));
    assert_eq!(s.avancer(image).acceptee, image);

    s.geler(true);
    assert_eq!(s.avancer(image).arret, Arret::Gel);
    let cr = s.pas(Duree::fraction(1, 50).unwrap());
    assert_eq!(
        (cr.demandee, cr.acceptee, cr.arret),
        (cr.demandee, cr.demandee, Arret::Termine)
    );
    assert_eq!(cr.sous_pas, 3);
    assert_eq!(s.pas(-image).arret, Arret::DureeInvalide);
    assert_eq!(s.pas(Duree::ZERO).sous_pas, 0);
    s.geler(false);
    assert!(s.avancer(image).acceptee > Duree::ZERO);
}

#[test]
fn une_pause_differee_arrete_le_temps_a_l_instant_dit() {
    let mut s = avec_machine(1);
    s.soumettre(a(ordre(&s, Canal::Joueur, 1, vec![pause(true)]), sim(0.503)));
    let cr = s.avancer(Duree::secondes(5));
    assert_eq!((cr.arret, s.instant()), (Arret::Pause, sim(0.503)));
    assert_eq!(cr.abandonnee, Duree::ZERO);
    // À la reprise, les secondes passées en pause ne sont pas rattrapées.
    s.soumettre(ordre(&s, Canal::Joueur, 2, vec![pause(false)]));
    assert_eq!(s.avancer(Duree::ZERO).acceptee, Duree::ZERO);
}

#[test]
fn un_retard_est_declare_jamais_rattrape_par_un_saut() {
    let mut s = avec_machine(1);
    let cr = s.avancer(Duree::secondes(60));
    assert_eq!((cr.arret, cr.sous_pas), (Arret::Plafond, 2_000));
    assert_eq!(cr.acceptee + cr.abandonnee, Duree::secondes(60));
    assert_eq!(cr.acceptee, s.instant() - sim(0.0));
    let dernier = s
        .journal()
        .depuis(s.journal().suivant() - 1)
        .unwrap()
        .next()
        .unwrap()
        .nature
        .clone();
    assert_eq!(dernier, Nature::RetardAbandonne(cr.abandonnee));
    assert_eq!(s.avancer(Duree::ZERO).acceptee, Duree::ZERO);
}

#[test]
fn le_regime_effectif_suit_la_famille_la_plus_exigeante() {
    let mut s = session(1);
    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![regime(1000.0)]));
    assert_eq!(s.avancer(Duree::secondes(1)).acceptee, Duree::secondes(1000));
    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
    let cr = s.avancer(Duree::secondes(1));
    assert_eq!(
        (cr.regime.en_milliemes(), cr.acceptee),
        (8_000, Duree::secondes(8))
    );
    // La demande du joueur est conservée : elle reprend effet au départ de la machine.
    s.retirer(&nom("essai:m")).unwrap();
    assert_eq!(s.regime_effectif().en_milliemes(), 1_000_000);
}

#[test]
fn regimes_representables() {
    assert_eq!(
        (Regime::milliemes(0), Regime::milliemes(1_000_000_001)),
        (None, None)
    );
    assert_eq!(Regime::milliemes(1_000_000_000), Some(Regime::MAX));
    assert_eq!(Regime::depuis_facteur(0.1), Regime::milliemes(100));
    assert_eq!(Regime::depuis_facteur(1e6), Some(Regime::MAX));
    for x in [0.0, -1.0, 0.0004, 0.10004, 1e6 + 1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(Regime::depuis_facteur(x), None, "{x}");
    }
}

fn partie(s: &mut Session) {
    prevoir(s);
    // Un ordre refusé à l'échéance découpe quand même un pas : la relecture doit le retrouver.
    let mut o = a(
        ordre(s, Canal::Crew, 1, vec![consigne("essai:m", 5.0, Unite::Metre)]),
        sim(1.2345),
    );
    o.attendu.monde = None;
    s.soumettre(o);
    s.accorder(auteur(Canal::Crew), []);
    for i in 0..200 {
        s.avancer(Duree::fraction(1, 60).unwrap());
        if i == 50 {
            s.soumettre(ordre(s, Canal::Joueur, 100, vec![pause(true)]));
        }
        if i == 60 {
            s.soumettre(ordre(
                s,
                Canal::Joueur,
                101,
                vec![pause(false), secours("essai:m")],
            ));
            s.pas(Duree::fraction(1, 1000).unwrap());
        }
    }
}

#[test]
fn une_partie_se_rejoue_au_bit_pres() {
    let mut s = avec_machine(1);
    let depart = s.copier(IdSession(2));
    let debut = s.journal().suivant();
    partie(&mut s);
    let evenements: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
    let mut r = depart.copier(IdSession(3));
    r.rejouer(&evenements, s.instant()).unwrap();
    let (mut a, mut b) = (
        kerr_mesures::releve::Releve::default(),
        kerr_mesures::releve::Releve::default(),
    );
    s.decrire(&mut a);
    r.decrire(&mut b);
    assert_eq!(a.premier_ecart(&b), None);

    // Témoin fautif : un seul ordre en moins, et l'écart est vu et nommé.
    let ampute: Vec<_> = evenements
        .iter()
        .filter(|e| !(matches!(e.nature, Nature::OrdreAccepte(_)) && e.instant == sim(0.7003)))
        .cloned()
        .collect();
    assert_eq!(ampute.len(), evenements.len() - 1);
    let mut r = depart.copier(IdSession(4));
    r.rejouer(&ampute, s.instant()).unwrap();
    assert_ne!(r.empreinte(), s.empreinte());

    // Un départ différent est signalé au premier ordre qui ne passe plus.
    let mut vide = session(5);
    let ecart = vide.rejouer(&evenements, s.instant()).unwrap_err();
    assert_eq!(ecart.refus, Refus::GenerationPerimee);
}

/// Un droit accordé puis repris en cours de partie : la relecture accepte ce qui l'a été, au même moment.
#[test]
fn la_relecture_suit_les_droits() {
    let mut s = avec_machine(1);
    s.accorder(auteur(Canal::Crew), []);
    let mut r = s.copier(IdSession(2));
    let debut = s.journal().suivant();
    s.pas(Duree::secondes(1));
    s.accorder(auteur(Canal::Crew), [Permission::Pilotage]);
    let o = ordre(&s, Canal::Crew, 1, vec![consigne("essai:m", 5.0, Unite::Metre)]);
    assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
    s.accorder(auteur(Canal::Crew), []);
    s.pas(Duree::secondes(1));
    let e: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
    r.rejouer(&e, s.instant()).unwrap();
    assert_eq!(r.releve_complet(), s.releve_complet());
}

#[test]
fn rejouer_une_modification_d_entites_est_refuse_clairement() {
    let mut s = avec_machine(1);
    let mut r = s.copier(IdSession(2));
    let debut = s.journal().suivant();
    s.retirer(&nom("essai:m")).unwrap();
    let e: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
    assert_eq!(
        r.rejouer(&e, sim(1.0)).unwrap_err().refus,
        Refus::impossible("relecture.entites_modifiees")
    );
}

/// Chaque grandeur de la session qui influence la suite apparaît au relevé : la relecture s'y fie.
#[test]
fn le_releve_couvre_l_horloge_et_les_generations() {
    let releve = |s: &Session| {
        let mut r = kerr_mesures::releve::Releve::default();
        s.decrire(&mut r);
        r
    };
    let temoin = releve(&session(1));
    let champ = |f: &dyn Fn(&mut Session)| {
        let mut s = session(1);
        f(&mut s);
        temoin.premier_ecart(&releve(&s)).map(str::to_owned)
    };
    let donner = |action: Action| {
        move |s: &mut Session| {
            let o = ordre(s, Canal::Joueur, 1, vec![action.clone()]);
            assert!(matches!(s.soumettre(o), Issue::Accepte { .. }));
        }
    };
    assert_eq!(champ(&|_| ()), None);
    assert_eq!(
        champ(&donner(changer_date(date(2030, 1, 1)))).unwrap(),
        "horloge.epoque"
    );
    assert_eq!(
        champ(&|s| assert_eq!(s.pas(Duree::secondes(1)).arret, Arret::Termine)).unwrap(),
        "horloge.accepte"
    );
    assert_eq!(champ(&donner(pause(true))).unwrap(), "horloge.pause");
    // Le gel appartient au laboratoire, pas à la partie.
    assert_eq!(champ(&|s| s.geler(true)), None);
    assert_eq!(champ(&donner(regime(2.0))).unwrap(), "horloge.regime");
    assert_eq!(champ(&donner(couper())).unwrap(), "autorite");
    assert_eq!(
        champ(&|s| s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap()).unwrap(),
        "monde"
    );
}

/// Deux sessions entrelacées dans le même processus, l'une agitée, l'autre témoin.
#[test]
fn deux_sessions_ne_se_contaminent_pas() {
    let mut seule = avec_machine(1);
    partie(&mut seule);

    let (mut a, mut b) = (avec_machine(1), avec_machine(2));
    prevoir(&mut b);
    let e_b = b.empreinte();
    partie(&mut a);
    assert_eq!((a.empreinte(), b.empreinte()), (seule.empreinte(), e_b));
    assert!(a.journal().depuis(0).unwrap().all(|e| e.session == IdSession(1)));
    assert!(b.journal().depuis(0).unwrap().all(|e| e.session == IdSession(2)));
    // Un ordre de A présenté à B : refusé, B intacte.
    let avant = b.releve_complet();
    let o = ordre(&a, Canal::Joueur, 900, vec![pause(true)]);
    assert_eq!(b.soumettre(o), Issue::Refuse(Refus::MauvaiseSession));
    assert_eq!(avant.premier_ecart(&b.releve_complet()), None);
    // Fermer l'une ne touche pas l'autre.
    drop(a);
    b.pas(Duree::secondes(8));
    assert_eq!(b.instant(), sim(8.0));
}

/// Témoin fautif : un compteur partagé entre deux sessions est vu depuis celle qui n'a rien fait.
#[test]
fn un_etat_partage_entre_sessions_est_detecte() {
    let partage: std::sync::Arc<std::sync::atomic::AtomicU64> = Default::default();
    let mut s: Vec<_> = (1..=2)
        .map(|i| {
            let mut s = session(i);
            let m = Machine {
                fuite: Some(partage.clone()),
                ..Machine::new(true)
            };
            s.inscrire(nom("essai:m"), Box::new(m)).unwrap();
            s
        })
        .collect();
    let avant = s[1].empreinte();
    let o = ordre(&s[0], Canal::Joueur, 1, vec![secours("essai:m")]);
    s[0].soumettre(o);
    assert_ne!(avant, s[1].empreinte());
}

#[test]
fn un_lecteur_en_retard_apprend_sa_lacune() {
    let mut s = session(1);
    for n in 0..5_000 {
        s.soumettre(ordre(&s, Canal::Joueur, n, vec![pause(false)]));
    }
    let premier = s.journal().suivant() - 4096;
    assert_eq!(
        s.journal().depuis(0).err(),
        Some(Lacune {
            premier_disponible: premier
        })
    );
    assert_eq!(
        s.journal().depuis(premier - 1).err(),
        Some(Lacune {
            premier_disponible: premier
        })
    );
    let numeros: Vec<_> = s.journal().depuis(premier).unwrap().map(|e| e.numero).collect();
    assert!(numeros.iter().copied().eq(premier..premier + 4096));
    assert_eq!(s.journal().depuis(premier + 4090).unwrap().count(), 6);
    assert_eq!(s.journal().depuis(s.journal().suivant()).unwrap().count(), 0);
}

#[test]
fn un_instantane_reste_ce_qu_il_etait() {
    let mut s = avec_machine(1);
    let vue = s.publier();
    s.pas(Duree::secondes(1));
    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![changer_date(date(2030, 1, 1))]));
    let nouvelle = s.publier();
    assert_eq!((vue.instant, vue.date), (sim(0.0), tt(date(2026, 12, 30))));
    assert_eq!(
        (nouvelle.instant, nouvelle.date),
        (sim(1.0), tt(date(2030, 1, 1)))
    );
    assert!(nouvelle.monde > vue.monde);
}
