//! `outils/reference.sh` ne garde que les relevés complets. Un faux programme joue chaque accident.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

const PHASES: [&str; 5] = [
    "terre-entière",
    "terre-proche",
    "voyage",
    "lune-rasante",
    "terre-depuis-la-lune",
];

/// Rend vrai si le relevé de ce programme est gardé.
fn garde(nom: &str, programme: &str) -> bool {
    let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let d = std::env::temp_dir().join(format!("kerr-reference-{}-{nom}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("kerr");
    std::fs::write(&f, format!("#!/bin/sh\n{programme}\n")).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    let sortie = Command::new("sh")
        .arg(racine.join("outils/reference.sh"))
        .args([&f, &d.join("sortie")])
        // Déjà « dans la file » : rien ne se dessine ici.
        .env("KERR_LAB_RUN", "essai")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&d).unwrap();
    sortie.status.success()
}

fn bilans(phases: &[&str]) -> String {
    phases
        .iter()
        .map(|p| {
            format!(
                "echo '[{p}]'\necho '1200 images, 60.0 par seconde'\necho 'période : médiane 16.67 ms'\necho 'images manquées à 60 par seconde : 0 (0.00 %)'\n"
            )
        })
        .collect()
}

#[test]
fn seul_un_releve_complet_est_garde() {
    let tout = bilans(&PHASES);
    assert!(garde("complet", &tout));
    assert!(!garde("deux-phases", &bilans(&PHASES[..2])));
    for (i, nom) in PHASES.iter().enumerate() {
        let mut phases = PHASES.to_vec();
        phases.remove(i);
        assert!(!garde("une-manque", &bilans(&phases)), "sans {nom}");
    }
    assert!(!garde("sort-en-erreur", &format!("{tout}exit 3")));
    assert!(!garde(
        "carte-perdue",
        &format!("echo 'périphérique perdu (Unknown), reprise'\n{tout}")
    ));
    assert!(!garde(
        "phase-vide",
        &format!(
            "{}echo '[terre-depuis-la-lune]'\necho 'aucune image montrée'\n",
            bilans(&PHASES[..4])
        )
    ));
}
