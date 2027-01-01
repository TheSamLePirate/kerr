//! Un vrai film, par l'encodeur de ce Mac, puis relu boîte par boîte.
#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::time::Duration;

use kerr_film::{Ecrivain, Format, Pose, SONS};

const TAILLE: (u32, u32) = (320, 180);
const FORMAT: Format = Format {
    taille: TAILLE,
    cadence: 60,
    debit: 4_000_000,
};

fn fichier(nom: &str) -> PathBuf {
    let f = std::env::temp_dir().join(format!("kerr-film-{}-{nom}.mp4", std::process::id()));
    let _ = std::fs::remove_file(&f);
    f
}

/// Un carré clair qui avance sur un fond uni.
fn image(i: u32) -> Vec<u8> {
    let (l, h) = TAILLE;
    (0..l * h)
        .flat_map(|p| {
            let (x, y) = (p % l, p / l);
            let dedans = (x + l - i % l) % l < 40 && (70..110).contains(&y);
            if dedans {
                [240, 240, 240, 255]
            } else {
                [40, 90, 160, 255]
            }
        })
        .collect()
}

fn ecrire(e: &mut Ecrivain, i: u32, t: Duration) {
    // L'encodeur peut demander un instant ; il finit toujours par prendre l'image.
    for _ in 0..2000 {
        if e.poser(&image(i), 4 * TAILLE.0 as usize, t).unwrap() == Pose::Ecrite {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("encodeur jamais prêt");
}

/// Contenu des boîtes de ce chemin dans un MP4.
fn boites<'a>(o: &'a [u8], chemin: &[&[u8; 4]]) -> Vec<&'a [u8]> {
    let Some((nom, suite)) = chemin.split_first() else {
        return vec![o];
    };
    let (mut i, mut r) = (0, Vec::new());
    while i + 8 <= o.len() {
        let court = u32::from_be_bytes(o[i..i + 4].try_into().unwrap()) as usize;
        let (tete, n) = match court {
            1 => (
                16,
                u64::from_be_bytes(o[i + 8..i + 16].try_into().unwrap()) as usize,
            ),
            0 => (8, o.len() - i),
            n => (8, n),
        };
        assert!(n >= tete && i + n <= o.len(), "boîte abîmée");
        if o[i + 4..i + 8] == **nom {
            r.extend(boites(&o[i + tete..i + n], suite));
        }
        i += n;
    }
    r
}
fn mot(o: &[u8], i: usize) -> u32 {
    u32::from_be_bytes(o[i..i + 4].try_into().unwrap())
}

/// Durée de chaque image du film [s].
fn durees(o: &[u8]) -> Vec<f64> {
    durees_de(o, 0)
}
/// Durée de chaque échantillon d'une piste [s] : l'image, puis le son.
fn durees_de(o: &[u8], piste: usize) -> Vec<f64> {
    let media = [b"moov", b"trak", b"mdia"];
    let tete = boites(o, &[media[0], media[1], media[2], b"mdhd"])[piste];
    let echelle = f64::from(mot(tete, if tete[0] == 1 { 20 } else { 12 }));
    let t = boites(o, &[media[0], media[1], media[2], b"minf", b"stbl", b"stts"])[piste];
    (0..mot(t, 4) as usize)
        .flat_map(|i| {
            let d = f64::from(mot(t, 12 + 8 * i)) / echelle;
            std::iter::repeat_n(d, mot(t, 8 + 8 * i) as usize)
        })
        .collect()
}

/// Chaque image a sa durée vraie, même inégale, et aucune ne manque : ce que l'écran a montré.
#[test]
fn un_film_garde_chaque_image_et_sa_duree() {
    let f = fichier("durees");
    let mut e = Ecrivain::ouvrir(&f, FORMAT).unwrap();
    // Huit, seize ou trente-trois millisecondes, comme un jeu qui cherche son rythme.
    let voulues: Vec<f64> = (0..120)
        .map(|i| [1.0 / 120.0, 1.0 / 60.0, 1.0 / 30.0][i * i % 3])
        .collect();
    let mut t = 0.0;
    for (i, d) in voulues.iter().enumerate() {
        ecrire(&mut e, i as u32, Duration::from_secs_f64(t));
        t += d;
    }
    e.finir(Duration::from_secs_f64(t)).unwrap();
    let o = std::fs::read(&f).unwrap();
    let lues = durees(&o);
    assert_eq!(lues.len(), voulues.len());
    for (i, (a, b)) in lues.iter().zip(&voulues).enumerate() {
        assert!((a - b).abs() < 1e-4, "image {i} : {a} au lieu de {b}");
    }
    assert!(o.windows(4).any(|m| m == b"hvc1"), "pas du HEVC lisible partout");
    std::fs::remove_file(f).unwrap();
}

