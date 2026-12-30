//! Éphémérides et orientations comparées à SPICE et ERFA (`oracles/astres.py`).

use kerr_mesures::repere::{Matrice3, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Tai, Tdb};
use kerr_mesures::unite::VITESSE_LUMIERE;
use kerr_monde::ephemeride::{Corps, Ephemeride, ErreurEphemeride, aberration};
use kerr_monde::orientation::{QualiteRotation, Rotation, RotationMesuree, rotation_mesuree, terre};
use proptest::prelude::*;

const FICHIER: &[u8] = include_bytes!("../../../contenu/ephemerides/de440-1972-2149.keph");
const ETATS: &str = include_str!("../../../oracles/ephemeride.tsv");
const VUES: &str = include_str!("../../../oracles/vue.tsv");
const TERRE: &str = include_str!("../../../oracles/terre.tsv");
const ORIENTATIONS: &str = include_str!("../../../oracles/orientation.tsv");
const ABERRATIONS: &str = include_str!("../../../oracles/aberration.tsv");

fn table(t: &str) -> impl Iterator<Item = Vec<f64>> + '_ {
    t.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').map(|x| x.parse().unwrap()).collect())
}
fn vec(v: &[f64]) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}
fn matrice(v: &[f64]) -> Matrice3 {
    Matrice3([vec(&v[0..]), vec(&v[3..]), vec(&v[6..])])
}
fn instant<E: kerr_mesures::temps::Echelle>(s: f64) -> Instant<E> {
    Instant::new(Duree::depuis_secondes(s).unwrap())
}
fn ephemeride() -> Ephemeride {
    Ephemeride::lire(FICHIER).unwrap()
}

/// Angle [rad] de la rotation qui sépare deux matrices.
fn angle(a: &Matrice3, b: &Matrice3) -> f64 {
    a.0.iter()
        .zip(b.0)
        .map(|(a, b)| (*a - b).norme())
        .fold(0.0, f64::max)
}

/// Pires écarts en position [m] et en vitesse [m/s], pour les corps voisins puis pour les autres planètes.
fn pires_ecarts(e: &Ephemeride) -> [(f64, f64); 2] {
    let mut pires = [(0f64, 0f64); 2];
    let mut n = 0;
    for l in table(ETATS) {
        let c = Corps(l[0] as i32);
        let s = e.etat(c, instant(l[1])).unwrap();
        let p = &mut pires[usize::from(!matches!(c.0, 3 | 10 | 301 | 399))];
        p.0 = p.0.max((s.position.v - vec(&l[2..])).norme());
        p.1 = p.1.max((s.vitesse.v - vec(&l[5..])).norme());
        n += 1;
    }
    assert!(n > 800);
    pires
}

#[test]
fn positions_et_vitesses_conformes_au_noyau_du_jpl() {
    let [proches, planetes] = pires_ecarts(&ephemeride());
    assert!(proches.0 < 0.3 && proches.1 < 1e-5, "{proches:?}");
    assert!(planetes.0 < 25.0 && planetes.1 < 1e-3, "{planetes:?}");
}

/// Témoin : une Terre placée au barycentre Terre-Lune, l'erreur la plus discrète du modèle, est vue.
#[test]
fn terre_confondue_avec_son_barycentre_est_vue() {
    let e = ephemeride();
    let l = table(ETATS).find(|l| l[0] == 399.0).unwrap();
    let faux = e.etat(Corps(3), instant(l[1])).unwrap();
    assert!((faux.position.v - vec(&l[2..])).norme() > 4e6);
}

