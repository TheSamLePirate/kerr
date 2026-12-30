//! Le corps libre vu par une session : axes des impulsions, domaine, relevé complet.

use kerr_mesures::identite::Nom;
use kerr_mesures::releve::Releve;
use kerr_mesures::repere::{Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Simulation, Tt};
use kerr_mesures::unite::Unite;
use kerr_session::*;
use kerr_simulation::corps_libre::CorpsLibre;
use kerr_simulation::deux_corps::{MU_TERRE, invariants};

const RAYON: f64 = 7e6;
const PLANCHER: f64 = 6.478e6;

fn nom(s: &str) -> Nom {
    Nom::new(s).unwrap()
}
fn joueur() -> Auteur {
    Auteur {
        canal: Canal::Joueur,
        nom: nom("essai:joueur"),
    }
}
fn corps(r: Vec3, v: Vec3) -> Option<CorpsLibre> {
    CorpsLibre::new(
        nom("sol:terre"),
        MU_TERRE,
        PLANCHER,
        Instant::ORIGINE,
        Position::new(r),
        Vitesse::new(v),
    )
}
fn circulaire() -> CorpsLibre {
    corps(
        Vec3::new(RAYON, 0.0, 0.0),
        Vec3::new(0.0, (MU_TERRE / RAYON).sqrt(), 0.0),
    )
    .unwrap()
}
fn session(c: CorpsLibre) -> Session {
    let mut s = Session::new(IdSession(1), Instant::<Tt>::ORIGINE);
    s.accorder(joueur(), [Permission::Pilotage]);
    s.inscrire(nom("essai:c"), Box::new(c)).unwrap();
    s
}
fn pousser(s: &mut Session, numero: u64, axes: &[(&str, f64)]) -> Issue {
    let action = axes.iter().fold(
        Action::new(&nom("essai:c"), "orbite.impulsion"),
        |a, (axe, dv)| a.avec(axe, Valeur::Nombre(*dv, Unite::MetreParSeconde)),
    );
    s.soumettre(Ordre {
        id: IdOrdre {
            auteur: joueur(),
            numero,
        },
        session: s.id(),
        actions: vec![action],
        quand: Quand::Maintenant,
        expire: None,
        attendu: Attendu::default(),
    })
}
fn etat(s: &Session) -> (Vec3, Vec3) {
    let vue = s.publier();
    let m = &vue.mobiles[&nom("essai:c")][0];
    assert_eq!(m.corps, nom("sol:terre"));
    (m.position.v, m.vitesse.v)
}

/// Chaque axe pousse dans la direction annoncée, sans déplacer le mobile.
#[test]
fn directions_des_impulsions() {
    let quart = {
        let periode = core::f64::consts::TAU * (RAYON.powi_3() / MU_TERRE).sqrt();
        Duree::depuis_secondes(periode / 4.0).unwrap()
    };
    let pousse = |axes: &[(&str, f64)]| {
        let mut s = session(circulaire());
        s.pas(quart);
        let (r0, v0) = etat(&s);
        // Un quart de tour plus loin : r selon +y, v selon -x, h selon +z.
        assert!((r0 - Vec3::new(0.0, RAYON, 0.0)).norme() < 1e-2);
        assert!(matches!(pousser(&mut s, 1, axes), Issue::Accepte { .. }));
        let (r1, v1) = etat(&s);
        assert_eq!(r0, r1);
        v1 - v0
    };
    let proche = |a: Vec3, b: Vec3| assert!((a - b).norme() < 1e-6, "{a:?} au lieu de {b:?}");
    proche(pousse(&[("prograde", 10.0)]), Vec3::new(-10.0, 0.0, 0.0));
    proche(
        pousse(&[("prograde", 0.0), ("normale", 10.0)]),
        Vec3::new(0.0, 0.0, 10.0),
    );
    proche(
        pousse(&[("prograde", 0.0), ("radiale", 10.0)]),
        Vec3::new(0.0, 10.0, 0.0),
    );
    proche(
        pousse(&[("prograde", 1.0), ("normale", 2.0), ("radiale", 3.0)]),
        Vec3::new(-1.0, 3.0, 2.0),
    );
}

