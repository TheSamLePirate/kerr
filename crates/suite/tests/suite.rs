//! Un monde calculé sans carte graphique, puis les mêmes images avec un défaut connu.

use std::io::Cursor;

use kerr_mesures::math::{cos, exp, sin};
use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_suite::Image;
use kerr_suite::comparer::comparer;
use kerr_suite::defauts::{Battement, lieu};
use kerr_suite::examen::{Examen, Genre, Seuils, examiner};
use kerr_suite::fichier::{Faute, ecrire, lire};
use kerr_suite::note::{Corps, Fiche, Note};
use kerr_suite::suivi::{Optique, Suivi};

const TAILLE: (usize, usize) = (192, 128);
const RAYON: f64 = 1.0e6;
/// Un soixantième de seconde.
const PAS: i128 = 11_760_000;

fn demi(v: f64) -> u16 {
    exr::prelude::f16::from_f32(v as f32).to_bits()
}

/// Une boule qui tourne, vue en descente et en travers.
fn note(i: u32) -> Note {
    let t = f64::from(i) / 60.0;
    let distance = RAYON * (1.0 + 0.8 * exp(-t));
    let axes = Matrice3::autour_y(0.03 * t);
    Note {
        numero: i,
        instant: i128::from(i) * PAS,
        pas: PAS,
        exposition: 0.01,
        champ: 0.7,
        axes,
        corps: vec![Corps {
            vers: Matrice3::autour_x(0.05 * t).appliquer(Vec3::new(0.0, 0.0, -distance)),
            axes: Matrice3::autour_z(0.02 * t),
            rayons: (RAYON, RAYON),
        }],
    }
}

/// Ce que la boule montre en ce lieu : de larges taches et un grain fin.
fn matiere(p: Vec3) -> f64 {
    let q = p * (1.0 / RAYON);
    0.4 + 0.15 * sin(9.0 * q.x) * cos(7.0 * q.y) + 0.04 * sin(90.0 * q.x + 60.0 * q.y)
}

fn image(i: u32) -> Image {
    let note = note(i);
    let (l, h) = TAILLE;
    let n = l * h;
    let plein = |v: f32| vec![v; n];
    let mut o = Image {
        note,
        taille: TAILLE,
        lumiere: vec![[0, 0, 0, demi(1.0)]; n],
        distance: plein(0.0),
        corps: plein(0.0),
        part: plein(0.0),
        nuages: plein(0.0),
        couleur: plein(0.0),
        relief: plein(0.0),
        possible: plein(0.0),
        point: plein(0.0),
    };
    let optique = Optique::new(o.note.champ, TAILLE);
    let c = &o.note.corps[0];
    // Dans les axes de la caméra, le centre et le rayon suffisent.
    let centre = o.note.axes.appliquer(c.vers);
    for k in 0..n {
        let d = optique
            .rayon((k % l) as f64 + 0.5, (k / l) as f64 + 0.5)
            .unitaire()
            .unwrap();
        let m = d.scalaire(centre);
        let r2 = m * m - centre.scalaire(centre) + RAYON * RAYON;
        if r2 <= 0.0 {
            continue;
        }
        let t = m - r2.sqrt();
        o.distance[k] = t as f32;
        (o.corps[k], o.part[k]) = (1.0, 1.0);
        let point = t / optique.focale;
        let possible = -(kerr_mesures::math::ln(point / RAYON) / std::f64::consts::LN_2) as f32;
        (o.possible[k], o.point[k]) = (possible, point as f32);
        (o.couleur[k], o.relief[k]) = (possible.min(8.0), possible.min(7.0));
        let p = c
            .axes
            .appliquer(o.note.axes.transposee().appliquer(d * t) - c.vers);
        let v = matiere(p);
        o.lumiere[k] = [demi(v), demi(v * 0.9), demi(v * 0.7), 0];
    }
    o
}

fn suite() -> Vec<Image> {
    (0..24).map(image).collect()
}
fn juger(s: &[Image]) -> Examen {
    let notes: Vec<_> = s.iter().map(|i| i.note.clone()).collect();
    examiner(&notes, &Seuils::default(), |i| Ok::<_, ()>(s[i].clone())).unwrap()
}

#[test]
fn un_point_du_monde_se_retrouve() {
    let (a, b) = (image(3), image(9));
    let suivi = Suivi::new(&a.note, &b.note, TAILLE, 1).unwrap();
    let mut vus = 0;
    for k in (0..a.distance.len()).step_by(37).filter(|&k| a.corps[k] > 0.0) {
        let (l, _) = TAILLE;
        let (x, y, t) = suivi
            .place((k % l) as f64 + 0.5, (k / l) as f64 + 0.5, a.distance[k].into())
            .unwrap();
        // Le même lieu, calculé depuis l'autre image par le chemin inverse.
        let p = lieu(&a, k).unwrap().1;
        let c = &b.note.corps[0];
        let v = b.note.axes.appliquer(c.axes.transposee().appliquer(p) + c.vers);
        let o = Optique::new(b.note.champ, TAILLE);
        let (u, w, d) = o.projeter(v).unwrap();
        assert!((x - u).abs() < 1e-6 && (y - w).abs() < 1e-6 && (t - d).abs() < 1e-3);
        vus += 1;
    }
    assert!(vus > 100);
}

