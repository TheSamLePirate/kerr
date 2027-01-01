//! Tout se mesure sur les échantillons : aucun essai ne se fait entendre.

use super::*;

const F: f32 = 48_000.0;
const SOL: Etat = Etat {
    air: 1.0,
    vitesse: 0.0,
    hauteur: 2.0,
    volume: 1.0,
    interface: 1.0,
};

/// Son d'un état tenu, à deux voix, une fois installé.
fn tenir(e: Etat, secondes: f32, f: f32) -> Vec<f32> {
    let c = Arc::new(Consignes::default());
    c.donner(&e);
    let mut t = Table::new(c, f);
    t.remplir(&mut vec![0.0; 2 * (1.5 * f) as usize], 2);
    let mut s = vec![0.0; 2 * (secondes * f) as usize];
    t.remplir(&mut s, 2);
    s
}
fn decibels(s: &[f32]) -> f32 {
    let p = s.iter().map(|x| f64::from(x * x)).sum::<f64>() / s.len() as f64;
    10.0 * (p.max(1e-20) as f32).log10()
}
/// Hauteur moyenne du spectre, par le nombre de passages à zéro de la voix de gauche.
fn hauteur(s: &[f32], f: f32) -> f32 {
    let g: Vec<f32> = s.iter().step_by(2).copied().collect();
    let n = g.windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count();
    n as f32 * 0.5 * f / g.len() as f32
}

#[test]
fn le_vide_est_muet() {
    for e in [
        Etat {
            air: 0.0,
            vitesse: 340.0,
            ..SOL
        },
        Etat {
            volume: 0.0,
            vitesse: 340.0,
            ..SOL
        },
    ] {
        let s = tenir(e, 1.0, F);
        assert!(s.iter().all(|x| *x == 0.0), "{e:?} : {} dB", decibels(&s));
    }
}

/// Plus vite, plus fort et plus aigu. Plus haut dans l'air rare, plus doux.
#[test]
fn le_vent_dit_la_vitesse_et_l_air() {
    let s: Vec<_> = [0.0, 20.0, 60.0, 150.0, 340.0]
        .map(|vitesse| tenir(Etat { vitesse, ..SOL }, 6.0, F))
        .into();
    let forces: Vec<f32> = s.iter().map(|s| decibels(s)).collect();
    let hauteurs: Vec<f32> = s.iter().map(|s| hauteur(s, F)).collect();
    assert!(forces.windows(2).all(|w| w[1] > w[0] + 2.0), "{forces:?}");
    assert!(hauteurs.windows(2).all(|w| w[1] > w[0]), "{hauteurs:?}");
    // Une brise ne couvre pas une conversation, le plein vent ne sature pas.
    assert!((-56.0..-38.0).contains(&forces[0]), "{forces:?}");
    assert!((-24.0..-9.0).contains(&forces[4]), "{forces:?}");
    let rare = tenir(
        Etat {
            air: 0.1,
            vitesse: 150.0,
            ..SOL
        },
        6.0,
        F,
    );
    assert!(decibels(&rare) < forces[3] - 4.0);
}

/// Le spectre descend sans creux : deux couches nées du même bruit s'annulaient, et laissaient un trou de 15 dB.
#[test]
fn le_vent_n_a_pas_de_creux() {
    for vitesse in [0.0, 40.0, 200.0] {
        let s = tenir(Etat { vitesse, ..SOL }, 12.0, F);
        let bandes: Vec<f32> = (0..19)
            .map(|i| {
                let (mut b, mut c) = (Bande::default(), Bande::default());
                let h = 80.0 * 2.0_f32.powf(i as f32 / 3.0);
                b.regler(h, 8.0, F);
                c.regler(h, 8.0, F);
                let n: Vec<f32> = s
                    .iter()
                    .step_by(2)
                    .map(|x| c.passer(b.passer(*x).milieu).milieu)
                    .collect();
                decibels(&n[F as usize / 4..])
            })
            .collect();
        for (i, w) in bandes.windows(3).enumerate() {
            let creux = 0.5 * (w[0] + w[2]) - w[1];
            assert!(creux < 1.5, "{vitesse} m/s, bande {i} : {creux} dans {bandes:?}");
        }
    }
}

/// Une consigne qui change d'un coup ne claque pas.
#[test]
fn rien_ne_claque() {
    let plus_grand_saut = |s: &[f32]| {
        s.chunks(2)
            .zip(s[2..].chunks(2))
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0, f32::max)
    };
    let fort = Etat {
        vitesse: 200.0,
        ..SOL
    };
    let tenu = plus_grand_saut(&tenir(fort, 3.0, F));
    let c = Arc::new(Consignes::default());
    c.donner(&fort);
    let mut t = Table::new(Arc::clone(&c), F);
    let mut s = vec![0.0; 2 * F as usize * 4];
    for (i, bloc) in s.chunks_mut(2 * 512).enumerate() {
        // Tout change toutes les 50 images de son : arrêt, reprise, vide, air.
        c.donner(&match i / 50 % 4 {
            0 => fort,
            1 => Etat { volume: 0.0, ..fort },
            2 => Etat { air: 0.0, ..fort },
            _ => SOL,
        });
        t.remplir(bloc, 2);
    }
    let change = plus_grand_saut(&s);
    assert!(change < 1.35 * tenu, "{change} contre {tenu}");
}