trait Cube {
    fn powi_3(self) -> f64;
}
impl Cube for f64 {
    fn powi_3(self) -> f64 {
        self * self * self
    }
}

/// Transfert de Hohmann vers l'orbite géostationnaire, comparé aux formules classiques.
#[test]
fn transfert_de_hohmann() {
    let haut = 42_164_000.0;
    let demi_axe = (RAYON + haut) / 2.0;
    let v = |r: f64, a: f64| (MU_TERRE * (2.0 / r - 1.0 / a)).sqrt();
    let mut s = session(circulaire());
    pousser(&mut s, 1, &[("prograde", v(RAYON, demi_axe) - v(RAYON, RAYON))]);
    s.pas(Duree::depuis_secondes(core::f64::consts::PI * (demi_axe.powi_3() / MU_TERRE).sqrt()).unwrap());
    assert!((etat(&s).0 - Vec3::new(-haut, 0.0, 0.0)).norme() < 1.0);
    pousser(&mut s, 2, &[("prograde", v(haut, haut) - v(haut, demi_axe))]);
    let (r, v1) = etat(&s);
    assert!((invariants(MU_TERRE, r, v1).0 + MU_TERRE / (2.0 * haut)).abs() < 1e-3);
}

/// Passages au périapside : instants justes, comptés une fois, quelle que soit la cadence.
#[test]
fn passages_au_periapside() {
    let vol = |hz: i64| {
        let mut s = session(circulaire());
        s.accorder(joueur(), [Permission::Pilotage, Permission::Temps]);
        s.pas(Duree::secondes(500));
        pousser(&mut s, 1, &[("prograde", 700.0), ("radiale", 300.0)]);
        let regime = Action::new(&cible_session(), "temps.regime")
            .avec("facteur", Valeur::Nombre(1000.0, Unite::SansUnite));
        s.soumettre(Ordre {
            id: IdOrdre {
                auteur: joueur(),
                numero: 2,
            },
            session: s.id(),
            actions: vec![regime],
            quand: Quand::Maintenant,
            expire: None,
            attendu: Attendu::default(),
        });
        for _ in 0..40 * hz {
            s.avancer(Duree::fraction(1, hz).unwrap());
        }
        let passages: Vec<_> = s
            .journal()
            .depuis(0)
            .unwrap()
            .filter(|e| {
                matches!(
                    e.nature,
                    Nature::Effet {
                        code: "orbite.periapside",
                        ..
                    }
                )
            })
            .map(|e| e.instant)
            .collect();
        passages
    };
    let passages = vol(60);
    assert!(passages.len() >= 4, "{passages:?}");
    assert_eq!(passages, vol(24));
    // Au passage, la vitesse est perpendiculaire au rayon et la distance est la plus petite.
    let mut s = session(circulaire());
    s.pas(Duree::secondes(500));
    pousser(&mut s, 1, &[("prograde", 700.0), ("radiale", 300.0)]);
    let bas = {
        let (r, v) = etat(&s);
        kerr_simulation::deux_corps::periapside(MU_TERRE, r, v)
    };
    for t in &passages {
        s.pas(*t - s.instant());
        let (r, v) = etat(&s);
        assert!((r.norme() - bas).abs() < 1e-3, "{} au lieu de {bas}", r.norme());
        assert!((r.scalaire(v) / (r.norme() * v.norme())).abs() < 1e-8);
    }
}