#[test]
fn le_fichier_rend_ce_que_le_moteur_avait() {
    let mut a = image(5);
    // Des valeurs qu'un codec avec perte ou un demi-flottant changerait.
    (a.distance[0], a.distance[1]) = (384_400_032.0, 0.123_456_79);
    a.lumiere[2] = [0x7bff, 0x0001, 0x8000, 0x3c00];
    let mut octets = Cursor::new(Vec::new());
    ecrire(&a, &mut octets).unwrap();
    let octets = octets.into_inner();
    assert_eq!(lire(&octets).unwrap(), a);
    // Coupé, le fichier se refuse.
    assert!(lire(&octets[..octets.len() / 2]).is_err());
    // Un bit de la distance changé, l'empreinte d'avant gardée : le fichier est valable, pas son contenu.
    let mut b = a.clone();
    b.distance[1000] = f32::from_bits(b.distance[1000].to_bits() ^ 1);
    let mut autre = Cursor::new(Vec::new());
    let juste = ecrire(&b, &mut autre).unwrap();
    let vieille = a.empreinte().to_string();
    let mut autre = autre.into_inner();
    let place = autre
        .windows(juste.len())
        .position(|w| w == juste.as_bytes())
        .unwrap();
    autre[place..place + juste.len()].copy_from_slice(vieille.as_bytes());
    assert_eq!(lire(&autre), Err(Faute::Altere));
}

#[test]
fn la_note_et_la_fiche_se_relisent_au_bit_pres() {
    let mut n = note(7);
    n.exposition = 1.0 / 3.0;
    n.instant = 1_234_567_890_123_456_789_012;
    assert_eq!(Note::lire(&n.ecrire()), Some(n.clone()));
    assert_eq!(Note::lire(&n.ecrire().replace('\t', " ")), None);
    assert_eq!(Note::lire(&format!("{}\t1", n.ecrire())), None);
    let mut f = Fiche::default();
    f.poser("format", kerr_suite::note::FORMAT);
    f.poser("parcours", "descente\nsuite");
    assert_eq!(Fiche::lire(&f.ecrire()), Some(f.clone()));
    f.poser("format", 99);
    assert_eq!(Fiche::lire(&f.ecrire()), None);
}

#[test]
fn une_suite_saine_ne_dit_rien() {
    let e = juger(&suite());
    assert!(e.sain(), "{:?}", e.constats);
    assert_eq!(e.courbe.len(), 22);
    let pire = e.courbe.iter().map(|m| m.battement).fold(0.0, f32::max);
    println!("battement du trajet sain : {:.4} %", pire * 100.0);
    assert!(pire < 0.0015 && e.courbe.iter().all(|m| m.suivie > 0.5));
}

/// Un pour cent, sur un dixième de l'image, pendant huit images.
#[test]
fn un_scintillement_d_un_pour_cent_est_vu() {
    let mut s = suite();
    let b = Battement::au_milieu(&s[8], 0.01).unwrap();
    for i in &mut s[8..16] {
        b.appliquer(i);
    }
    let e = juger(&s);
    let [c] = &e.constats[..] else {
        panic!("{:?}", e.constats)
    };
    assert_eq!(c.genre, Genre::Scintillement);
    assert!(c.premiere >= 9 && c.premiere <= 12 && c.derniere <= 16, "{c:?}");
    assert!((0.006..0.012).contains(&c.ampleur), "{c:?}");
    // Au milieu, et pas ailleurs.
    let (x, y, l, h) = c.zone.unwrap();
    assert!(x <= 96 && x + l >= 96 && y <= 64 && y + h >= 64, "{c:?}");
    assert!(l <= 48 && h <= 48, "{c:?}");
}

/// Un coin du sol perd puis retrouve un niveau de tuile d'une image à l'autre.
#[test]
fn un_saut_de_niveau_est_vu() {
    let mut s = suite();
    for i in &mut s[12..] {
        for k in 0..i.couleur.len() {
            if lieu(i, k).is_some_and(|(_, p)| p.x > 0.1 * RAYON) {
                i.couleur[k] -= 1.0;
            }
        }
    }
    let e = juger(&s);
    let [c] = &e.constats[..] else {
        panic!("{:?}", e.constats)
    };
    assert_eq!((c.genre, c.premiere, c.derniere), (Genre::SautDeDetail, 12, 12));
    assert!(
        (0.9..1.1).contains(&c.ampleur) && c.zone.unwrap().0 >= 96,
        "{c:?}"
    );
}