#[test]
fn temps_de_trajet_de_la_lumiere() {
    let e = ephemeride();
    let mut sans_trajet = f64::MAX;
    for l in table(VUES) {
        let (corps, depuis, t) = (Corps(l[0] as i32), Corps(l[1] as i32), instant::<Tdb>(l[2]));
        let o = e.etat(depuis, t).unwrap();
        let v = e.vue(corps, o.position, t).unwrap();
        assert!((v.vers.v - vec(&l[3..])).norme() < 0.4);
        assert!(((t - v.depart).en_secondes() - l[6]).abs() < 2e-9);
        let instantane = e.etat(corps, t).unwrap().position - o.position;
        sans_trajet = sans_trajet.min((instantane.v - vec(&l[3..])).norme());
    }
    // Témoin : sans temps de trajet, la vue la plus proche se trompe déjà de plusieurs mètres.
    assert!(sans_trajet > 5.0, "{sans_trajet}");
}

/// L'observateur et le corps avancent ensemble : trajet de la lumière et aberration se compensent.
#[test]
fn un_objet_voisin_reste_ou_il_est() {
    let e = ephemeride();
    let t = instant::<Tdb>(839_818_069.0);
    let terre = e.etat(Corps::TERRE, t).unwrap();
    let ecart = Vec3::new(0.0, 7.0e6, 0.0);
    let v = e
        .vue(Corps::TERRE, Position::new(terre.position.v + ecart), t)
        .unwrap();
    let vu = aberration(v.vers.v.unitaire().unwrap(), terre.vitesse);
    assert!((vu - Vec3::new(0.0, -1.0, 0.0)).norme() < 2e-8);
    // Sans l'aberration, il serait décalé de vingt secondes d'arc.
    assert!((v.vers.v.unitaire().unwrap() - Vec3::new(0.0, -1.0, 0.0)).norme() > 5e-5);
}

#[test]
fn aberration_conforme_a_erfa() {
    for l in table(ABERRATIONS) {
        let v = Vitesse::new(vec(&l[3..]) * VITESSE_LUMIERE);
        let a = aberration(vec(&l), v);
        assert!((a - vec(&l[6..])).norme() < 1e-14, "{a:?} {l:?}");
        assert!((a.norme() - 1.0).abs() < 1e-14);
    }
}

#[test]
fn terre_conforme_au_modele_complet() {
    let (mut modele, mut table_10j, mut sans_ut1, mut sans_pole) = (0f64, 0f64, 0f64, 0f64);
    for l in table(TERRE) {
        let t = instant::<Tai>(l[0]);
        let attendu = matrice(&l[4..]);
        let r = RotationMesuree {
            ut1: instant(l[1]),
            pole: (l[2], l[3]),
            qualite: QualiteRotation::Mesuree,
        };
        modele = modele.max(angle(&terre(t, &r), &attendu));
        let mesure = rotation_mesuree(t);
        table_10j = table_10j.max(angle(&Rotation::Terre.matrice(t), &attendu));
        // Témoins : UT1 pris égal au TT, pôle oublié.
        let faux = RotationMesuree {
            ut1: Instant::new(t.vers_tt().depuis_origine()),
            ..mesure
        };
        sans_ut1 = sans_ut1.max(angle(&terre(t, &faux), &attendu));
        sans_pole = sans_pole.max(angle(
            &terre(
                t,
                &RotationMesuree {
                    pole: (0.0, 0.0),
                    ..r
                },
            ),
            &attendu,
        ));
    }
    // 2000B contre 2000A : 2 ms d'arc. Puis mesures tous les dix jours : 3,3 ms de rotation, 1,6 m à l'équateur.
    assert!(modele < 1e-8, "{modele}");
    assert!(table_10j < 3e-7, "{table_10j}");
    assert!(sans_ut1 > 4e-3 && sans_pole > 2e-6, "{sans_ut1} {sans_pole}");
}

#[test]
fn lune_et_soleil_conformes_a_spice() {
    let mut pire = 0f64;
    let mut n = 0;
    for l in table(ORIENTATIONS) {
        let modele = if l[0] == 301.0 {
            Rotation::Lune
        } else {
            Rotation::Soleil
        };
        pire = pire.max(angle(&modele.matrice(instant(l[1])), &matrice(&l[2..])));
        n += 1;
    }
    assert!(n > 400 && pire < 1e-10, "{n} {pire}");
}

