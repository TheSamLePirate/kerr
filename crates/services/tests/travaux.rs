use kerr_mesures::identite::Generation;
use kerr_mesures::temps::{Duree, Instant, Monotone};
use kerr_services::travaux::*;

fn t(ms: i64) -> Instant<Monotone> {
    Instant::new(Duree::fraction(ms, 1000).unwrap())
}
const G: Generation = Generation(1);
const REGLAGES: Reglages = Reglages {
    ouvriers: 3,
    en_cours_max: [2, 2, 1],
    attente_max: [8, 8, 4],
    vieillissement: Duree::secondes(1),
};
fn files() -> Travaux<&'static str> {
    Travaux::new(REGLAGES).unwrap()
}

#[test]
fn ordre_de_service() {
    let mut f = files();
    f.proposer(Classe::Fond, t(0), G, t(0), "fond").unwrap();
    f.proposer(Classe::Echeance, t(900), G, t(0), "loin").unwrap();
    f.proposer(Classe::Echeance, t(100), G, t(0), "proche").unwrap();
    f.proposer(Classe::Urgent, t(0), G, t(5), "sol 1").unwrap();
    f.proposer(Classe::Urgent, t(0), G, t(6), "sol 2").unwrap();
    f.proposer(Classe::Urgent, t(0), G, t(7), "sol 3").unwrap();
    let mut pris = Vec::new();
    let mut tickets = Vec::new();
    while let Some((k, nom)) = f.prendre(t(10)) {
        pris.push(nom);
        tickets.push(k);
    }
    // Deux places pour l'urgence, la troisième va à la plus proche échéance.
    assert_eq!(pris, ["sol 1", "sol 2", "proche"]);
    assert_eq!(f.finir(tickets[2], t(12)), Some(Fin::Utile));
    assert_eq!(f.finir(tickets[2], t(13)), None);
    assert_eq!(f.prendre(t(12)).unwrap().1, "loin");
    f.finir(tickets[0], t(20));
    f.finir(tickets[1], t(20));
    assert_eq!(f.prendre(t(20)).unwrap().1, "sol 3");
    assert_eq!(f.prendre(t(20)).unwrap().1, "fond");
    assert!(f.prendre(t(20)).is_none());
    // Attente et travail comptés à part.
    let m = f.mesures(Classe::Urgent);
    assert_eq!(
        (m.faits, m.attente_max, m.attente_totale),
        (2, t(13) - t(0), t(5 + 4 + 13) - t(0))
    );
    assert_eq!((m.travail_max, m.travail_total), (t(10) - t(0), t(20) - t(0)));
}

/// Des échéances arrivent sans arrêt, plus vite que le service : le fond passe quand même à son tour.
#[test]
fn le_fond_n_est_jamais_affame() {
    let mut f = files();
    f.proposer(Classe::Fond, t(0), G, t(0), "fond").unwrap();
    let mut servi = None;
    for ms in (0..5_000).step_by(10) {
        let _ = f.proposer(Classe::Echeance, t(ms + 50), G, t(ms), "tuile");
        let _ = f.proposer(Classe::Urgent, t(ms), G, t(ms), "sol");
        while let Some((k, nom)) = f.prendre(t(ms)) {
            if nom == "fond" {
                servi = servi.or(Some(ms));
            }
            f.finir(k, t(ms + 5));
            if nom != "sol" {
                break;
            }
        }
    }
    let ms = servi.expect("le travail de fond n'a jamais été servi");
    // Vieilli d'une seconde, plus au pire la file d'échéances déjà plus proches.
    assert!((900..=1_100).contains(&ms), "{ms} ms");
}

#[test]
fn files_bornees_et_generations() {
    let mut f = files();
    for _ in 0..4 {
        f.proposer(Classe::Fond, t(0), G, t(0), "ancien").unwrap();
    }
    assert_eq!(f.proposer(Classe::Fond, t(0), G, t(0), "de trop"), Err("de trop"));
    assert_eq!(f.mesures(Classe::Fond).refuses, 1);
    // Une classe pleine n'empêche pas les autres.
    f.proposer(Classe::Echeance, t(1), G.suivante(), t(0), "neuf")
        .unwrap();
    let (neuf, _) = f.prendre(t(0)).unwrap();
    let (ancien, _) = f.prendre(t(0)).unwrap();
    assert_eq!(f.annuler_avant(G.suivante()), 3);
    assert_eq!(
        (f.en_attente(Classe::Fond), f.mesures(Classe::Fond).annules),
        (0, 3)
    );
    assert_eq!(
        (f.finir(ancien, t(1)), f.finir(neuf, t(1))),
        (Some(Fin::Perime), Some(Fin::Utile))
    );
    assert_eq!(f.annuler_avant(G.suivante()), 0);
}

/// Seules les générations dépassées partent, et le compte est juste quand il en reste.
#[test]
fn une_annulation_partielle_garde_le_reste() {
    let mut f = files();
    for g in [1, 2, 1, 3, 2] {
        f.proposer(Classe::Urgent, t(0), Generation(g), t(0), "x")
            .unwrap();
    }
    assert_eq!(f.en_attente(Classe::Urgent), 5);
    assert_eq!(
        (f.annuler_avant(Generation(2)), f.en_attente(Classe::Urgent)),
        (2, 3)
    );
    assert_eq!(f.mesures(Classe::Urgent).annules, 2);
}

/// Témoins fautifs : des réglages qui permettraient d'affamer une classe sont refusés à la construction.
#[test]
fn reglages_dangereux_refuses() {
    let refuse = |r: Reglages| assert!(Travaux::<()>::new(r).is_none(), "{r:?}");
    refuse(Reglages {
        ouvriers: 2,
        ..REGLAGES
    });
    refuse(Reglages {
        en_cours_max: [0, 2, 1],
        ..REGLAGES
    });
    refuse(Reglages {
        en_cours_max: [2, 2, 0],
        ..REGLAGES
    });
    refuse(Reglages {
        attente_max: [8, 0, 4],
        ..REGLAGES
    });
    refuse(Reglages {
        vieillissement: Duree::secondes(-1),
        ..REGLAGES
    });
    assert!(
        Travaux::<()>::new(Reglages {
            vieillissement: Duree::ZERO,
            ..REGLAGES
        })
        .is_some()
    );
}