#[test]
fn rien_ne_sature_ni_ne_deraille() {
    let mut h = Hasard::new(7);
    for f in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let c = Arc::new(Consignes::default());
        let mut t = Table::new(Arc::clone(&c), f);
        for i in 0..400 {
            let mut tirer = |x: f32| x * (1.2 * h.entre_zero_et_un() - 0.1);
            c.donner(&Etat {
                air: tirer(1.5),
                vitesse: if i % 9 == 0 { f32::NAN } else { tirer(1e5) },
                hauteur: tirer(1e6),
                volume: tirer(1.0),
                interface: 1.0,
            });
            c.signaler([Signal::Passer, Signal::Valider, Signal::Prevenir][i % 3]);
            // Tailles de tampon quelconques, même plus petites qu'un pas.
            let mut s = vec![9.0; 2 * (1 + i * 37 % 1500)];
            t.remplir(&mut s, 2);
            assert!(s.iter().all(|x| x.abs() <= PLAFOND), "{f} Hz, {i}");
        }
    }
}

/// Le vent entoure : les deux oreilles n'entendent pas la même chose, et rien ne pousse la membrane d'un côté.
#[test]
fn le_vent_entoure() {
    let s = tenir(Etat { vitesse: 60.0, ..SOL }, 20.0, F);
    let (mut gd, mut gg, mut dd, mut m) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for c in s.chunks(2) {
        let (g, d) = (f64::from(c[0]), f64::from(c[1]));
        (gd, gg, dd, m) = (gd + g * d, gg + g * g, dd + d * d, m + g);
    }
    let ressemblance = gd / (gg * dd).sqrt();
    assert!(ressemblance.abs() < 0.2, "{ressemblance}");
    let n = s.len() as f64 / 2.0;
    assert!((m / n).abs() < 0.1 * (gg / n).sqrt());
}

/// Les sons d'interface s'entendent même dans le vide, s'éteignent, et se ressemblent quel que soit l'appareil.
#[test]
fn les_signaux_s_entendent_puis_se_taisent() {
    let muet = Etat { air: 0.0, ..SOL };
    for (signal, attendue) in [(Signal::Passer, 1180.0), (Signal::Prevenir, 320.0)] {
        for f in [44_100.0, 96_000.0] {
            let c = Arc::new(Consignes::default());
            c.donner(&muet);
            let mut t = Table::new(Arc::clone(&c), f);
            let mut s = vec![0.0; 2 * f as usize / 2];
            t.remplir(&mut s, 2);
            assert_eq!(decibels(&s), decibels(&[0.0]));
            // Une rafale de demandes n'en fait qu'une.
            for _ in 0..10 {
                c.signaler(signal);
            }
            t.remplir(&mut s, 2);
            let debut = &s[..2 * (0.06 * f) as usize];
            assert!(
                (-40.0..-18.0).contains(&decibels(debut)),
                "{signal:?} {}",
                decibels(debut)
            );
            let h = hauteur(debut, f);
            assert!((h - attendue).abs() < 0.08 * attendue, "{signal:?} {h}");
            s.resize(4 * f as usize, 0.0);
            t.remplir(&mut s, 2);
            t.remplir(&mut s, 2);
            assert!(s.iter().all(|x| *x == 0.0), "{signal:?}");
        }
    }
}

#[test]
fn toutes_les_cartes_sont_servies() {
    let c = Arc::new(Consignes::default());
    c.donner(&Etat {
        vitesse: 100.0,
        ..SOL
    });
    for voix in [1, 2, 6, 8] {
        let mut t = Table::new(Arc::clone(&c), F);
        let mut s = vec![9.0; voix * 24_000];
        t.remplir(&mut s, voix);
        for (i, x) in s.iter().enumerate() {
            assert!(
                if i % voix < 2 {
                    x.abs() <= PLAFOND
                } else {
                    *x == 0.0
                },
                "{voix} voix"
            );
        }
        assert!(s.iter().any(|x| x.abs() > 1e-3));
    }
    Table::new(c, F).remplir(&mut [], 0);
}

/// Pour l'oreille, à la main : de l'orbite au sol en vingt secondes, dans `target/ecarts/descente.f32`, deux voix à 48 kHz.
#[test]
#[ignore = "écrit un fichier à écouter"]
fn ecrire_une_descente() {
    let c = Arc::new(Consignes::default());
    let mut t = Table::new(Arc::clone(&c), F);
    let mut s = vec![0.0; 2 * F as usize * 24];
    for (i, bloc) in s.chunks_mut(960).enumerate() {
        let u = (i as f32 * 480.0 / F / 20.0).min(1.0);
        let h = 200_000.0 * (1.0 - u).powi(3) + 2.0;
        c.donner(&Etat {
            air: (-h / 8500.0).exp(),
            vitesse: 30_000.0 * (1.0 - u) * (1.0 - u),
            hauteur: h,
            ..SOL
        });
        t.remplir(bloc, 2);
    }
    let dossier = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/ecarts");
    std::fs::create_dir_all(dossier).unwrap();
    let o: Vec<u8> = s.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(format!("{dossier}/descente.f32"), o).unwrap();
}
