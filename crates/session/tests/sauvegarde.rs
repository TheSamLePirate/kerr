//! Sauvegarder, fermer, rouvrir : la partie reprend au bit près, et rien d'illisible n'est perdu.

mod commun;
use commun::*;
use kerr_mesures::temps::Duree;
use kerr_mesures::unite::Unite;
use kerr_session::*;

/// Partie en vol : deux entités, une aide active, trois manœuvres prévues de formes différentes.
fn partie() -> Session {
    let mut s = session(1);
    s.inscrire(nom("essai:m"), Box::new(Machine::new(true))).unwrap();
    s.inscrire(nom("essai:b"), Box::new(Balle::new(300.0))).unwrap();
    s.soumettre(ordre(
        &s,
        Canal::Tars,
        4,
        vec![consigne("essai:m", 40.0, Unite::Pied)],
    ));
    s.soumettre(ordre(&s, Canal::Joueur, 0, vec![regime(2.5)]));
    s.pas(Duree::fraction(1, 7).unwrap_or(Duree::fraction(1, 8).unwrap()));
    s.pas(Duree::secondes(1));
    s.soumettre(a(
        ordre(&s, Canal::Tars, 5, vec![consigne("essai:m", 12.0, Unite::Metre)]),
        sim(3.21),
    ));
    let mut o = a(
        ordre(
            &s,
            Canal::Joueur,
            1,
            vec![
                pause(true),
                changer_date(date(2031, 2, 3)).avec("ordres_differes", Valeur::Texte("annuler".into())),
            ],
        ),
        sim(6.0),
    );
    o.expire = Some(sim(7.0));
    s.soumettre(o);
    let mut o = a(
        ordre(
            &s,
            Canal::Crew,
            9,
            vec![consigne("essai:m", 1.0, Unite::Kilometre)],
        ),
        sim(3.21),
    );
    o.attendu = Attendu::default();
    s.soumettre(o);
    s
}
/// Les droits appartiennent à l'hôte : il les accorde de nouveau.
fn rouvrir(octets: &[u8]) -> Ouverture {
    let mut o = Session::ouvrir(octets, IdSession(7), &fabriques()).unwrap();
    for c in [Canal::Joueur, Canal::Crew, Canal::Tars, Canal::Automatisation] {
        o.session.accorder(auteur(c), TOUT);
    }
    o
}

#[test]
fn la_partie_reprend_au_bit_pres() {
    let mut s = partie();
    let octets = s.sauvegarder();
    let Ouverture {
        session: mut r,
        absentes,
    } = rouvrir(&octets);
    assert!(absentes.is_empty());
    assert_eq!(
        (r.id(), r.empreinte(), r.ordres_en_attente()),
        (IdSession(7), s.empreinte(), 3)
    );
    assert_eq!(r.sauvegarder(), octets);
    // Les manœuvres prévues partent au même instant, dans le même ordre.
    for x in [&mut s, &mut r] {
        x.pas(Duree::secondes(10));
    }
    assert_eq!((s.instant(), s.en_pause()), (sim(6.0), true));
    assert_eq!(r.empreinte(), s.empreinte());
    let id = |canal, numero| IdOrdre {
        auteur: auteur(canal),
        numero,
    };
    assert_eq!(
        r.sort(&id(Canal::Crew, 9)),
        Some(&Issue::Accepte { a: sim(3.21) })
    );
    assert_eq!(
        r.sort(&id(Canal::Tars, 5)),
        Some(&Issue::Accepte { a: sim(3.21) })
    );
}

/// Un ordre déjà exécuté avant la sauvegarde ne se rejoue pas après.
#[test]
fn les_anciens_ordres_ne_repassent_pas() {
    let s = partie();
    let ancien = ordre(&s, Canal::Joueur, 0, vec![regime(2.5)]);
    let mut r = rouvrir(&s.sauvegarder()).session;
    assert_eq!(r.soumettre(ancien), Issue::Refuse(Refus::MauvaiseSession));
    let reecrit = ordre(&r, Canal::Joueur, 0, vec![regime(2.5)]);
    assert_eq!(r.soumettre(reecrit), Issue::Refuse(Refus::OrdreOublie));
    assert_eq!(
        (
            r.prochain_numero(&auteur(Canal::Joueur)),
            r.prochain_numero(&auteur(Canal::Crew))
        ),
        (2, 10)
    );
    assert_eq!(r.prochain_numero(&auteur(Canal::Automatisation)), 0);
    let n = r.prochain_numero(&auteur(Canal::Joueur));
    let neuf = ordre(&r, Canal::Joueur, n, vec![regime(1.0)]);
    assert!(matches!(r.soumettre(neuf), Issue::Accepte { .. }));
    // Une manœuvre rouverte s'annule comme avant.
    assert!(r.annuler(&IdOrdre {
        auteur: auteur(Canal::Tars),
        numero: 5
    }));
}

/// Personne ne tient plus les commandes à la réouverture : les axes reviennent au neutre.
#[test]
fn les_axes_tenus_ne_survivent_pas() {
    let mut s = partie();
    let sans = s.sauvegarder();
    s.tenir(tenue(&s, Canal::Joueur, "essai:b", Some(1.0))).unwrap();
    assert_eq!(s.sauvegarder(), sans);
}

