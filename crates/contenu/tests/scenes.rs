//! Scènes livrées, contenus fautifs et lecture des ressources.

use std::collections::BTreeMap;
use std::io;

use kerr_contenu::image::{Canaux, jpeg};
use kerr_contenu::scene::{Apparence, Scene, manifestes};
use kerr_contenu::{ErreurContenu, etoiles, relief};
use kerr_mesures::identite::Nom;
use proptest::prelude::*;

fn racine(f: &str) -> io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../contenu/{f}", env!("CARGO_MANIFEST_DIR")))
}
fn ouvrir(nom: &str) -> Scene {
    Scene::ouvrir(nom, &racine).unwrap_or_else(|e| panic!("{e}"))
}
fn nom(t: &str) -> Nom {
    Nom::new(t).unwrap()
}

#[test]
fn scenes_livrees_et_leurs_ressources() {
    let livrees = [
        "terre-lune",
        "eclipse-2026",
        "clair-de-terre",
        "toulon",
        "mont-blanc",
        "tycho",
    ];
    for n in livrees {
        for r in ouvrir(n).ressources() {
            assert!(racine(&r).is_ok_and(|o| !o.is_empty()), "{n} : {r}");
        }
    }
}

/// Une scène dérivée change la date et le point de vue, et rien d'autre.
#[test]
fn une_scene_derivee_n_ecrit_que_ses_differences() {
    let (base, derivee) = (ouvrir("terre-lune"), ouvrir("clair-de-terre"));
    assert_eq!((&base.corps, &base.ciel), (&derivee.corps, &derivee.ciel));
    assert_eq!(base.ressources(), derivee.ressources());
    assert_ne!(base.date, derivee.date);
    assert_eq!(derivee.vue.ancre, nom("kerr:lune"));
    assert_eq!(derivee.vue.cible, nom("kerr:terre"));
    assert_eq!(
        manifestes("clair-de-terre", &racine).unwrap(),
        ["scenes/clair-de-terre.toml", "scenes/terre-lune.toml"]
    );
}

/// La scène de base, puis un fichier dérivé écrit par l'essai.
fn avec(derive: &str) -> Result<Scene, ErreurContenu> {
    let f = BTreeMap::from([("scenes/x.toml", derive.as_bytes().to_vec())]);
    Scene::ouvrir("x", &|n| f.get(n).cloned().map_or_else(|| racine(n), Ok))
}

#[test]
fn un_corps_se_modifie_par_son_nom() {
    let s = avec("format = 1\nbase = 'terre-lune'\n[[corps]]\nnom = 'kerr:terre'\napparence.atmosphere.asymetrie = 0.5\n").unwrap();
    assert_eq!(s.corps.len(), 3);
    let Apparence::Tellurique { atmosphere, .. } = &s.corps(&nom("kerr:terre")).unwrap().apparence else {
        panic!()
    };
    assert_eq!(atmosphere.asymetrie, 0.5);
    assert_eq!(atmosphere.sommet, 100_000.0);
}