#[test]
fn une_marche_de_lumiere_est_vue() {
    let mut s = suite();
    for i in &mut s[12..] {
        for (k, p) in i.lumiere.iter_mut().enumerate() {
            if i.corps[k] > 0.0 && k / TAILLE.0 < 64 {
                for v in &mut p[..3] {
                    *v = demi(1.06 * f64::from(exr::prelude::f16::from_bits(*v).to_f32()));
                }
            }
        }
    }
    let e = juger(&s);
    assert!(
        e.constats.iter().any(|c| c.genre == Genre::SautDeLumiere
            && c.premiere == 12
            && (0.05..0.07).contains(&c.ampleur)),
        "{:?}",
        e.constats
    );
    // L'exposition, elle, peut changer d'allure régulière sans que le sol ait sauté.
    let mut s = suite();
    for (i, im) in s.iter_mut().enumerate() {
        let k = exp(0.05 * i as f64);
        im.note.exposition *= k as f32;
        for p in &mut im.lumiere {
            for v in &mut p[..3] {
                *v = demi(k * f64::from(exr::prelude::f16::from_bits(*v).to_f32()));
            }
        }
    }
    assert!(juger(&s).sain());
    s[15].note.exposition *= 1.3;
    assert!(
        juger(&s)
            .constats
            .iter()
            .any(|c| c.genre == Genre::SautDExposition)
    );
}

#[test]
fn une_image_perdue_doublee_ou_echangee_est_vue() {
    let vus = |s: &[Image]| {
        juger(s)
            .constats
            .iter()
            .map(|c| (c.genre, c.premiere))
            .collect::<Vec<_>>()
    };
    let mut s = suite();
    s.remove(10);
    assert!(vus(&s).contains(&(Genre::Suite, 11)));
    let mut s = suite();
    s.insert(10, s[9].clone());
    assert!(vus(&s).contains(&(Genre::Suite, 9)));
    let mut s = suite();
    s.swap(10, 11);
    assert!(vus(&s).iter().any(|v| v.0 == Genre::Suite));
    // Le numéro avance, l'image reste.
    let mut s = suite();
    let vieille = s[9].clone();
    s[10] = Image {
        note: s[10].note.clone(),
        ..vieille
    };
    assert!(vus(&s).contains(&(Genre::Repetee, 10)));
    // Le fichier n'est pas celui que la liste annonce.
    let s = suite();
    let notes: Vec<_> = s.iter().map(|i| i.note.clone()).collect();
    let e = examiner(&notes, &Seuils::default(), |i| {
        Ok::<_, ()>(s[if i == 10 { 9 } else { i }].clone())
    });
    assert!(
        e.unwrap()
            .constats
            .iter()
            .any(|c| c.genre == Genre::Suite && c.premiere == 10)
    );
}

/// Une date choisie par le joueur change toute l'image : ce n'est pas un défaut.
#[test]
fn une_coupure_voulue_ne_dit_rien() {
    let mut s = suite();
    for i in &mut s[12..] {
        i.note.instant += 3_600 * 60 * PAS;
        for p in &mut i.lumiere {
            for v in &mut p[..3] {
                *v = demi(0.5 * f64::from(exr::prelude::f16::from_bits(*v).to_f32()));
            }
        }
    }
    let e = juger(&s);
    assert!(e.sain(), "{:?}", e.constats);
}

/// La caméra change de place d'un coup.
#[test]
fn un_saut_de_place_est_vu() {
    let s: Vec<_> = (0..12).chain(200..212).map(image).collect();
    let s: Vec<_> = s
        .into_iter()
        .enumerate()
        .map(|(i, mut im)| {
            (im.note.numero, im.note.instant) = (i as u32, i as i128 * PAS);
            im
        })
        .collect();
    assert!(juger(&s).constats.iter().any(|c| c.genre == Genre::SautDePlace));
}

#[test]
fn deux_suites_se_comparent() {
    let (a, mut b) = (image(4), image(4));
    let e = comparer(&a, &b).unwrap();
    assert!(e.identique && e.meme_vue && e.pire == 0.0);
    Battement::au_milieu(&a, 0.05).unwrap().appliquer(&mut b);
    let e = comparer(&a, &b).unwrap();
    assert!(
        !e.identique && e.meme_vue && (0.03..0.05).contains(&e.pire),
        "{e:?}"
    );
    let (x, y, l, h) = e.zone;
    assert!(x + l >= 80 && x <= 112 && y + h >= 48 && y <= 80, "{e:?}");
    assert!(!comparer(&a, &image(5)).unwrap().meme_vue);
}
