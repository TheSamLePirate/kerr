//! Ce qui se passe à l'intérieur d'un pas : axes tenus, événements exacts, lecture entre entités.

mod commun;
use commun::*;
use kerr_mesures::releve::Releve;
use kerr_mesures::temps::Duree;
use kerr_session::*;

fn chute(id: u64, z: f64) -> Session {
    let mut s = session(id);
    s.inscrire(nom("essai:b"), Box::new(Balle::new(z))).unwrap();
    s
}
fn effets(s: &Session, code: &str) -> Vec<f64> {
    let vise = |e: &&Evenement| matches!(&e.nature, Nature::Effet { code: c, .. } if *c == code);
    s.journal()
        .depuis(0)
        .unwrap()
        .filter(vise)
        .map(|e| e.instant.depuis_origine().en_secondes())
        .collect()
}
fn lachees(s: &Session) -> Vec<(Canal, f64)> {
    s.journal()
        .depuis(0)
        .unwrap()
        .filter_map(|e| match &e.nature {
            Nature::AxeLache { auteur, .. } => Some((auteur.canal, e.instant.depuis_origine().en_secondes())),
            _ => None,
        })
        .collect()
}
/// Vitesse après une seconde de chute depuis très haut : elle mesure la poussée appliquée.
fn vitesse(s: &Session) -> f64 {
    s.publier().mobiles[&nom("essai:b")][0].vitesse.v.z
}

#[test]
fn une_tenue_est_validee_comme_un_ordre() {
    let mut s = chute(1, 1e6);
    let avant = s.releve_complet();
    let t = |s: &Session, v| tenue(s, Canal::Joueur, "essai:b", Some(v));
    let bornes = Err(Refus::HorsBornes {
        argument: "poussee",
        min: -1.0,
        max: 1.0,
    });
    for v in [1.001, -1.001, f64::NAN, f64::INFINITY] {
        assert_eq!(s.tenir(t(&s, v)), bornes);
    }
    assert_eq!(
        s.tenir(Tenue {
            axe: "cap".into(),
            ..t(&s, 0.0)
        }),
        Err(Refus::AxeInconnu("cap".into()))
    );
    assert_eq!(
        s.tenir(Tenue {
            cible: nom("essai:x"),
            ..t(&s, 0.0)
        }),
        Err(Refus::CibleInconnue("essai:x".into()))
    );
    assert_eq!(
        s.tenir(Tenue {
            session: IdSession(9),
            ..t(&s, 0.0)
        }),
        Err(Refus::MauvaiseSession)
    );
    let mut inconnu = t(&s, 0.0);
    inconnu.auteur.nom = nom("essai:inconnu");
    assert_eq!(s.tenir(inconnu), Err(Refus::PermissionAbsente));
    let muet = Tenue {
        autorite: None,
        ..tenue(&s, Canal::Tars, "essai:b", Some(0.5))
    };
    assert_eq!(s.tenir(muet), Err(Refus::AutoriteRevoquee));
    assert_eq!(avant.premier_ecart(&s.releve_complet()), None);
    // Bornes exactes admises. Le joueur n'a pas à déclarer de génération.
    assert_eq!(
        s.tenir(Tenue {
            autorite: None,
            ..t(&s, 1.0)
        }),
        Ok(())
    );
    assert_eq!(s.tenir(t(&s, -1.0)), Ok(()));
}