/// Le son va jusqu'au bout du film, à un paquet près, et rien ne s'y perd : chaque refus se redonne.
#[test]
fn un_film_a_sa_piste_sonore() {
    let f = fichier("son");
    let mut e = Ecrivain::ouvrir(&f, FORMAT).unwrap();
    assert!(e.poser_son(&[]).is_err() && e.poser_son(&[0.0; 3]).is_err());
    let par_image = SONS as usize / 60;
    for i in 0..120 {
        ecrire(&mut e, i, Duration::from_secs_f64(f64::from(i) / 60.0));
        // Un éclat d'une image sur trente, pour vérifier à l'œil et à l'oreille que les deux tombent ensemble.
        let s: Vec<f32> = (0..2 * par_image)
            .map(|k| {
                let t = (k / 2) as f32 / SONS as f32;
                if i % 30 == 0 {
                    0.5 * (t * 6283.2).sin()
                } else {
                    0.0
                }
            })
            .collect();
        while e.poser_son(&s).unwrap() == Pose::Refusee {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    e.finir(Duration::from_secs(2)).unwrap();
    let o = std::fs::read(&f).unwrap();
    assert_eq!(boites(&o, &[b"moov", b"trak"]).len(), 2);
    assert_eq!(durees(&o).len(), 120);
    let son: f64 = durees_de(&o, 1).iter().sum();
    assert!((1.99..2.1).contains(&son), "{son} s de son");
    assert!(o.windows(4).any(|m| m == b"mp4a"));
    std::fs::remove_file(f).unwrap();
}

#[test]
fn la_place_libre_se_lit() {
    let n = kerr_film::place_libre(&std::env::temp_dir()).unwrap();
    assert!(n > 1 << 20 && n < 1 << 50, "{n}");
    assert_eq!(kerr_film::place_libre(&fichier("absent")), None);
}

#[test]
fn un_mauvais_usage_est_refuse() {
    let f = fichier("refus");
    for (taille, cadence, debit) in [
        ((321, 180), 60, 4_000_000),
        ((0, 180), 60, 4_000_000),
        ((9000, 180), 60, 4_000_000),
        (TAILLE, 0, 4_000_000),
        (TAILLE, 60, 10),
    ] {
        assert!(
            Ecrivain::ouvrir(
                &f,
                Format {
                    taille,
                    cadence,
                    debit
                }
            )
            .is_err()
        );
    }
    let ailleurs = f.with_file_name("dossier-absent").join("x.mp4");
    assert!(Ecrivain::ouvrir(&ailleurs, FORMAT).is_err());
    assert!(
        Ecrivain::ouvrir(&f, FORMAT)
            .unwrap()
            .finir(Duration::from_secs(1))
            .is_err()
    );
    let _ = std::fs::remove_file(&f);

    let mut e = Ecrivain::ouvrir(&f, FORMAT).unwrap();
    assert!(
        Ecrivain::ouvrir(&f, FORMAT).is_err(),
        "un film n'en écrase pas un autre"
    );
    ecrire(&mut e, 0, Duration::from_millis(20));
    // Trop petite, puis au même instant, puis avant.
    assert!(
        e.poser(&[0; 64], 4 * TAILLE.0 as usize, Duration::from_millis(40))
            .is_err()
    );
    assert!(
        e.poser(&image(1), 4 * TAILLE.0 as usize, Duration::from_millis(20))
            .is_err()
    );
    assert!(
        e.poser(&image(1), 4 * TAILLE.0 as usize, Duration::from_millis(10))
            .is_err()
    );
    ecrire(&mut e, 1, Duration::from_millis(40));
    e.finir(Duration::ZERO).unwrap();
    std::fs::remove_file(f).unwrap();
}