/// Le passage annoncé est toujours le premier : jamais plus d'une période plus tard, et le même vu de juste avant.
#[test]
fn le_prochain_passage_est_le_premier() {
    let c = corps(Vec3::new(8e6, 1e6, 0.0), Vec3::new(-900.0, 7900.0, 100.0)).unwrap();
    let premier = c.prochain_periapside(Instant::ORIGINE).unwrap();
    let periode = c.prochain_periapside(premier).unwrap() - premier;
    let un = Duree::flicks(1);
    for i in -40..400 {
        // Du passé, du futur lointain, et l'instant exact d'un passage.
        for t in [
            Instant::ORIGINE + Duree::secondes(i * 777),
            premier + Duree::flicks(periode.en_flicks() * i128::from(i)),
        ] {
            let p = c.prochain_periapside(t).unwrap();
            assert!(
                p > t && p - t <= periode + Duree::fraction(1, 1000).unwrap(),
                "{i} : {:?}",
                p - t
            );
            assert_eq!(c.prochain_periapside(p + -un), Some(p));
            assert!(c.prochain_periapside(p).unwrap() > p);
        }
    }
}

#[test]
fn periapside_unique_ou_absent() {
    let o = Instant::ORIGINE;
    // Orbite ronde : aucun point bas à annoncer.
    assert_eq!(circulaire().prochain_periapside(o), None);
    // Hyperbole vue avant, puis après son passage.
    let (r, v) = (Vec3::new(8e7, 3e7, 0.0), Vec3::new(-6000.0, 0.0, 100.0));
    let t = corps(r, v).unwrap().prochain_periapside(o).unwrap();
    let (rp, vp) = corps(r, v).unwrap().etat(t).unwrap();
    assert!((rp.v.scalaire(vp.v) / (rp.v.norme() * vp.v.norme())).abs() < 1e-8);
    assert_eq!(corps(r, v).unwrap().prochain_periapside(t), None);
    assert_eq!(corps(r, -v).unwrap().prochain_periapside(o), None);
}

#[test]
fn hors_domaine_refuse() {
    let mut s = session(circulaire());
    let avant = s.releve_complet();
    // 7 000 km vers 6 478 km : environ 147 m/s de freinage suffisent.
    assert!(matches!(
        pousser(&mut s, 1, &[("prograde", -140.0)]),
        Issue::Accepte { .. }
    ));
    let mut s = session(circulaire());
    assert_eq!(
        pousser(&mut s, 1, &[("prograde", -155.0)]),
        Issue::Refuse(Refus::impossible("orbite.periapside_trop_bas"))
    );
    let bornes = |argument| {
        Issue::Refuse(Refus::HorsBornes {
            argument,
            min: -5000.0,
            max: 5000.0,
        })
    };
    assert_eq!(pousser(&mut s, 2, &[("prograde", 5000.1)]), bornes("prograde"));
    assert_eq!(
        pousser(&mut s, 3, &[("prograde", 0.0), ("normale", -5000.1)]),
        bornes("normale")
    );
    assert_eq!(
        pousser(&mut s, 4, &[("normale", 1.0)]),
        Issue::Refuse(Refus::ArgumentManquant("prograde"))
    );
    assert_eq!(avant.premier_ecart(&s.releve_complet()), None);

    let (r, v) = (Vec3::new(RAYON, 0.0, 0.0), Vec3::new(0.0, 7500.0, 0.0));
    assert!(corps(r, v).is_some());
    // Chute radiale, repos, valeurs non finies, orbite trop basse.
    for (r, v) in [
        (r, Vec3::new(100.0, 0.0, 0.0)),
        (r, Vec3::NUL),
        (r, Vec3::new(f64::NAN, 1.0, 0.0)),
        (Vec3::new(f64::INFINITY, 0.0, 0.0), v),
        (r, Vec3::new(0.0, 7000.0, 0.0)),
    ] {
        assert!(corps(r, v).is_none(), "{r:?} {v:?}");
    }
    let sans_mu = CorpsLibre::new(
        nom("sol:terre"),
        0.0,
        1.0,
        Instant::ORIGINE,
        Position::new(r),
        Vitesse::new(v),
    );
    assert!(sans_mu.is_none());
}