#[test]
fn le_joueur_prime_puis_l_equipage_puis_l_automate() {
    let mut s = chute(1, 1e6);
    let mesurer = |s: &mut Session| {
        let v = vitesse(s);
        s.pas(Duree::fraction(1, 2).unwrap());
        ((vitesse(s) - v) * 2.0 - PESANTEUR) / 5.0
    };
    let poser = |s: &mut Session, c, v| s.tenir(tenue(s, c, "essai:b", v)).unwrap();
    let proche = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} au lieu de {b}");
    proche(mesurer(&mut s), 0.0);
    // L'arrivée tardive d'un automate ne prend pas la main, celle du joueur la prend aussitôt.
    poser(&mut s, Canal::Joueur, Some(-0.4));
    poser(&mut s, Canal::Tars, Some(0.8));
    proche(mesurer(&mut s), -0.4);
    poser(&mut s, Canal::Joueur, None);
    proche(mesurer(&mut s), 0.8);
    poser(&mut s, Canal::Tars, Some(0.8));
    poser(&mut s, Canal::Crew, Some(0.3));
    proche(mesurer(&mut s), 0.3);
    // À priorité égale, la dernière tenue.
    poser(&mut s, Canal::Crew, None);
    poser(&mut s, Canal::Tars, Some(0.8));
    poser(&mut s, Canal::Automatisation, Some(0.1));
    proche(mesurer(&mut s), 0.1);
}

#[test]
fn un_axe_non_renouvele_revient_au_neutre() {
    let mut s = chute(1, 1e6);
    let mut depart = s.copier(IdSession(2));
    let debut = s.journal().suivant();
    for _ in 0..3 {
        // Renouvelée toutes les demi-secondes : une seule entrée au journal.
        s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(1.0))).unwrap();
        s.pas(Duree::fraction(1, 2).unwrap());
    }
    let tenues = |s: &Session| {
        s.journal()
            .depuis(debut)
            .unwrap()
            .filter(|e| matches!(e.nature, Nature::AxeTenu { .. }))
            .count()
    };
    assert_eq!((tenues(&s), lachees(&s)), (1, vec![]));
    s.pas(Duree::secondes(2));
    // Dernier renouvellement à 1 s, valable une seconde.
    assert_eq!(lachees(&s), vec![(Canal::Joueur, 2.0)]);
    let attendu = 2.0 * (PESANTEUR + 5.0) + 1.5 * PESANTEUR;
    assert!((vitesse(&s) - attendu).abs() < 1e-9);
    // La relecture retrouve l'expiration sans connaître les renouvellements.
    let e: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
    depart.rejouer(&e, s.instant()).unwrap();
    assert_eq!(depart.empreinte(), s.empreinte());
}

/// Une prise fait partie de l'état accepté. Son échéance non, mais un refus doit la laisser intacte.
#[test]
fn les_prises_figurent_au_releve() {
    let etat = |v: Option<f64>| {
        let mut s = chute(1, 1e6);
        s.pas(Duree::fraction(1, 2).unwrap());
        s.tenir(tenue(&s, Canal::Joueur, "essai:b", v)).unwrap();
        s
    };
    let releve = |s: &Session| {
        let mut r = Releve::default();
        s.decrire(&mut r);
        r
    };
    let (a, b) = (etat(Some(0.0)), etat(Some(-0.0)));
    // Poussée nulle : même physique, mais l'axe est tenu autrement.
    assert_eq!(releve(&a).premier_ecart(&releve(&b)), Some("axe.valeur"));
    assert_eq!(releve(&etat(None)).premier_ecart(&releve(&a)), Some("axe"));
    let mut c = etat(Some(0.0));
    let avant = c.releve_complet();
    c.tenir(tenue(&c, Canal::Joueur, "essai:b", Some(0.0))).unwrap();
    assert_eq!(avant.premier_ecart(&c.releve_complet()), None);
    c.pas(Duree::fraction(1, 50).unwrap());
    let avant = c.releve_complet();
    c.tenir(tenue(&c, Canal::Joueur, "essai:b", Some(0.0))).unwrap();
    assert_eq!(avant.premier_ecart(&c.releve_complet()), Some("axe.echeance"));
}

/// Une relecture n'expire rien d'elle-même : seul le journal dit quand un axe a été lâché.
#[test]
fn une_relecture_garde_un_axe_renouvele() {
    let mut s = chute(1, 1e6);
    s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(1.0))).unwrap();
    // Copiée avec une échéance proche, puis renouvelée dans la partie d'origine seulement.
    let mut r = s.copier(IdSession(2));
    let debut = s.journal().suivant();
    for _ in 0..6 {
        s.pas(Duree::fraction(1, 2).unwrap());
        s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(1.0))).unwrap();
    }
    let e: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
    r.rejouer(&e, s.instant()).unwrap();
    assert_eq!(r.empreinte(), s.empreinte());
}

