//! Les dernières secondes, gardées et refilmées.

use std::io;
use std::sync::Arc;

use kerr_jeu::commande::Commande;
use kerr_jeu::moment::{Memoire, Moment, Reglages};
use kerr_jeu::partie::Partie;
use kerr_mesures::temps::Duree;
use kerr_session::IdSession;
use kerr_vue::cliche::Cliche;

fn lire(f: &str) -> io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../contenu/{f}", env!("CARGO_MANIFEST_DIR")))
}
fn commencer() -> Partie {
    Partie::commencer("terre-lune", IdSession(1), &lire).unwrap()
}
fn jeu(v: &str) -> Arc<Reglages> {
    Arc::new(vec![
        ("definition".into(), v.into()),
        ("titre".into(), "deux\tmots\nici".into()),
    ])
}

/// Joue un passage vers la Lune, des images de durées inégales et un changement de réglages. Rend ce qui a été montré.
fn jouer(p: &mut Partie, m: &mut Memoire, images: u32) -> Vec<Cliche> {
    let (net, flou) = (jeu("1"), jeu("0.66"));
    let mut vus = Vec::new();
    for i in 0..images {
        if i == 20 {
            p.commander(Commande::lire("aller kerr:lune").unwrap()).unwrap();
        }
        let dt = Duree::fraction(i64::from(1 + i % 3), 120).unwrap();
        p.avancer(dt);
        vus.push(p.cliche(dt).unwrap());
        let reglages = if i < 50 { &net } else { &flou };
        m.noter(p.prise(dt, i == 0, reglages.clone()).unwrap());
    }
    vus
}

/// Écrit, relu, refilmé dans une partie neuve : chaque image est celle qui a été montrée, au bit près, même en plein passage d'un
/// corps à l'autre.
#[test]
fn un_moment_se_refilme_au_bit_pres() {
    let mut p = commencer();
    let mut m = Memoire::new(Duree::secondes(30), 10_000);
    let vus = jouer(&mut p, &mut m, 90);
    assert!(p.en_passage(), "le passage doit être en cours");
    let garde = m.garder(p.noter_vue());
    let texte = garde.ecrire();
    let relu = Moment::lire(&texte).unwrap();
    assert_eq!(relu.images.len(), 90);
    assert_eq!(relu.ecrire(), texte);
    assert_eq!(relu.duree(), garde.duree());
    let neuve = commencer();
    for (i, (prise, vu)) in relu.images.iter().zip(&vus).enumerate() {
        assert_eq!(&prise.cliche(&neuve).unwrap(), vu, "image {i}");
        assert_eq!(prise.coupe, i == 0);
        assert_eq!(prise.reglages[0].1, if i < 50 { "1" } else { "0.66" });
    }
    // Un pas d'un bit sur la caméra se verrait.
    let mut faux = relu.images[75].clone();
    faux.camera.champ.0 = f64::from_bits(faux.camera.champ.0.to_bits() + 1);
    assert_ne!(&faux.cliche(&neuve).unwrap(), &vus[75]);
}

/// La mémoire garde les dernières secondes, ni plus de temps ni plus d'images que demandé, et noter ne change pas la partie.
#[test]
fn la_memoire_reste_bornee() {
    let mut p = commencer();
    let mut m = Memoire::new(Duree::secondes(1), 10_000);
    let vus = jouer(&mut p, &mut m, 400);
    let g = m.garder(p.noter_vue());
    assert!(g.duree() <= Duree::secondes(1) && g.duree() > Duree::fraction(97, 100).unwrap());
    assert_eq!(&g.images.last().unwrap().cliche(&p).unwrap(), vus.last().unwrap());

    let mut peu = Memoire::new(Duree::secondes(30), 25);
    let mut q = commencer();
    jouer(&mut q, &mut peu, 400);
    assert_eq!(peu.garder(q.noter_vue()).images.len(), 25);

    // Un trou d'une minute : il ne reste que l'image qui le suit.
    let trou = Duree::secondes(60);
    m.noter(p.prise(trou, true, jeu("1")).unwrap());
    let g = m.garder(p.noter_vue());
    assert_eq!((g.images.len(), g.duree()), (1, Duree::ZERO));

    // Témoin : la même suite, sans rien noter.
    let mut temoin = commencer();
    for i in 0..400u32 {
        if i == 20 {
            temoin
                .commander(Commande::lire("aller kerr:lune").unwrap())
                .unwrap();
        }
        let dt = Duree::fraction(i64::from(1 + i % 3), 120).unwrap();
        temoin.avancer(dt);
        temoin.cliche(dt).unwrap();
    }
    assert_eq!(temoin.sauvegarder(), q.sauvegarder());
}

/// Un fichier abîmé se refuse avec sa raison, sans panique.
#[test]
fn un_moment_abime_se_refuse() {
    let mut p = commencer();
    let mut m = Memoire::new(Duree::secondes(30), 10_000);
    jouer(&mut p, &mut m, 60);
    let bon = m.garder(p.noter_vue()).ecrire();
    let sans = |a: &str, b: &str| bon.replacen(a, b, 1);
    for (nom, t) in [
        ("titre", sans("kerr-moment 1", "kerr-moment 9")),
        ("images", sans("\nimages\n", "\n")),
        ("scene", sans("scene terre-lune", "scene ../x")),
        ("lien", sans("\tsuite\t", "\tpeut-etre\t")),
        ("reglages", sans("\nreglages\t", "\nrien\t")),
        ("coupé", bon[..bon.len() - 40].to_owned()),
        ("durée", sans("\nimage\t", "\nimage\t-")),
        ("vide", bon.split("\nimage\t").next().unwrap().to_owned() + "\n"),
    ] {
        assert!(Moment::lire(&t).is_err(), "{nom} accepté");
    }
    assert!(Moment::est(&bon) && !Moment::est(&p.noter_vue().ecrire()));
    // Rien qui dise qui joue.
    let chez = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap();
    assert!(!bon.contains(&chez));
}