/// Chaque donnée qui influence la suite figure au relevé : un champ oublié rendrait une relecture trompeuse.
#[test]
fn le_releve_couvre_tout_l_etat() {
    let releve = |c: CorpsLibre| {
        let mut r = Releve::default();
        c.decrire(&mut r);
        r
    };
    let (r, v) = (Vec3::new(RAYON, 1.0, 2.0), Vec3::new(3.0, 7600.0, 4.0));
    let faire = |corps: &str, mu, plancher, t: Instant<Simulation>, r, v| {
        releve(CorpsLibre::new(nom(corps), mu, plancher, t, Position::new(r), Vitesse::new(v)).unwrap())
    };
    let o = Instant::ORIGINE;
    let temoin = faire("sol:terre", MU_TERRE, PLANCHER, o, r, v);
    let ecart = |autre: Releve| temoin.premier_ecart(&autre).map(str::to_owned);
    assert_eq!(ecart(faire("sol:terre", MU_TERRE, PLANCHER, o, r, v)), None);
    assert_eq!(
        ecart(faire("sol:lune", MU_TERRE, PLANCHER, o, r, v)).unwrap(),
        "corps"
    );
    assert_eq!(
        ecart(faire("sol:terre", MU_TERRE * 1.001, PLANCHER, o, r, v)).unwrap(),
        "mu"
    );
    assert_eq!(
        ecart(faire("sol:terre", MU_TERRE, PLANCHER - 1.0, o, r, v)).unwrap(),
        "rayon_libre"
    );
    let plus_tard = o + Duree::secondes(1);
    assert_eq!(
        ecart(faire("sol:terre", MU_TERRE, PLANCHER, plus_tard, r, v)).unwrap(),
        "depart"
    );
    for (i, champ) in ["r0.x", "r0.y", "r0.z", "v0.x", "v0.y", "v0.z"]
        .into_iter()
        .enumerate()
    {
        let d = |k: usize| if i == k { 1.0 } else { 0.0 };
        let (r1, v1) = (r + Vec3::new(d(0), d(1), d(2)), v + Vec3::new(d(3), d(4), d(5)));
        assert_eq!(
            ecart(faire("sol:terre", MU_TERRE, PLANCHER, o, r1, v1)).unwrap(),
            champ
        );
    }
}

/// Sauver puis relire rend exactement le même corps. Une valeur hors domaine ne passe pas.
#[test]
fn sauvegarde_du_corps_libre() {
    let mut s = session(circulaire());
    s.pas(Duree::secondes(100));
    pousser(&mut s, 1, &[("prograde", 12.0)]);
    let fabriques = Fabriques::from([(CorpsLibre::GENRE, CorpsLibre::relire as Fabrique)]);
    let mut r = Session::ouvrir(&s.sauvegarder(), IdSession(2), &fabriques).unwrap();
    assert!(r.absentes.is_empty());
    s.pas(Duree::secondes(5000));
    r.session.pas(Duree::secondes(5000));
    assert_eq!(
        (r.session.empreinte(), etat(&r.session)),
        (s.empreinte(), etat(&s))
    );

    let bloc = circulaire().sauver();
    assert!(CorpsLibre::relire(1, &bloc.champs).is_some());
    assert!(CorpsLibre::relire(2, &bloc.champs).is_none());
    let Champ::Objet(champs) = &bloc.champs else {
        panic!()
    };
    for nom in champs.keys() {
        let mut o = champs.clone();
        o.remove(nom);
        assert!(CorpsLibre::relire(1, &Champ::Objet(o)).is_none(), "{nom}");
    }
    let mut o = champs.clone();
    o.insert("rayon_libre".into(), Champ::Reel(RAYON * 2.0));
    assert!(CorpsLibre::relire(1, &Champ::Objet(o)).is_none());
}