/// Une entité sans événement ni axe ne laisse aucune trace au journal pendant ses pas.
#[test]
fn une_entite_silencieuse_ne_dit_rien() {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    let debut = s.journal().suivant();
    s.avancer(Duree::secondes(1));
    assert_eq!(s.journal().suivant(), debut);
}

#[test]
fn ce_qui_retire_une_prise() {
    let prises = |s: &mut Session| {
        for c in [Canal::Joueur, Canal::Crew, Canal::Tars, Canal::Automatisation] {
            s.tenir(tenue(s, c, "essai:b", Some(0.5))).unwrap();
        }
    };
    let canaux = |s: &Session| lachees(s).into_iter().map(|l| l.0).collect::<Vec<_>>();
    // La coupure retire les automates, jamais une main humaine.
    let mut s = chute(1, 1e6);
    prises(&mut s);
    let en_route = tenue(&s, Canal::Tars, "essai:b", Some(0.9));
    s.soumettre(ordre(&s, Canal::Joueur, 1, vec![couper()]));
    assert_eq!(canaux(&s), vec![Canal::Tars, Canal::Automatisation]);
    assert_eq!(s.tenir(en_route), Err(Refus::AutoriteRevoquee));
    // Un droit repris lâche l'axe du seul auteur visé.
    let mut s = chute(1, 1e6);
    prises(&mut s);
    s.accorder(auteur(Canal::Crew), [Permission::Temps]);
    assert_eq!(canaux(&s), vec![Canal::Crew]);
    s.accorder(auteur(Canal::Joueur), [Permission::Pilotage]);
    assert_eq!(canaux(&s), vec![Canal::Crew]);
    // Lâcher reste possible sans droit ni génération à jour.
    let mut s = chute(1, 1e6);
    prises(&mut s);
    s.tenir(Tenue {
        autorite: None,
        ..tenue(&s, Canal::Tars, "essai:b", None)
    })
    .unwrap();
    assert_eq!(canaux(&s), vec![Canal::Tars]);
    // Le retrait de l'entité emporte les siennes, pas celles d'une autre.
    let mut s = chute(1, 1e6);
    s.inscrire(nom("essai:c"), Box::new(Balle::new(1e6))).unwrap();
    s.tenir(tenue(&s, Canal::Joueur, "essai:c", Some(0.5))).unwrap();
    prises(&mut s);
    s.retirer(&nom("essai:b")).unwrap();
    assert_eq!(lachees(&s).len(), 4);
}

/// Chute libre de 5 m : contact à √(2·5/10) = 1 s, entre deux pas de grille décalés par la poussée.
#[test]
fn le_contact_tombe_a_son_instant_exact() {
    let mut s = chute(1, 3.7);
    // Un second mobile, intégré pas à pas, est coupé au même instant.
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    let t = (2.0 * 3.7 / 10.0f64).sqrt();
    s.pas(Duree::depuis_secondes(t + 0.001).unwrap());
    let contacts = effets(&s, "balle.contact");
    assert_eq!(contacts.len(), 1);
    assert!((contacts[0] - t).abs() < 2e-9, "{} au lieu de {t}", contacts[0]);
    // Rebond à moitié vitesse, une milliseconde plus tard.
    let v = 10.0 * t / 2.0;
    assert!((hauteur(&s, "essai:b") - v * 0.001).abs() < 1e-5);
}

