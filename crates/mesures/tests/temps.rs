//! Échelles de temps comparées à SPICE (JPL).

use kerr_mesures::temps::*;
use proptest::prelude::*;

const TABLE: &str = include_str!("../../../oracles/temps.tsv");

fn lire(texte: &str) -> DateUtc {
    let n = |a: usize, b: usize| texte[a..b].parse::<u32>().unwrap();
    let d = DateUtc::new(
        n(0, 4) as i32,
        n(5, 7) as u8,
        n(8, 10) as u8,
        n(11, 13) as u8,
        n(14, 16) as u8,
        n(17, 19) as u8,
    )
    .unwrap();
    match texte.get(20..23) {
        Some(ms) => d.avec_fraction(ms.parse::<u32>().unwrap() * 705_600).unwrap(),
        None => d,
    }
}

#[test]
fn conforme_a_spice() {
    let mut n = 0;
    for l in TABLE.lines().filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = l.split('\t').collect();
        let v = |i: usize| c[i].parse::<f64>().unwrap();
        let (tai, _) = lire(c[0]).vers_tai().unwrap();
        // SPICE rend des réels de 64 bits : au mieux 1 µs près de 2150.
        assert!(
            (tai.depuis_origine().en_secondes() - v(1)).abs() < 2e-6,
            "TAI {l}"
        );
        assert!(
            (tai.vers_tt().depuis_origine().en_secondes() - v(2)).abs() < 2e-6,
            "TT {l}"
        );
        assert!(
            (tai.vers_tt().vers_tdb().depuis_origine().en_secondes() - v(3)).abs() < 2e-6,
            "TDB {l}"
        );
        assert_eq!(tai.vers_tt().vers_tai(), tai);
        n += 1;
    }
    assert!(n > 150);
}

#[test]
fn seconde_intercalaire() {
    let avant = DateUtc::new(2016, 12, 31, 23, 59, 59).unwrap();
    let pendant = DateUtc::new(2016, 12, 31, 23, 59, 60).unwrap();
    let apres = DateUtc::new(2017, 1, 1, 0, 0, 0).unwrap();
    let t = |d: DateUtc| d.vers_tai().unwrap().0;
    assert_eq!(t(pendant) - t(avant), Duree::secondes(1));
    assert_eq!(t(apres) - t(pendant), Duree::secondes(1));
    assert_eq!(DateUtc::depuis_tai(t(pendant)).unwrap().0, pendant);
    // Une seconde 60 un jour ordinaire n'existe pas.
    assert_eq!(DateUtc::new(2016, 12, 30, 23, 59, 60), Err(ErreurDate::Invalide));
    assert_eq!(DateUtc::new(2016, 12, 31, 22, 59, 60), Err(ErreurDate::Invalide));
    assert_eq!(DateUtc::new(2016, 12, 31, 23, 58, 60), Err(ErreurDate::Invalide));
}

#[test]
fn calendrier() {
    for (a, m, j) in [
        (2026, 2, 29),
        (2100, 2, 29),
        (2026, 4, 31),
        (2026, 13, 1),
        (2026, 0, 1),
        (2026, 1, 0),
        (2026, 1, 32),
    ] {
        assert_eq!(
            DateUtc::new(a, m, j, 0, 0, 0),
            Err(ErreurDate::Invalide),
            "{a}-{m}-{j}"
        );
    }
    assert!(DateUtc::new(2000, 2, 29, 23, 59, 59).is_ok());
    assert_eq!(DateUtc::new(2026, 1, 1, 24, 0, 0), Err(ErreurDate::Invalide));
    assert_eq!(DateUtc::new(2026, 1, 1, 0, 60, 0), Err(ErreurDate::Invalide));
    assert_eq!(DateUtc::new(10_000, 1, 1, 0, 0, 0), Err(ErreurDate::Invalide));
    let d = DateUtc::new(2026, 12, 30, 1, 2, 3)
        .unwrap()
        .avec_fraction(352_800_000)
        .unwrap();
    assert_eq!(d.to_string(), "2026-12-30T01:02:03.500Z");
    assert_eq!(d.avec_fraction(705_600_000), Err(ErreurDate::Invalide));
}

