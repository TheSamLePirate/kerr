//! Archive de relecture : conforme quand rien n'a changé, précise quand quelque chose a changé.

mod commun;
use commun::*;
use kerr_mesures::temps::Duree;
use kerr_mesures::unite::Unite;
use kerr_session::*;

/// Une partie mêlant ordres, axes, droits, refus à l'échéance, pas explicite, pause et contacts.
fn jouer() -> (Session, Vec<u8>) {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    s.inscrire(nom("essai:b"), Box::new(Balle::new(3.0))).unwrap();
    // Avant l'archive : elle doit partir d'un axe déjà tenu et d'un ordre déjà prévu.
    s.tenir(tenue(&s, Canal::Tars, "essai:b", Some(0.2))).unwrap();
    s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(0.5))).unwrap();
    s.soumettre(a(
        ordre(
            &s,
            Canal::Joueur,
            0,
            vec![consigne("essai:m", 30.0, Unite::Metre)],
        ),
        sim(1.111),
    ));
    s.pas(Duree::fraction(1, 9).unwrap());
    let mut e = Enregistreur::new(&s);
    let mut refuse = a(
        ordre(&s, Canal::Crew, 1, vec![consigne("essai:m", 5.0, Unite::Metre)]),
        sim(1.2345),
    );
    refuse.attendu = Attendu::default();
    s.soumettre(refuse);
    s.accorder(auteur(Canal::Crew), []);
    for i in 0..240 {
        s.avancer(Duree::fraction(1, 60).unwrap());
        match i {
            20 => s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(-0.5))).unwrap(),
            90 => assert_ne!(
                s.soumettre(ordre(&s, Canal::Joueur, 1, vec![pause(true)])),
                Issue::Annule
            ),
            95 => assert_ne!(
                s.soumettre(ordre(&s, Canal::Joueur, 2, vec![pause(false), regime(3.0)])),
                Issue::Annule
            ),
            100 => assert_eq!(s.pas(Duree::fraction(1, 1000).unwrap()).arret, Arret::Termine),
            _ => {}
        }
        e.suivre(&s).unwrap();
        if i % 60 == 0 {
            e.controler(&s).unwrap();
        }
    }
    let octets = e.clore(&s).unwrap();
    (s, octets)
}
fn relire_ici(octets: &[u8]) -> Result<Conformite, EchecRelecture> {
    relire(octets, IdSession(50), &fabriques())
}

#[test]
fn une_archive_saine_est_conforme() {
    let (s, octets) = jouer();
    let c = relire_ici(&octets).unwrap();
    assert_eq!((c.controles, c.ordres, c.fin), (5, 3, s.instant()));
}

/// Une physique modifiée d'un milliardième : la divergence est située et nommée.
#[test]
fn une_physique_differente_est_situee() {
    fn faussee(version: u32, c: &Champ) -> Option<Box<dyn Contribution>> {
        let v = c.reel("v")? * (1.0 + 1e-9);
        let b = Balle {
            v,
            posee: c.booleen("posee")?,
            ..Balle::new(c.reel("z")?)
        };
        (version == 1).then(|| Box::new(b) as Box<dyn Contribution>)
    }
    let (_, octets) = jouer();
    let mut f = fabriques();
    f.insert("essai:balle", faussee);
    let Err(EchecRelecture::Divergence(d)) = relire(&octets, IdSession(2), &f) else {
        panic!("divergence non vue")
    };
    assert_eq!((d.champ.as_str(), d.depuis), ("z", None));
    assert!(d.attendu.len() == 16 && d.obtenu.len() == 16 && d.attendu != d.obtenu);
    let texte = d.to_string();
    assert!(
        texte.starts_with("divergence entre le départ et 0.125 s, champ z : attendu "),
        "{texte}"
    );
}

/// Altérer un ordre ou un axe au milieu : le premier point de contrôle suivant le voit, les précédents passent.
#[test]
fn une_entree_alteree_est_situee_entre_deux_controles() {
    let (_, octets) = jouer();
    let sain = Champ::decoder(&octets).unwrap();
    let changer = |vise: &dyn Fn(&Champ) -> bool, f: &dyn Fn(&mut Champ)| {
        let mut d = sain.clone();
        let Champ::Objet(o) = &mut d else { panic!() };
        let Some(Champ::Liste(suite)) = o.get_mut("suite") else {
            panic!()
        };
        f(suite.iter_mut().rfind(|c| vise(c)).expect("élément visé présent"));
        relire_ici(&d.encoder())
    };
    let valeur = |c: &mut Champ, nom: &str, v: Champ| {
        let Champ::Objet(o) = c else { panic!() };
        o.insert(nom.into(), v);
    };
    let r = changer(&|c| c.texte("genre") == Some("axe_tenu"), &|c| {
        valeur(c, "valeur", Champ::Reel(-0.500_000_1))
    });
    let Err(EchecRelecture::Divergence(d)) = r else {
        panic!("{r:?}")
    };
    assert_eq!(d.champ, "z");
    assert!(d.depuis.is_some_and(|t| t < sim(0.5) && d.instant > t));
    // Un ordre attribué à quelqu'un qui n'en a plus le droit : accepté à l'origine, refusé ici.
    let r = changer(&|c| c.texte("genre") == Some("ordre"), &|c| {
        let mut o = c.lire("ordre").unwrap().clone();
        let crew = [
            ("canal", Champ::Texte("crew".into())),
            ("nom", Champ::Texte("essai:crew".into())),
        ];
        valeur(&mut o, "auteur", Champ::objet(crew));
        valeur(c, "ordre", o);
    });
    assert!(
        matches!(
            r,
            Err(EchecRelecture::OrdreRefuse {
                refus: Refus::PermissionAbsente,
                ..
            })
        ),
        "{r:?}"
    );
}

#[test]
fn fichiers_invalides() {
    let (s, octets) = jouer();
    let contenu = Err(EchecRelecture::Fichier(ErreurSauvegarde::Contenu));
    assert_eq!(relire_ici(&s.sauvegarder()), contenu);
    let tronque = Err(EchecRelecture::Fichier(ErreurSauvegarde::Document(
        ErreurDocument::Corrompu,
    )));
    assert_eq!(relire_ici(&octets[..octets.len() - 1]), tronque);
    let mut f = fabriques();
    f.remove("essai:balle");
    assert_eq!(
        relire(&octets, IdSession(2), &f),
        Err(EchecRelecture::EntitesIllisibles(vec!["essai:b".into()]))
    );
    // Sans point de contrôle, une archive n'atteste rien : elle n'est pas « conforme ».
    let Champ::Objet(mut o) = Champ::decoder(&octets).unwrap() else {
        panic!()
    };
    o.insert("suite".into(), Champ::Liste(vec![]));
    assert_eq!(relire_ici(&Champ::Objet(o).encoder()), contenu);
}

#[test]
fn ce_que_l_enregistreur_ne_sait_pas_suivre_est_dit() {
    let mut s = session(1);
    let mut e = Enregistreur::new(&s);
    s.inscrire(nom("essai:b"), Box::new(Balle::new(3.0))).unwrap();
    assert_eq!(e.suivre(&s), Err(ErreurEnregistrement::EntitesModifiees));
    let mut e = Enregistreur::new(&s);
    for n in 0..5_000 {
        s.soumettre(ordre(&s, Canal::Joueur, n, vec![pause(false)]));
    }
    assert!(matches!(e.suivre(&s), Err(ErreurEnregistrement::Lacune(_))));
}