/// La Lune présente toujours la même face : le centre du disque vu de la Terre reste près de l'origine lunaire.
#[test]
fn face_visible_et_librations() {
    let e = ephemeride();
    let mut max = (0f64, 0f64);
    for jour in 0..700 {
        let tai = instant::<Tai>(8.0e8 + f64::from(jour) * 86_400.0);
        let t = tai.vers_tt().vers_tdb();
        let (l, m) = (e.etat(Corps::LUNE, t).unwrap(), e.etat(Corps::TERRE, t).unwrap());
        let v = Rotation::Lune.matrice(tai).appliquer((m.position - l.position).v);
        max.0 = max.0.max(kerr_mesures::math::atan2(v.y, v.x).to_degrees().abs());
        max.1 = max
            .1
            .max(kerr_mesures::math::asin(v.z / v.norme()).to_degrees().abs());
    }
    assert!(
        (7.0..8.3).contains(&max.0) && (6.4..7.0).contains(&max.1),
        "{max:?}"
    );
}

#[test]
fn rotation_continue_et_qualite_declaree() {
    // La seconde intercalaire du 31 décembre 2016 : UT1 − TAI ne saute pas.
    let saut = 536_500_800.0;
    let ecart = |s: f64| {
        let t = instant::<Tai>(s);
        let r = rotation_mesuree(t);
        (
            (r.ut1.depuis_origine() - t.depuis_origine()).en_secondes(),
            r.qualite,
        )
    };
    assert!((ecart(saut + 40.0).0 - ecart(saut - 40.0).0).abs() < 1e-5);
    assert!((ecart(saut).0 + 36.409).abs() < 0.01, "{:?}", ecart(saut));
    assert_eq!(ecart(saut).1, QualiteRotation::Mesuree);
    assert_eq!(ecart(4.0e9).1, QualiteRotation::Prolongee);
    assert_eq!(ecart(4.0e9).0, ecart(3.0e9).0);
    assert_eq!(ecart(-1.0e9).1, QualiteRotation::Prolongee);
}

#[test]
fn couverture_et_corps_absents() {
    let e = ephemeride();
    let (debut, fin) = e.couverture();
    assert!(e.etat(Corps::LUNE, debut).is_ok() && e.etat(Corps::LUNE, fin).is_ok());
    let flick = Duree::flicks(1);
    assert_eq!(
        e.etat(Corps::LUNE, debut + -flick),
        Err(ErreurEphemeride::HorsCouverture)
    );
    assert_eq!(
        e.etat(Corps::LUNE, fin + flick),
        Err(ErreurEphemeride::HorsCouverture)
    );
    // La lumière du Soleil serait partie avant la première date.
    let o = e.etat(Corps::TERRE, debut).unwrap().position;
    assert_eq!(
        e.vue(Corps::SOLEIL, o, debut),
        Err(ErreurEphemeride::HorsCouverture)
    );
    assert_eq!(
        e.etat(Corps(499), debut),
        Err(ErreurEphemeride::CorpsAbsent(Corps(499)))
    );
    assert_eq!(e.etat(Corps::BARYCENTRE, debut).unwrap().position.v, Vec3::NUL);
    assert_eq!(e.corps().count(), 11);
    assert!(e.source().contains("DE440"));
}

/// Réécrit l'empreinte pour atteindre les contrôles de structure derrière elle.
fn resceller(mut o: Vec<u8>) -> Vec<u8> {
    let n = o.len() - 16;
    let e = kerr_mesures::releve::Empreinte::brute(&o[..n])
        .valeur()
        .to_le_bytes();
    o[n..].copy_from_slice(&e);
    o
}