#[test]
fn contenus_fautifs_refuses_avec_leur_lieu() {
    let base = "format = 1\nbase = 'terre-lune'\n";
    for (faute, lieu, motif) in [
        ("format = 2", "scenes/x.toml", "format"),
        ("format = 1\nbase = 'x'", "scenes/x.toml", "boucle"),
        ("format = 1\nbase = '../x'", "scenes", "refusé"),
        ("format = 1\nbase = 3", "scenes/x.toml", "nom de scène"),
        ("format = 1\nbase = 'absente'", "scenes/absente.toml", ""),
        ("format = 1", "scenes/x.toml.titre", "absente"),
        ("= 3", "scenes/x.toml", ""),
        ("B titer = 'x'", "scenes/x.toml.titer", "inconnue"),
        // La base porte un titre anglais : il ne comble pas l'oubli.
        ("B titre = { fr = 'Nord' }", "scenes/x.toml.titre.en", "absente"),
        (
            "B titre = { fr = 'a', en = 'b', de = 'c' }",
            "scenes/x.toml.titre.de",
            "inconnue",
        ),
        ("B titre = 3", "scenes/x.toml.titre", "texte"),
        (
            "B ephemeride = '/etc/passwd'",
            "scenes/x.toml.ephemeride",
            "chemin refusé",
        ),
        (
            "B ephemeride = 'a/../../b'",
            "scenes/x.toml.ephemeride",
            "chemin refusé",
        ),
        ("B date = 2026-08-12", "scenes/x.toml.date", "UTC"),
        ("B date = 2026-08-12T10:00:00+02:00", "scenes/x.toml.date", "UTC"),
        (
            "B date = 1969-07-20T20:17:00Z",
            "scenes/x.toml.date",
            "AvantUtcModerne",
        ),
        ("B vue.champ = 0", "scenes/x.toml.vue.champ", "hors de"),
        ("B vue.champ = nan", "scenes/x.toml.vue.champ", "hors de"),
        ("B vue.champ = 'large'", "scenes/x.toml.vue.champ", "nombre"),
        ("B vue.distance = 1000", "scenes/x.toml.vue.distance", "hors de"),
        (
            "B vue.ancre = 'kerr:mars'",
            "scenes/x.toml.vue.ancre",
            "aucun corps",
        ),
        (
            "B vue.solidaire = 1",
            "scenes/x.toml.vue.solidaire",
            "vrai ou faux",
        ),
        ("B ciel = 3", "scenes/x.toml.ciel", "table"),
        ("B corps = 3", "scenes/x.toml.corps", "liste"),
        ("B corps = []\n", "", ""),
        (
            "B [[corps]]\nnom = 'kerr:lune'\nrotation = 'mars'",
            "scenes/x.toml.corps[1].rotation",
            "inconnu",
        ),
        (
            "B [[corps]]\nnom = 'kerr:lune'\nastre = 399",
            "scenes/x.toml.corps[1]",
            "double",
        ),
        (
            "B [[corps]]\nnom = 'kerr:lune'\nastre = 1.5",
            "scenes/x.toml.corps[1].astre",
            "entier",
        ),
        (
            "B [[corps]]\nnom = 'kerr:lune'\napparence.genre = 'gaz'",
            "scenes/x.toml.corps[1].apparence.genre",
            "inconnue",
        ),
        (
            "B [[corps]]\nnom = 'kerr:soleil'\nassombri = 1",
            "scenes/x.toml.corps[2].assombri",
            "inconnue",
        ),
        (
            "B [[corps]]\nnom = 'kerr:soleil'\napparence.assombrissement = [1, 2]",
            "scenes/x.toml.corps[2].apparence.assombrissement",
            "trois nombres",
        ),
    ] {
        let texte = match faute.strip_prefix("B ") {
            Some(f) => format!("{base}{f}"),
            None => faute.to_owned(),
        };
        match avec(&texte) {
            Err(e) => assert!(e.lieu == lieu && e.motif.contains(motif), "{faute} → {e}"),
            // Une liste vide n'enlève rien : la fusion garde les corps de la base.
            Ok(s) => assert!(lieu.is_empty() && s.corps.len() == 3, "{faute} acceptée"),
        }
    }
}

#[test]
fn il_faut_une_etoile_et_une_seule() {
    let texte = String::from_utf8(racine("scenes/terre-lune.toml").unwrap()).unwrap();
    let sans = texte.replace(
        "genre = \"etoile\"",
        "genre = \"roche\"\ncouleur = \"a.jpg\"\nrelief = \"a.elv\"\nalbedo-geometrique = 0.1",
    );
    let sans = sans
        .replace("eclairement = 133000.0", "")
        .replace("assombrissement = [", "# [");
    assert!(avec(&sans).unwrap_err().motif.contains("une étoile"));
}

