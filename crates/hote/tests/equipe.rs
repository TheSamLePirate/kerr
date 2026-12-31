//! Fils réels, pannes injectées. Les essais attendent des conditions, jamais une durée fixe.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use kerr_hote::equipe::*;
use kerr_hote::horloge::Horloge;
use kerr_mesures::identite::Generation;
use kerr_mesures::temps::{Duree, Instant};
use kerr_services::travaux::{Classe, Reglages, Ticket};

const G: Generation = Generation(1);
const REGLAGES: Reglages = Reglages {
    ouvriers: 4,
    en_cours_max: [3, 3, 2],
    attente_max: [64, 64, 64],
    vieillissement: Duree::secondes(1),
};

fn equipe<R: Send + 'static>(pannes: Option<Pannes>) -> Equipe<R> {
    Equipe::new(REGLAGES, 1024, Horloge::demarrer(), pannes).unwrap()
}
/// Lit jusqu'à `n` résultats. Échoue après dix secondes au lieu de bloquer la suite.
fn attendre<R: Send + 'static>(e: &Equipe<R>, n: usize) -> Vec<(Ticket, Resultat<R>)> {
    let h = Horloge::demarrer();
    let mut recus = Vec::new();
    while recus.len() < n {
        recus.extend(e.recevoir());
        assert!(
            h.maintenant() < Instant::new(Duree::secondes(10)),
            "{} résultats sur {n}",
            recus.len()
        );
        std::thread::yield_now();
    }
    recus
}
fn urgent<R: Send + 'static>(e: &Equipe<R>, f: impl FnOnce(&Jeton) -> R + Send + 'static) -> Option<Ticket> {
    e.proposer(Classe::Urgent, Instant::ORIGINE, G, f)
}

#[test]
fn chaque_tache_rend_un_resultat_et_un_seul() {
    let e = equipe(None);
    let mut attendus: Vec<_> = (0..60)
        .map(|i| (urgent(&e, move |_| i * i).unwrap(), i * i))
        .collect();
    let mut recus: Vec<_> = attendre(&e, 60)
        .into_iter()
        .map(|(t, r)| match r {
            Resultat::Fini(n) => (t, n),
            autre => panic!("{autre:?}"),
        })
        .collect();
    recus.sort();
    attendus.sort();
    assert_eq!(recus, attendus);
    assert_eq!(e.mesures(Classe::Urgent).faits, 60);
    assert_eq!(
        e.fermer(),
        Bilan {
            fils: 4,
            abandonnees: 0
        }
    );
}

/// Une tâche sur trois panique : elle rend une erreur, les autres aboutissent, les quatre fils servent toujours.
#[test]
fn une_panique_reste_dans_sa_tache() {
    let n = Arc::new(AtomicUsize::new(0));
    let compteur = Arc::clone(&n);
    let e = equipe(Some(Arc::new(move |_| {
        if compteur.fetch_add(1, Ordering::Relaxed).is_multiple_of(3) {
            Panne::Panique
        } else {
            Panne::Aucune
        }
    })));
    for i in 0..30 {
        urgent(&e, move |_| i).unwrap();
    }
    let recus = attendre(&e, 30);
    let echecs = recus
        .iter()
        .filter(|r| r.1 == Resultat::Echec("panne injectée".into()))
        .count();
    assert_eq!((echecs, recus.len()), (10, 30));
    // Une vraie panique, avec message formaté.
    let e = equipe::<()>(None);
    urgent(&e, |_| panic!("tuile {}", 7)).unwrap();
    assert_eq!(attendre(&e, 1)[0].1, Resultat::Echec("tuile 7".into()));
}

/// La réponse de la scène précédente arrive après le chargement de la suivante : elle est périmée.
#[test]
fn une_reponse_tardive_ne_touche_pas_la_nouvelle_scene() {
    let e = equipe(None);
    let (partie, parti) = mpsc::channel();
    let (libere, attend) = mpsc::channel::<()>();
    let ancien = urgent(&e, move |j| {
        partie.send(()).unwrap();
        attend.recv().unwrap();
        // La tâche peut elle-même voir qu'elle ne sert plus.
        assert!(j.est_annule());
        "ancienne scène"
    })
    .unwrap();
    parti.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(e.annuler_avant(G.suivante()), 0);
    let neuf = e
        .proposer(Classe::Urgent, Instant::ORIGINE, G.suivante(), |j| {
            assert!(!j.est_annule());
            "nouvelle scène"
        })
        .unwrap();
    assert_eq!(attendre(&e, 1), [(neuf, Resultat::Fini("nouvelle scène"))]);
    libere.send(()).unwrap();
    assert_eq!(attendre(&e, 1), [(ancien, Resultat::Perime)]);
}