#[test]
fn les_contacts_ne_dependent_pas_de_la_cadence() {
    let vols: Vec<_> = [30, 60, 144, 7]
        .into_iter()
        .map(|hz| {
            let mut s = chute(1, 3.7);
            s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
            let mut depart = s.copier(IdSession(2));
            let debut = s.journal().suivant();
            for _ in 0..hz * 4 {
                s.avancer(Duree::fraction(1, hz).unwrap());
            }
            s.pas(sim(5.0) - s.instant());
            let e: Vec<_> = s.journal().depuis(debut).unwrap().cloned().collect();
            depart.rejouer(&e, s.instant()).unwrap();
            assert_eq!(depart.empreinte(), s.empreinte());
            (
                effets(&s, "balle.contact"),
                effets(&s, "balle.posee"),
                s.empreinte(),
            )
        })
        .collect();
    assert_eq!((vols[0].0.len(), vols[0].1.len()), (5, 1));
    assert!(vols.iter().all(|v| *v == vols[0]), "{vols:?}");
}

/// Témoins fautifs : un événement annoncé dans le passé, à l'instant présent ou au-delà du pas.
#[test]
fn un_evenement_hors_du_pas_est_signale_et_ignore() {
    for defaut in [-1, 0, i128::from(i32::MAX)] {
        let mut s = session(1);
        s.inscrire(
            nom("essai:b"),
            Box::new(Balle {
                defaut: Some(defaut),
                ..Balle::new(1e6)
            }),
        )
        .unwrap();
        let cr = s.pas(Duree::fraction(1, 50).unwrap());
        assert_eq!((cr.arret, cr.sous_pas), (Arret::Termine, 1));
        let fautes = |e: &&Evenement| e.nature == Nature::EvenementHorsPas(nom("essai:b"));
        assert_eq!(s.journal().depuis(0).unwrap().filter(fautes).count(), 1);
        assert!(effets(&s, "balle.contact").is_empty());
    }
}

/// Témoin fautif : des événements sans fin n'immobilisent pas le jeu, le retard est déclaré.
#[test]
fn une_rafale_d_evenements_est_bornee() {
    let mut s = session(1);
    s.inscrire(
        nom("essai:b"),
        Box::new(Balle {
            defaut: Some(1),
            ..Balle::new(1e6)
        }),
    )
    .unwrap();
    let cr = s.avancer(Duree::fraction(1, 50).unwrap());
    assert_eq!(
        (cr.arret, cr.sous_pas, cr.acceptee),
        (Arret::Plafond, 2_000, Duree::flicks(2_000))
    );
}

/// Deux mobiles qui se lisent voient le même instant : leurs noms, donc leur ordre d'avance, n'y changent rien.
#[test]
fn les_lectures_ne_dependent_pas_de_l_ordre() {
    let vu = |lecteur: &str, cible: &str| {
        let mut s = session(1);
        s.inscrire(nom(cible), Box::new(Balle::new(1000.0))).unwrap();
        s.inscrire(
            nom(lecteur),
            Box::new(Balle {
                suit: vec![nom(cible)],
                ..Balle::new(500.0)
            }),
        )
        .unwrap();
        s.pas(Duree::fraction(3, 50).unwrap());
        let mut r = Releve::default();
        s.decrire(&mut r);
        let vus: Vec<_> =
            r.0.iter()
                .filter(|c| c.0 == "vu")
                .map(|c| f64::from_bits(u64::from_le_bytes(c.1.clone().try_into().unwrap())))
                .collect();
        vus.into_iter().find(|v| *v != 0.0).unwrap()
    };
    let (a, b) = (vu("essai:a", "essai:z"), vu("essai:z", "essai:a"));
    // Début du troisième pas : 0,04 s de chute.
    assert_eq!(a, b);
    assert!((a - (1000.0 - 5.0 * 0.04 * 0.04)).abs() < 1e-9, "{a}");

    let mut s = session(1);
    s.inscrire(
        nom("essai:a"),
        Box::new(Balle {
            suit: vec![nom("essai:absent")],
            ..Balle::new(5.0)
        }),
    )
    .unwrap();
    s.pas(Duree::fraction(1, 50).unwrap());
    let mut r = Releve::default();
    s.decrire(&mut r);
    assert!(r.0.contains(&("vu".into(), (-1f64).to_bits().to_le_bytes().to_vec())));
}