#[test]
fn domaine_et_qualite_d_utc() {
    let q = |a, m, j| DateUtc::new(a, m, j, 0, 0, 0).unwrap().vers_tai().map(|r| r.1);
    // Apollo 11 : la date civile existe, le décalage exact n'est pas défini par cette table.
    assert_eq!(q(1969, 7, 20), Err(ErreurDate::AvantUtcModerne));
    assert_eq!(q(1971, 12, 31), Err(ErreurDate::AvantUtcModerne));
    assert_eq!(q(1972, 1, 1), Ok(QualiteUtc::Etablie));
    assert_eq!(q(2027, 6, 30), Ok(QualiteUtc::Etablie));
    assert_eq!(q(2027, 7, 1), Ok(QualiteUtc::Extrapolee));
    assert_eq!(q(2067, 1, 1), Ok(QualiteUtc::Extrapolee));
    let (premier, _) = DateUtc::new(1972, 1, 1, 0, 0, 0).unwrap().vers_tai().unwrap();
    assert_eq!(
        DateUtc::depuis_tai(premier + Duree::flicks(-1)),
        Err(ErreurDate::AvantUtcModerne)
    );
    assert_eq!(
        DateUtc::depuis_tai(Instant::new(Duree::flicks(i128::MAX / 2))),
        Err(ErreurDate::Invalide)
    );
    assert_eq!(
        DateUtc::depuis_tai(Instant::new(Duree::secondes(399_000_000_000))),
        Err(ErreurDate::Invalide)
    );
}

#[test]
fn les_champs_d_une_date_la_reconstruisent() {
    let d = DateUtc::new(2031, 2, 3, 4, 5, 6)
        .unwrap()
        .avec_fraction(789)
        .unwrap();
    assert_eq!(d.champs(), ([2031, 2, 3, 4, 5, 6], 789));
}

/// Une année qui déborderait 32 bits et retomberait en 2100 est refusée avant tout calcul.
#[test]
fn une_date_hors_calendrier_ne_deborde_pas() {
    let s = ((1i64 << 32) as f64 * 365.2425 * 86_400.0) as i64 + 100 * 31_556_952;
    assert_eq!(
        DateUtc::depuis_tai(Instant::new(Duree::secondes(s))),
        Err(ErreurDate::Invalide)
    );
}

#[test]
fn les_cadences_usuelles_sont_exactes() {
    for hz in [
        24, 25, 30, 48, 50, 60, 72, 90, 100, 120, 144, 240, 44_100, 48_000, 96_000,
    ] {
        let pas = Duree::fraction(1, hz).unwrap_or_else(|| panic!("{hz} Hz"));
        assert_eq!(pas.en_flicks() * i128::from(hz), FLICKS_PAR_SECONDE);
    }
    assert_eq!(Duree::fraction(1, 11), None);
    assert_eq!(Duree::fraction(1, 0), None);
    assert_eq!(Duree::depuis_secondes(f64::NAN), None);
    assert_eq!(Duree::depuis_secondes(1e18), None);
    assert_eq!(
        Duree::depuis_secondes(-1.5),
        Some(-Duree::fraction(3, 2).unwrap())
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..Default::default() })]

    #[test]
    fn aller_retour_utc(flicks in 0i128..(8000i128 * 31_556_952 * FLICKS_PAR_SECONDE)) {
        // Depuis 1972, y compris au milieu des secondes intercalaires.
        let debut = DateUtc::new(1972, 1, 1, 0, 0, 0).unwrap().vers_tai().unwrap().0;
        let t = debut + Duree::flicks(flicks);
        if let Ok((d, _)) = DateUtc::depuis_tai(t) {
            prop_assert_eq!(d.vers_tai().unwrap().0, t);
        } else {
            prop_assert!(flicks > 7990i128 * 31_556_952 * FLICKS_PAR_SECONDE);
        }
    }

    #[test]
    fn chaque_seconde_a_une_date_unique(s in -5i64..5, i in 0usize..27) {
        // Autour des 27 sauts : la date avance strictement avec le temps atomique.
        let sauts = [(1972,7),(1973,1),(1974,1),(1975,1),(1976,1),(1977,1),(1978,1),(1979,1),(1980,1),(1981,7),(1982,7),(1983,7),(1985,7),(1988,1),(1990,1),(1991,1),(1992,7),(1993,7),(1994,7),(1996,1),(1997,7),(1999,1),(2006,1),(2009,1),(2012,7),(2015,7),(2017,1)];
        let t = DateUtc::new(sauts[i].0, sauts[i].1, 1, 0, 0, 0).unwrap().vers_tai().unwrap().0 + Duree::secondes(s);
        let a = DateUtc::depuis_tai(t).unwrap().0;
        let b = DateUtc::depuis_tai(t + Duree::secondes(1)).unwrap().0;
        prop_assert!(a < b);
        prop_assert_eq!(b.vers_tai().unwrap().0 - a.vers_tai().unwrap().0, Duree::secondes(1));
    }
}