#[test]
fn fichiers_fautifs_refuses() {
    use ErreurEphemeride::{Alteree, Format};
    let refus = |o: &[u8]| Ephemeride::lire(o).err();
    assert_eq!(refus(b"court"), Some(Format("fin prématurée")));
    let mut o = FICHIER.to_vec();
    o[0] = b'X';
    assert_eq!(refus(&o), Some(Format("ce n'est pas une éphéméride")));
    let mut o = FICHIER.to_vec();
    o[4] = 2;
    assert_eq!(refus(&o), Some(Format("version inconnue")));
    let mut o = FICHIER.to_vec();
    o[2_000_000] ^= 1;
    assert_eq!(refus(&o), Some(Alteree));
    assert_eq!(refus(&FICHIER[..FICHIER.len() - 1]), Some(Alteree));

    // Les mêmes fautes avec une empreinte juste : la structure se défend seule.
    let source = usize::from(u16::from_le_bytes([FICHIER[24], FICHIER[25]]));
    let premier = 26 + source;
    let faute = |a: usize, v: &[u8]| {
        let mut o = FICHIER.to_vec();
        o[a..a + v.len()].copy_from_slice(v);
        refus(&resceller(o))
    };
    assert_eq!(faute(8, &i64::MAX.to_le_bytes()), Some(Format("couverture vide")));
    assert_eq!(
        faute(8, &(-1_000_000_000i64).to_le_bytes()),
        Some(Format("segment plus court que la couverture"))
    );
    assert_eq!(
        faute(16, &5_000_000_000i64.to_le_bytes()),
        Some(Format("segment plus court que la couverture"))
    );
    assert_eq!(faute(26, &[0xff]), Some(Format("source illisible")));
    assert_eq!(
        faute(premier, &0i32.to_le_bytes()),
        Some(Format("corps en double"))
    );
    assert_eq!(
        faute(premier + 4, &7i32.to_le_bytes()),
        Some(Format("centre inconnu"))
    );
    assert_eq!(faute(premier + 8, &[9]), Some(Format("genre de segment inconnu")));
    assert_eq!(
        faute(premier + 9, &0u32.to_le_bytes()),
        Some(Format("segment incohérent"))
    );
    assert_eq!(faute(premier + 25, &[1]), Some(Format("segment incohérent")));
    assert_eq!(
        faute(premier + 26, &(-1.0f64).to_le_bytes()),
        Some(Format("segment incohérent"))
    );
    assert_eq!(
        faute(premier + 26, &f64::NAN.to_le_bytes()),
        Some(Format("nombre non fini"))
    );
    assert_eq!(faute(premier + 34, &[9]), Some(Format("largeur de colonne")));
    assert_eq!(faute(6, &10u16.to_le_bytes()), Some(Format("octets en trop")));
    assert_eq!(faute(6, &12u16.to_le_bytes()), Some(Format("fin prématurée")));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..ProptestConfig::default() })]

    /// La vitesse annoncée est bien la dérivée de la position, partout, raccords compris.
    #[test]
    fn vitesse_derivee_de_la_position(s in -883_000_000i64..4_733_000_000, corps in prop::sample::select(vec![10, 301, 399, 3, 5])) {
        thread_local!(static E: Ephemeride = ephemeride());
        E.with(|e| {
            let c = Corps(corps);
            let p = |k: i64| e.etat(c, Instant::new(Duree::secondes(s + k))).unwrap();
            let derivee = (p(60).position.v - p(-60).position.v) * (1.0 / 120.0);
            let ecart = (derivee - p(0).vitesse.v).norme();
            prop_assert!(ecart < 0.15, "{ecart}");
            Ok(())
        })?;
    }

    /// Toute orientation est une rotation : axes unitaires, orthogonaux, directs.
    #[test]
    fn orientations_orthonormees(s in -880_000_000i64..4_700_000_000) {
        for r in [Rotation::Terre, Rotation::Lune, Rotation::Soleil] {
            let Matrice3([x, y, z]) = r.matrice(Instant::new(Duree::secondes(s)));
            prop_assert!((x.vectoriel(y) - z).norme() < 1e-14);
            prop_assert!((x.norme() - 1.0).abs() < 1e-14 && x.scalaire(y).abs() < 1e-14);
        }
    }
}