/// La tâche finit, la scène change, et seulement ensuite on lit : le résultat ne sert plus.
#[test]
fn un_resultat_pas_encore_lu_perime_aussi() {
    let e = equipe(None);
    let t = urgent(&e, |_| "ancienne scène").unwrap();
    while e.mesures(Classe::Urgent).faits == 0 {
        std::thread::yield_now();
    }
    e.annuler_avant(G.suivante());
    assert_eq!(attendre(&e, 1), [(t, Resultat::Perime)]);
}

/// Un lecteur qui ne lit plus arrête les fils au lieu de remplir la mémoire, et tout repart quand il revient.
#[test]
fn les_resultats_non_lus_sont_bornes() {
    let h = Horloge::demarrer();
    let e = Equipe::new(REGLAGES, 5, h, None).unwrap();
    for i in 0..40 {
        urgent(&e, move |_| i).unwrap();
    }
    while e.mesures(Classe::Urgent).faits < 5 {
        std::thread::yield_now();
    }
    std::thread::sleep(Duration::from_millis(20));
    assert_eq!(e.mesures(Classe::Urgent).faits, 5);
    assert_eq!(attendre(&e, 40).len(), 40);
    assert!(Equipe::<()>::new(REGLAGES, 0, h, None).is_err());
}

#[test]
fn une_file_pleine_est_dite() {
    let e = equipe(Some(Arc::new(|_| Panne::Retard(Duration::from_millis(1)))));
    let acceptes = (0..500).filter(|_| urgent(&e, |_| ()).is_some()).count();
    let m = e.mesures(Classe::Urgent);
    assert_eq!(acceptes + m.refuses as usize, 500);
    assert_eq!(attendre(&e, acceptes).len(), acceptes);
}

/// Cent scènes ouvertes et fermées en plein travail : aucun fil ni aucune tâche ne reste.
#[test]
fn cent_fermetures_sans_orphelin() {
    let vivantes = Arc::new(());
    for i in 0..100 {
        let e = equipe(None);
        let mut acceptees = 0;
        for _ in 0..20 {
            let temoin = Arc::clone(&vivantes);
            acceptees += usize::from(
                urgent(&e, move |j| {
                    while !j.est_annule() {
                        std::thread::yield_now();
                    }
                    drop(temoin);
                })
                .is_some(),
            );
        }
        assert_eq!(acceptees, 20);
        if i % 2 == 0 {
            let b = e.fermer();
            assert_eq!(b.fils, 4);
            // Trois places urgentes au plus : le reste n'avait pas commencé.
            assert!((17..=20).contains(&b.abandonnees), "{b:?}");
        } else {
            drop(e);
        }
        assert_eq!(Arc::strong_count(&vivantes), 1, "une tâche survit à la scène {i}");
    }
}

/// Chaque travail se fait une fois et une seule, le dernier avant le retour. Une panique revient à l'appelant.
#[test]
fn ensemble_fait_tout_une_fois() {
    use std::sync::atomic::{AtomicU32, Ordering};
    ensemble(&[]);
    let faits: Vec<AtomicU32> = (0..100).map(|_| AtomicU32::new(0)).collect();
    let travaux: Vec<_> = faits
        .iter()
        .map(|f| {
            || {
                f.fetch_add(1, Ordering::Relaxed);
            }
        })
        .collect();
    let travaux: Vec<&(dyn Fn() + Sync)> = travaux.iter().map(|t| t as _).collect();
    ensemble(&travaux);
    assert!(faits.iter().all(|f| f.load(Ordering::Relaxed) == 1));
    let panique = std::panic::catch_unwind(|| ensemble(&[&|| (), &|| panic!("voulue"), &|| ()]));
    assert!(panique.is_err());
}
