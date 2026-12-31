//! Sur les Mac du labo, tout ce qui dessine attend son tour dans la file commune (demande de Sam, 31 décembre 2026).
//! Sur le Mac mini, les copies aussi.

use std::path::Path;

use crate::{Resultat, lire};

/// Ce qui ouvre une fenêtre ou se sert du GPU, dans un script.
const DESSINS: [&str; 6] = [
    "kerr-capture",
    "kerr-sonde",
    "\"$programme\"",
    "/paquet/kerr\" \"$scene\"",
    "release/kerr ",
    "cargo run -p kerr ",
];

fn dessine(ligne: &str) -> bool {
    let construit = ["cargo build", "--no-run", "paquet \"$scenes\""];
    if construit.iter().any(|c| ligne.contains(c)) {
        return false;
    }
    // Tout l'atelier contient le moteur, sauf si on l'écarte.
    let essais = ligne.contains("cargo test")
        && !ligne.contains("--exclude kerr-rendu")
        && (ligne.contains("--workspace") || ligne.contains("kerr-rendu"));
    essais || DESSINS.iter().any(|d| ligne.contains(d))
}

/// Lignes d'un script qui dessinent avant tout appel à la file.
fn fautes(nom: &str, script: &str) -> Vec<String> {
    let mut fautes = Vec::new();
    for (i, ligne) in script.lines().enumerate() {
        let ligne = ligne.trim();
        if ligne.starts_with('#') {
            continue;
        }
        if ligne.contains("file.sh\"") || ligne.contains("outils/file.sh") {
            // Le script entier est repris dans la file, ou cette seule ligne y passe.
            if ligne.starts_with("exec ") {
                break;
            }
            continue;
        }
        if ligne.contains("kerr-mini") {
            fautes.push(format!(
                "{nom}:{} touche au Mac mini sans mini.sh : {ligne}",
                i + 1
            ));
        }
        if dessine(ligne) {
            fautes.push(format!("{nom}:{} dessine hors de la file : {ligne}", i + 1));
        }
    }
    fautes
}

pub fn verifier(racine: &Path) -> Resultat {
    let mut noms = vec!["verifier.sh".to_owned(), ".githooks/pre-commit".to_owned()];
    let dossier = std::fs::read_dir(racine.join("outils")).map_err(|e| vec![e.to_string()])?;
    for f in dossier.filter_map(Result::ok) {
        let nom = f.file_name().to_string_lossy().into_owned();
        if nom.ends_with(".sh") && nom != "file.sh" && nom != "mini.sh" {
            noms.push(format!("outils/{nom}"));
        }
    }
    let mut trouvees = Vec::new();
    for nom in &noms {
        trouvees.extend(fautes(nom, &lire(&racine.join(nom))?));
    }
    if trouvees.is_empty() {
        Ok(format!("{} scripts, aucun dessin hors de la file", noms.len()))
    } else {
        Err(trouvees)
    }
}

#[cfg(test)]
mod essais {
    use super::fautes;

    #[test]
    fn un_dessin_hors_de_la_file_est_vu() {
        let entier =
            "exec sh \"$(dirname \"$0\")/file.sh\" \"mesure\" 5 -- sh \"$0\" \"$@\"\n\"$programme\" terre\n";
        assert!(fautes("sain", entier).is_empty());
        assert_eq!(fautes("fautif", "\"$programme\" terre\n").len(), 1);
        // Un passage par la file ne couvre que sa propre ligne.
        let ligne = "sh outils/file.sh \"x\" 2 -- cargo test -p kerr-rendu\n";
        assert!(fautes("sain", ligne).is_empty());
        let suite = format!("{ligne}cargo test --workspace\n");
        assert_eq!(fautes("fautif", &suite).len(), 1);
    }

    #[test]
    fn compiler_ou_ecarter_le_moteur_reste_permis() {
        for sain in [
            "cargo test --workspace --exclude kerr-rendu",
            "cargo test -p kerr-rendu --no-run",
            "cargo build --release -p kerr-capture",
            "# target/release/kerr terre-lune",
        ] {
            assert!(fautes("sain", sain).is_empty(), "{sain}");
        }
        for fautif in [
            "cargo test -p kerr-rendu",
            "target/release/kerr-capture terre a.png",
            "rsync -a contenu kerr-mini:kerr-rust/",
        ] {
            assert_eq!(fautes("fautif", fautif).len(), 1, "{fautif}");
        }
    }
}