#[test]
fn etoiles_du_catalogue() {
    let octets = racine("ciel/etoiles.keto").unwrap();
    let e = etoiles::lire("x", &octets).unwrap();
    assert!(e.len() > 119_000);
    // Sirius, la plus brillante : ascension droite 6 h 45 min 8,9 s, déclinaison −16° 42′ 58″.
    assert!((e[0].magnitude + 1.44).abs() < 0.01);
    let d = e[0].direction;
    let (ad, dec) = (d.y.atan2_deg(d.x), d.z.asin_deg());
    assert!(
        (ad - 101.287).abs() < 0.002 && (dec + 16.716).abs() < 0.002,
        "{ad} {dec}"
    );
    // L'étoile de Barnard, la plus rapide : 10,3 secondes d'arc par an, soit 0,287° par siècle.
    let rapide = e
        .iter()
        .max_by(|a, b| a.mouvement.norme().total_cmp(&b.mouvement.norme()))
        .unwrap();
    let angle = (rapide.a(100.0) - rapide.direction).norme().to_degrees();
    assert!(
        (angle - 0.2877).abs() < 0.002 && (rapide.a(100.0).norme() - 1.0).abs() < 1e-14,
        "{angle}"
    );
    // Fautifs : tronqué, étranger, mal trié.
    assert!(etoiles::lire("x", &octets[..octets.len() - 1]).is_err());
    assert!(etoiles::lire("x", b"KETO").is_err());
    let mut o = octets.clone();
    o[0] = b'X';
    assert!(etoiles::lire("x", &o).is_err());
    let mut o = octets.clone();
    o[12 + 16..12 + 18].copy_from_slice(&9000i16.to_le_bytes());
    assert!(etoiles::lire("x", &o).unwrap_err().motif.contains("trié"));
}

trait Degres {
    fn atan2_deg(self, x: f64) -> f64;
    fn asin_deg(self) -> f64;
}
impl Degres for f64 {
    fn atan2_deg(self, x: f64) -> f64 {
        kerr_mesures::math::atan2(self, x).to_degrees()
    }
    fn asin_deg(self) -> f64 {
        kerr_mesures::math::asin(self).to_degrees()
    }
}

/// Hauteurs connues, avec leur case : la carte est bien orientée.
#[test]
fn reliefs_livres() {
    let hauteur = |r: &relief::Relief, lat: f64, lon: f64| {
        let x = ((lon + 180.0) / 360.0 * r.largeur as f64) as usize;
        let y = ((90.0 - lat) / 180.0 * r.hauteur as f64) as usize;
        r.metres[y * r.largeur + x]
    };
    let t = relief::lire("t", &racine("terre/relief.elv").unwrap()).unwrap();
    assert_eq!((t.largeur, t.hauteur), (8192, 4096));
    assert!((4300..5400).contains(&hauteur(&t, 32.0, 88.0)), "Tibet");
    assert!(
        (2700..2900).contains(&hauteur(&t, -89.9, 0.0)),
        "pôle Sud, 2 835 m"
    );
    // Tycho, cratère de 85 km : fond bien plus bas que le terrain. Bassin Pôle Sud-Aitken sous −5 km.
    let l = relief::lire("l", &racine("lune/relief.elv").unwrap()).unwrap();
    assert_eq!((l.largeur, l.hauteur), (4096, 2048));
    assert!(
        hauteur(&l, -43.3, -11.4) < hauteur(&l, -40.5, -11.4) - 1500,
        "Tycho"
    );
    assert!(hauteur(&l, -53.0, -169.0) < -4500, "Aitken");
}

fn compresser(contenu: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut g = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    g.write_all(contenu).unwrap();
    g.finish().unwrap()
}

