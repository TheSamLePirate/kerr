use kerr_mesures::identite::Generation;
use kerr_services::externe::*;

const G: Generation = Generation(3);

#[test]
fn une_reponse_perdue_bloque_le_renvoi_et_garde_la_reserve() {
    let mut o = Operations::new(100, 8);
    let id = o.preparer("météo de Nice", 60, G).unwrap();
    assert_eq!((o.reserve(), o.disponible()), (60, 40));
    o.envoyer(id).unwrap();
    o.perdre_reponse(id).unwrap();
    assert_eq!(
        o.preparer("météo de Nice", 10, G),
        Err(RefusOperation::EnCours(id))
    );
    assert_eq!((o.etat(id), o.reserve()), (Some(Etat::Inconnue), 60));
    // Réconciliation : le fournisseur dit qu'elle avait échoué, pour un coût partiel.
    assert_eq!(o.conclure(id, false, 5, G), Ok(Suite::Appliquer));
    assert_eq!((o.depense(), o.reserve(), o.disponible()), (5, 0, 95));
    // Un échec connu peut être retenté, un succès ne se répète pas.
    let id2 = o.preparer("météo de Nice", 10, G).unwrap();
    o.envoyer(id2).unwrap();
    o.conclure(id2, true, 10, G).unwrap();
    assert_eq!(
        o.preparer("météo de Nice", 10, G),
        Err(RefusOperation::DejaReussie(id2))
    );
}

/// DG-1092 : deux appels simultanés ne dépassent pas le crédit, même s'ils coûtent chacun leur maximum.
#[test]
fn les_reservations_simultanees_tiennent_dans_le_budget() {
    let mut o = Operations::new(100, 8);
    let a = o.preparer("a", 70, G).unwrap();
    assert_eq!(
        o.preparer("b", 31, G),
        Err(RefusOperation::Budget { disponible: 30 })
    );
    let b = o.preparer("b", 30, G).unwrap();
    for (id, c) in [(a, 70), (b, 30)] {
        o.envoyer(id).unwrap();
        o.conclure(id, true, c, G).unwrap();
    }
    assert_eq!((o.depense(), o.disponible()), (100, 0));
    assert_eq!(
        o.preparer("c", 1, G),
        Err(RefusOperation::Budget { disponible: 0 })
    );
    // Un fournisseur qui facture plus que prévu ne fait pas déborder le calcul.
    let mut o = Operations::new(10, 8);
    let a = o.preparer("a", 1, G).unwrap();
    o.envoyer(a).unwrap();
    o.conclure(a, true, u64::MAX, G).unwrap();
    assert_eq!(o.disponible(), 0);
}

#[test]
fn annuler_apres_l_envoi_garde_le_cout() {
    let mut o = Operations::new(100, 8);
    let a = o.preparer("a", 10, G).unwrap();
    o.annuler(a).unwrap();
    assert_eq!((o.etat(a), o.reserve(), o.depense()), (Some(Etat::Annulee), 0, 0));
    let b = o.preparer("a", 10, G).unwrap();
    o.envoyer(b).unwrap();
    o.annuler(b).unwrap();
    assert_eq!((o.etat(b), o.reserve()), (Some(Etat::Envoyee), 10));
    assert_eq!((o.conclure(b, true, 8, G), o.depense()), (Ok(Suite::Ignorer), 8));
    // Coupure du joueur entre l'envoi et la réponse : la génération a changé.
    let c = o.preparer("c", 10, G).unwrap();
    o.envoyer(c).unwrap();
    assert_eq!(o.conclure(c, true, 1, G.suivante()), Ok(Suite::Ignorer));
}

#[test]
fn les_operations_ouvertes_et_la_memoire_sont_bornees() {
    let mut o = Operations::new(u64::MAX, 2);
    let a = o.preparer("a", 0, G).unwrap();
    o.preparer("b", 0, G).unwrap();
    assert_eq!(o.preparer("c", 0, G), Err(RefusOperation::TropOuvertes));
    o.envoyer(a).unwrap();
    o.conclure(a, true, 0, G).unwrap();
    for i in 0..300 {
        let id = o.preparer(&format!("n{i}"), 0, G).unwrap();
        o.envoyer(id).unwrap();
        o.conclure(id, true, 0, G).unwrap();
    }
    // La plus ancienne est oubliée, l'ouverte jamais.
    assert_eq!((o.etat(a), o.envoyer(a)), (None, Err(RefusOperation::Inconnue)));
    assert!(matches!(o.preparer("b", 0, G), Err(RefusOperation::EnCours(_))));
    assert!(matches!(
        o.preparer("n299", 0, G),
        Err(RefusOperation::DejaReussie(_))
    ));
    assert!(o.preparer("n0", 0, G).is_ok());
}

/// Toutes les suites de six gestes parmi six sur une même demande (46 656), confrontées à un modèle écrit à part.
#[test]
fn toutes_les_suites_respectent_la_machine() {
    for suite in 0..6usize.pow(6) {
        let (mut o, mut reste) = (Operations::new(10, 4), suite);
        let mut id = None;
        // Modèle : l'état attendu de la dernière opération, sa révocation, la dépense.
        let (mut etat, mut revoquee, mut depense) = (None, false, 0);
        for _ in 0..6 {
            let g = reste % 6;
            reste /= 6;
            if g == 0 {
                let r = o.preparer("x", 4, G);
                let libre = matches!(etat, None | Some(Etat::Annulee | Etat::Echouee));
                assert_eq!(r.is_ok(), libre && depense + 4 <= 10);
                if let Ok(i) = r {
                    (id, etat, revoquee) = (Some(i), Some(Etat::Preparee), false);
                }
                continue;
            }
            let Some(i) = id else { continue };
            use Etat::*;
            let e = etat.unwrap();
            let partie = matches!(e, Envoyee | Inconnue);
            let (r, attendu) = match g {
                1 => (o.envoyer(i).map(|()| None), (e == Preparee).then_some(Envoyee)),
                2 => (
                    o.perdre_reponse(i).map(|()| None),
                    (e == Envoyee).then_some(Inconnue),
                ),
                3 => (
                    o.annuler(i).map(|()| None),
                    if e == Preparee {
                        Some(Annulee)
                    } else {
                        partie.then_some(e)
                    },
                ),
                4 => (o.conclure(i, true, 3, G).map(Some), partie.then_some(Reussie)),
                _ => (o.conclure(i, false, 3, G).map(Some), partie.then_some(Echouee)),
            };
            match attendu {
                None => assert_eq!(r, Err(RefusOperation::Transition(e))),
                Some(n) => {
                    let suite = r.unwrap();
                    if g >= 4 {
                        depense += 3;
                        assert_eq!(
                            suite,
                            Some(if revoquee {
                                Suite::Ignorer
                            } else {
                                Suite::Appliquer
                            })
                        );
                    }
                    revoquee |= g == 3 && partie;
                    etat = Some(n);
                }
            }
            assert_eq!(o.etat(i), etat);
            assert_eq!(o.reserve(), if etat.unwrap().est_ouvert() { 4 } else { 0 });
            assert_eq!(o.depense(), depense);
        }
    }
}