#[test]
fn une_entite_illisible_est_gardee_intacte() {
    let s = partie();
    let octets = s.sauvegarder();
    let mut f = fabriques();
    f.remove("essai:machine");
    let mut o = Session::ouvrir(&octets, IdSession(8), &f).unwrap();
    assert_eq!(o.absentes, [(nom("essai:m"), MotifAbsence::GenreInconnu)].into());
    assert!(o.session.publier().mobiles.contains_key(&nom("essai:b")));
    // Réécrite telle quelle : une version qui la connaît la retrouve.
    assert_eq!(o.session.sauvegarder(), octets);
    assert_eq!(
        rouvrir(&o.session.sauvegarder()).session.empreinte(),
        s.empreinte()
    );
    // Son nom reste pris jusqu'à un choix explicite.
    let m = || Box::new(Machine::new(false));
    assert_eq!(
        o.session.inscrire(nom("essai:m"), m()),
        Err(ErreurEntite::DejaPresente)
    );
    assert_eq!(o.session.absentes().collect::<Vec<_>>(), [&nom("essai:m")]);
    o.session.abandonner_absente(&nom("essai:m")).unwrap();
    assert_eq!(
        o.session.abandonner_absente(&nom("essai:m")),
        Err(ErreurEntite::Absente)
    );
    assert_eq!(o.session.inscrire(nom("essai:m"), m()), Ok(()));

    // Même traitement pour une version future du même genre.
    fn future(_: u32, _: &Champ) -> Option<Box<dyn Contribution>> {
        None
    }
    f.insert("essai:machine", future);
    let o = Session::ouvrir(&octets, IdSession(8), &f).unwrap();
    assert_eq!(o.absentes[&nom("essai:m")], MotifAbsence::Illisible);
}

/// Chaque champ de la session, retiré ou remplacé par un autre genre : une erreur, jamais une partie à moitié lue.
#[test]
fn un_contenu_incoherent_est_refuse() {
    let sain = Champ::decoder(&partie().sauvegarder()).unwrap();
    let ouvrir = |c: &Champ| Session::ouvrir(&c.encoder(), IdSession(1), &fabriques()).map(|_| ());
    assert_eq!(ouvrir(&sain), Ok(()));
    let mut essais = 0;
    let mut visiter = |chemin: &[usize]| {
        for mutation in 0..2 {
            let mut c = sain.clone();
            if alterer(&mut c, chemin, mutation) {
                // Le contenu propre à une entité ne rend pas la partie illisible, le reste si.
                essais += 1;
                let _ = ouvrir(&c);
            }
        }
    };
    parcourir(&sain, &mut Vec::new(), &mut visiter);
    assert!(essais > 100, "{essais}");

    let Champ::Objet(champs) = &sain else { panic!() };
    for nom in champs.keys() {
        let mut o = champs.clone();
        o.remove(nom);
        assert_eq!(
            ouvrir(&Champ::Objet(o)),
            Err(ErreurSauvegarde::Contenu),
            "{nom} absent"
        );
        let mut o = champs.clone();
        o.insert(nom.clone(), Champ::Reel(1.0));
        assert_eq!(
            ouvrir(&Champ::Objet(o)),
            Err(ErreurSauvegarde::Contenu),
            "{nom} d'un autre genre"
        );
    }
    for (nom, v) in [
        ("accepte", -1),
        ("accepte", i128::from(i64::MAX)),
        ("regime", 0),
        ("monde", -1),
        ("autorite", 1 << 70),
    ] {
        let mut o = champs.clone();
        o.insert(nom.into(), Champ::Entier(v));
        assert_eq!(
            ouvrir(&Champ::Objet(o)),
            Err(ErreurSauvegarde::Contenu),
            "{nom} = {v}"
        );
    }
    assert_eq!(
        Session::ouvrir(b"autre chose", IdSession(1), &fabriques()).err(),
        Some(ErreurSauvegarde::Document(ErreurDocument::Etranger))
    );
}

fn parcourir(c: &Champ, chemin: &mut Vec<usize>, f: &mut impl FnMut(&[usize])) {
    let enfants: Vec<&Champ> = match c {
        Champ::Liste(l) => l.iter().collect(),
        Champ::Objet(o) => o.values().collect(),
        _ => Vec::new(),
    };
    for (i, e) in enfants.into_iter().enumerate() {
        chemin.push(i);
        f(chemin);
        parcourir(e, chemin, f);
        chemin.pop();
    }
}
fn alterer(c: &mut Champ, chemin: &[usize], mutation: usize) -> bool {
    let [i, reste @ ..] = chemin else {
        *c = if mutation == 0 {
            Champ::Texte("?".into())
        } else {
            Champ::Entier(-1)
        };
        return true;
    };
    match c {
        Champ::Liste(l) => alterer(&mut l[*i], reste, mutation),
        Champ::Objet(o) => alterer(o.values_mut().nth(*i).unwrap(), reste, mutation),
        _ => false,
    }
}

/// Fichier écrit par la première version du format. Il doit rester lisible par toutes les suivantes : ne jamais le
/// régénérer. `KERR_ECRIRE_FIXTURE` ne sert qu'à créer le fichier d'une nouvelle version.
#[test]
fn la_partie_de_la_version_1_reste_lisible() {
    let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/parties/v1.kerr");
    if std::env::var_os("KERR_ECRIRE_FIXTURE").is_some() {
        std::fs::write(chemin, partie().sauvegarder()).unwrap();
    }
    let mut o = rouvrir(&std::fs::read(chemin).unwrap());
    assert!(o.absentes.is_empty());
    o.session.pas(Duree::secondes(10));
    let mut s = partie();
    s.pas(Duree::secondes(10));
    assert_eq!(o.session.empreinte(), s.empreinte());
}