#[test]
fn reliefs_fautifs_refuses() {
    let tete = |l: u32, h: u32| [0x3156_4c45, l, h, 0].map(u32::to_le_bytes).concat();
    let sain = [tete(2, 2), vec![1, 255, 0, 1, 0, 255, 0, 0]].concat();
    let r = relief::lire("x", &compresser(&sain)).unwrap();
    // Différences d'une ligne : 1, puis −1. Chaque ligne repart de sa première valeur.
    assert_eq!(r.metres, [1, 0, 0, 1]);
    // Moyennes de quatre, arrondies au plus proche, négatifs compris.
    let demi = relief::Relief {
        largeur: 4,
        hauteur: 2,
        metres: vec![1, 2, -5, -6, 3, 4, -7, -9],
    }
    .reduire();
    assert_eq!(
        (demi.largeur, demi.hauteur, demi.metres.clone(), demi.bornes()),
        (2, 1, vec![3, -7], (-7, 3))
    );
    assert_eq!(demi.reduire().metres, [-2]);
    for (faute, o) in [
        ("trop court", compresser(&sain[..23])),
        ("trop long", compresser(&[&sain[..], &[0]].concat())),
        ("sans grille", compresser(&tete(2, 2))),
        ("sans en-tête", compresser(b"ELV1")),
        ("démesuré", compresser(&tete(u32::MAX, u32::MAX))),
        ("une colonne", compresser(&tete(1, 2))),
        ("étranger", compresser(&[0; 24])),
        ("non compressé", sain.clone()),
    ] {
        assert!(relief::lire("x", &o).is_err(), "{faute}");
    }
}

#[test]
fn photographies() {
    let o = racine("lune/couleur.jpg").unwrap();
    let i = jpeg("lune", &o, Canaux::Rgba).unwrap();
    assert_eq!(
        (i.largeur, i.hauteur, i.octets.len()),
        (8192, 4096, 8192 * 4096 * 4)
    );
    assert!(i.octets.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    // Deux grandeurs l'une sous l'autre dans le fichier, côte à côte une fois lues.
    let f = racine("terre/nuages/forme/zp.jpg").unwrap();
    let (gris, deux) = (
        jpeg("nuages", &f, Canaux::Gris).unwrap(),
        jpeg("nuages", &f, Canaux::Deux).unwrap(),
    );
    assert_eq!((gris.largeur, gris.hauteur), (4096, 8192));
    assert_eq!((deux.largeur, deux.hauteur), (4096, 4096));
    let place = 1234 * 4096 + 567;
    assert_eq!(deux.octets[2 * place], gris.octets[place]);
    assert_eq!(deux.octets[2 * place + 1], gris.octets[4096 * 4096 + place]);
    assert!(jpeg("x", &o[..o.len() / 2], Canaux::Rgba).is_err());
    assert!(jpeg("x", b"pas une image", Canaux::Gris).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, failure_persistence: None, ..ProptestConfig::default() })]

    /// Aucun contenu, même hostile, ne fait paniquer la lecture.
    #[test]
    fn lectures_sans_panique(o in prop::collection::vec(any::<u8>(), 0..400), t in "[a-z=\\[\\]\\. '\n0-9:-]{0,200}") {
        let _ = relief::lire("x", &o);
        let _ = relief::lire("x", &compresser(&o));
        let _ = etoiles::lire("x", &o);
        let _ = jpeg("x", &o, Canaux::Rgba);
        let _ = avec(&t);
        let _ = avec(&format!("format = 1\nbase = 'terre-lune'\n{t}"));
    }
}

/// Un titre écrit une seule fois vaut pour les deux langues : réservé aux noms qui se disent pareil.
#[test]
fn chaque_titre_se_dit_dans_les_deux_langues() {
    use kerr_langue::Langue::{Anglais, Francais};
    const PAREILS: [&str; 2] = ["Toulon", "Mont-Blanc"];
    let dossier = format!("{}/../../contenu/scenes", env!("CARGO_MANIFEST_DIR"));
    for e in std::fs::read_dir(dossier).unwrap() {
        let f = e.unwrap().path();
        let s = Scene::ouvrir(f.file_stem().unwrap().to_str().unwrap(), &racine).unwrap();
        for t in s.corps.iter().map(|c| &c.titre).chain([&s.titre]) {
            let (fr, en) = (t.dire(Francais), t.dire(Anglais));
            assert_eq!(fr == en, PAREILS.contains(&fr), "{f:?} : {fr}, {en}");
        }
    }
}
