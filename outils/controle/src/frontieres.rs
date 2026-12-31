//! Dépendances autorisées entre paquets (plan 01, J01.1). Tout ce qui n'est pas écrit ici est refusé.

use std::path::Path;
use std::process::Command;

use crate::Resultat;

/// Paquets du noyau : leurs dépendances directes, internes et externes.
const AUTORISEES: &[(&str, &[&str])] = &[
    ("kerr-mesures", &["libm"]),
    ("kerr-monde", &["kerr-mesures"]),
    ("kerr-session", &["kerr-mesures"]),
    ("kerr-hote", &["kerr-contenu", "kerr-mesures", "kerr-services"]),
    // Le rendu ignore la session et la simulation : il reçoit un cliché et des contenus décodés.
    (
        "kerr-rendu",
        &[
            "fontdue",
            "kerr-contenu",
            "kerr-mesures",
            "kerr-vue",
            "pollster",
            "wgpu",
        ],
    ),
    (
        "kerr-contenu",
        &["flate2", "kerr-mesures", "kerr-monde", "toml", "zune-jpeg"],
    ),
    // Le jeu sans fenêtre : ni GPU, ni fils, ni horloge.
    (
        "kerr-jeu",
        &[
            "kerr-contenu",
            "kerr-mesures",
            "kerr-monde",
            "kerr-session",
            "kerr-vue",
        ],
    ),
    // La vue lit le monde. Ni la session, ni le GPU.
    ("kerr-vue", &["kerr-mesures", "kerr-monde"]),
    ("kerr-services", &["kerr-mesures"]),
    ("kerr-simulation", &["kerr-mesures", "kerr-session"]),
    (
        "kerr-banc",
        &[
            "kerr-mesures",
            "kerr-monde",
            "kerr-services",
            "kerr-session",
            "kerr-simulation",
        ],
    ),
    ("kerr-sonde", &["kerr-rendu"]),
    // L'application : aucune famille d'appareil, aucun service en ligne.
    (
        "kerr",
        &[
            "kerr-contenu",
            "kerr-hote",
            "kerr-jeu",
            "kerr-mesures",
            "kerr-rendu",
            "kerr-services",
            "kerr-session",
            "kerr-vue",
            // Mac seulement : dire au système que le jeu travaille en temps réel.
            "objc2-foundation",
            "png",
            "wgpu",
            "winit",
        ],
    ),
    (
        "kerr-capture",
        &[
            "kerr-contenu",
            "kerr-hote",
            "kerr-jeu",
            "kerr-mesures",
            "kerr-monde",
            "kerr-rendu",
            "kerr-session",
            "kerr-suite",
            "kerr-vue",
            "png",
            "wgpu",
        ],
    ),
    // Suites d'images des outils. Le jeu n'en dépend pas.
    ("kerr-suite", &["exr", "kerr-mesures", "kerr-vue"]),
    // L'examen ne dessine rien : il se passe de carte graphique et de file d'attente.
    ("kerr-examen", &["kerr-mesures", "kerr-suite", "png"]),
    ("kerr-controle", &["kerr-contenu", "kerr-mesures"]),
];

pub fn verifier(racine: &Path) -> Resultat {
    let sortie = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(racine)
        .args([
            "tree",
            "--workspace",
            "--edges",
            "normal,build",
            "--depth",
            "1",
            "--prefix",
            "depth",
        ])
        .args(["--format", " {p}", "--target", "all", "--locked"])
        .output()
        .map_err(|e| vec![e.to_string()])?;
    if !sortie.status.success() {
        return Err(vec![String::from_utf8_lossy(&sortie.stderr).into_owned()]);
    }
    controler(&String::from_utf8_lossy(&sortie.stdout))
}

fn controler(arbre: &str) -> Resultat {
    let (mut courant, mut vus, mut fautes) = ("", 0, Vec::new());
    for l in arbre.lines() {
        let mut mots = l.split_whitespace();
        let (Some(rang), Some(nom)) = (mots.next(), mots.next()) else {
            continue;
        };
        if rang == "0" {
            courant = nom;
            vus += 1;
            if !AUTORISEES.iter().any(|a| a.0 == nom) {
                fautes.push(format!("{nom} : paquet sans frontière déclarée"));
            }
        } else if AUTORISEES.iter().any(|a| a.0 == courant && !a.1.contains(&nom)) {
            fautes.push(format!("{courant} dépend de {nom}, ce n'est pas autorisé"));
        }
    }
    if vus != AUTORISEES.len() {
        fautes.push(format!("{} paquets déclarés, {vus} trouvés", AUTORISEES.len()));
    }
    if fautes.is_empty() {
        Ok(format!("{vus} paquets, frontières respectées"))
    } else {
        Err(fautes)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    const SAIN: &str = "0 kerr-mesures v0\n1 libm v0\n\n0 kerr-monde v0\n1 kerr-mesures v0\n\n0 kerr-session v0\n1 kerr-mesures v0\n\n0 kerr-hote v0\n\n0 kerr-rendu v0\n\n0 kerr-services v0\n\n0 kerr-sonde v0\n\n0 kerr-simulation v0\n\n0 kerr-banc v0\n\n0 kerr-capture v0\n\n0 kerr-contenu v0\n\n0 kerr-vue v0\n\n0 kerr-jeu v0\n\n0 kerr v0\n\n0 kerr-suite v0\n\n0 kerr-examen v0\n\n0 kerr-controle v0\n";

    #[test]
    fn un_import_interdit_est_vu() {
        assert!(controler(SAIN).is_ok());
        let fautif = SAIN.replace("0 kerr-session v0\n", "0 kerr-session v0\n1 kerr-simulation v0\n");
        assert_eq!(controler(&fautif).unwrap_err().len(), 1);
        assert!(controler(&SAIN.replace("0 kerr-banc v0", "0 kerr-moteur v0")).is_err());
        assert!(controler("").is_err());
    }
}
