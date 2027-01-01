//! Avis des bibliothèques liées au programme : leurs textes de licence, réunis dans un seul fichier du paquet.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Bibliothèques publiées sans texte de licence dans leur archive : le texte vient de leur dépôt. Toutes sont sous MIT.
/// Une nouvelle venue doit être regardée avant d'entrer ici.
fn texte_du_depot(nom: &str) -> Option<&'static str> {
    match nom {
        // Même dépôt que les autres objc2.
        "block2" | "dispatch2" | "objc-sys" => Some(include_str!("../licences/objc2.txt")),
        n if n.starts_with("objc2") => Some(include_str!("../licences/objc2.txt")),
        "dasp_sample" => Some(include_str!("../licences/dasp.txt")),
        "dispatch" => Some(include_str!("../licences/dispatch.txt")),
        "profiling" => Some(include_str!("../licences/profiling.txt")),
        _ => None,
    }
}

/// `cible` : triplet de la machine qui fera tourner le programme.
pub fn rassembler(racine: &Path, cible: &str) -> Result<String, Vec<String>> {
    let sortie = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(racine)
        .args([
            "tree", "-p", "kerr", "--edges", "normal", "--prefix", "none", "--locked",
        ])
        .args(["--target", cible, "--format", "{p}|{l}|{r}"])
        .output()
        .map_err(|e| vec![e.to_string()])?;
    if !sortie.status.success() {
        return Err(vec![String::from_utf8_lossy(&sortie.stderr).into_owned()]);
    }
    let maison = std::env::var_os("CARGO_HOME").map_or_else(
        || {
            let foyer = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
            PathBuf::from(foyer.unwrap_or_default()).join(".cargo")
        },
        PathBuf::from,
    );
    let sources: Vec<PathBuf> = std::fs::read_dir(maison.join("registry/src"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    let mut fautes = Vec::new();
    // Un même texte sert souvent à plusieurs bibliothèques : il n'est écrit qu'une fois.
    let mut textes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let arbre = String::from_utf8_lossy(&sortie.stdout);
    let mut lignes: Vec<&str> = arbre.lines().map(|l| l.trim_end_matches(" (*)")).collect();
    lignes.sort_unstable();
    lignes.dedup();
    for l in lignes {
        let mut champs = l.split('|');
        let (Some(paquet), Some(licence)) = (champs.next(), champs.next()) else {
            continue;
        };
        let mut mots = paquet.split_whitespace();
        let (Some(nom), Some(version)) = (mots.next(), mots.next()) else {
            continue;
        };
        // Les paquets du projet sont sous sa propre licence.
        if nom.starts_with("kerr") {
            continue;
        }
        let dossier = format!("{nom}-{}", version.trim_start_matches('v'));
        let qui = format!("{nom} {version}, {licence}");
        let mut trouves = sources
            .iter()
            .map(|s| s.join(&dossier))
            .find(|d| d.is_dir())
            .map(|d| lire_textes(&d))
            .unwrap_or_default();
        if trouves.is_empty() {
            trouves.extend(texte_du_depot(nom).map(String::from));
        }
        if trouves.is_empty() {
            fautes.push(format!("{qui} : aucun texte de licence trouvé"));
        }
        for t in trouves {
            textes.entry(t).or_default().push(qui.clone());
        }
    }
    if !fautes.is_empty() {
        return Err(fautes);
    }
    let mut r = String::from("Bibliothèques liées à ce programme, et leurs licences.\n");
    for (texte, qui) in textes {
        r += &format!("\n{}\n{}\n\n{}\n", "=".repeat(80), qui.join("\n"), texte.trim());
    }
    Ok(r)
}

fn lire_textes(dossier: &Path) -> Vec<String> {
    let mut t = Vec::new();
    let mut a_voir = vec![dossier.to_owned()];
    for sous in ["LICENSES", "licenses", "license"] {
        a_voir.push(dossier.join(sous));
    }
    for d in a_voir {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let nom = e.file_name().to_string_lossy().to_uppercase();
            let utile = [
                "LICENSE",
                "LICENCE",
                "COPYING",
                "NOTICE",
                "COPYRIGHT",
                "UNLICENSE",
            ]
            .iter()
            .any(|p| nom.starts_with(p))
                || e.path().parent().is_some_and(|p| p != dossier);
            if utile
                && e.path().is_file()
                && let Ok(x) = std::fs::read_to_string(e.path())
            {
                t.push(x.replace("\r\n", "\n"));
            }
        }
    }
    t
}
