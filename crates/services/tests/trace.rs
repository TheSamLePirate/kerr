use kerr_mesures::temps::{Duree, Instant, Monotone};
use kerr_services::trace::*;

fn t(ms: i64) -> Instant<Monotone> {
    Instant::new(Duree::fraction(ms, 1000).unwrap())
}

#[test]
fn du_geste_a_l_image() {
    let mut x = Traces::new(8);
    x.recevoir("a", t(0));
    x.recevoir("b", t(1));
    x.engager(&"a", 10, t(4));
    x.engager(&"b", 11, t(5));
    // Un instantané pris avant l'engagement ne montre rien : il porte les événements jusqu'à 9.
    x.presenter(10, t(16));
    assert_eq!((x.en_cours(), x.parcours().count()), (2, 0));
    x.presenter(11, t(33));
    let p: Vec<_> = x.parcours().copied().collect();
    assert_eq!(
        p,
        [Parcours {
            cle: "a",
            recu: t(0),
            engage: t(4),
            presente: t(33)
        }]
    );
    // Une répétition ne rajeunit ni la réception ni l'engagement.
    x.recevoir("b", t(40));
    x.engager(&"b", 99, t(41));
    x.presenter(12, t(50));
    assert_eq!(x.parcours().last().unwrap().recu, t(1));
    // Un ordre jamais engagé n'est jamais « présenté », un refus sort du suivi.
    x.recevoir("c", t(60));
    x.presenter(u64::MAX, t(70));
    assert_eq!(x.en_cours(), 1);
    x.abandonner(&"c");
    assert_eq!((x.en_cours(), x.perdues()), (0, 0));
}

#[test]
fn les_latences_ne_cachent_pas_le_pire() {
    let mut x = Traces::new(1000);
    assert_eq!(x.latences(), None);
    for i in 0..100 {
        x.recevoir(i, t(0));
        x.engager(&i, 0, t(0));
        x.presenter(1, t(if i == 99 { 500 } else { i64::from(i) + 1 }));
    }
    let d = |ms| t(ms) - t(0);
    let attendu = Latences {
        nombre: 100,
        mediane: d(50),
        p95: d(95),
        p99: d(99),
        max: d(500),
    };
    assert_eq!(x.latences(), Some(attendu));
}

#[test]
fn les_tampons_sont_bornes_et_le_disent() {
    let mut x = Traces::new(3);
    for i in 0..5 {
        x.recevoir(9 - i, t(0));
    }
    // Les plus anciennes sortent, quelle que soit leur clé.
    assert_eq!((x.en_cours(), x.perdues()), (3, 2));
    for i in [7, 6, 5] {
        x.engager(&i, 0, t(1));
    }
    x.presenter(1, t(2));
    assert_eq!(x.parcours().count(), 3);
    x.recevoir(1, t(3));
    x.engager(&1, 1, t(3));
    x.presenter(2, t(4));
    assert_eq!((x.parcours().count(), x.parcours().last().unwrap().cle), (3, 1));
}
