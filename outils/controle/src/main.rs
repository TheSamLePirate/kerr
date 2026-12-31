//! Contrôles du projet, lancés depuis la racine.
//!
//!     kerr-controle importer <plan-rust>          inventaire.tsv depuis les annexes A à J
//!     kerr-controle verifier [--jeu <dépôt>]      registre cohérent, et conforme au jeu gelé
//!     kerr-controle sortie-j00                    échoue tant qu'une entrée n'a pas de décision approuvée
//!     kerr-controle frontieres                    dépendances entre paquets autorisées
//!     kerr-controle file                          tout script qui dessine passe par la file du labo
//!     kerr-controle origines                      provenance de chaque fichier de contenu/
//!     kerr-controle licences <cible>              avis des bibliothèques liées au programme
//!     kerr-controle paquet <scène,scène…> <programme> <dossier neuf>     tout ce qu'il faut à ces scènes, rien d'autre

mod file;
mod frontieres;
mod importer;
mod jeu;
mod licences;
mod origines;
mod paquet;
mod registre;

use std::path::Path;
use std::process::ExitCode;

/// Révision gelée de l'ancien jeu (docs/J00-GEL.md).
pub const GEL: &str = "f38338a4e5891f6877e8a7b2fa0b1c4dde2173bf";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let racine = Path::new(".");
    let resultat = match args.as_slice() {
        ["importer", plan] => importer::importer(Path::new(plan), racine),
        ["verifier"] => registre::verifier(racine, None),
        ["verifier", "--jeu", depot] => registre::verifier(racine, Some(Path::new(depot))),
        ["sortie-j00"] => registre::sortie_j00(racine),
        ["frontieres"] => frontieres::verifier(racine),
        ["file"] => file::verifier(racine),
        ["origines"] => origines::verifier(racine),
        ["licences", cible] => licences::rassembler(racine, cible),
        ["paquet", scene, programme, dossier] => {
            paquet::faire(racine, scene, Path::new(programme), Path::new(dossier))
        }
        _ => Err(vec![
            "usage : importer <plan> | verifier [--jeu <dépôt>] | sortie-j00 | frontieres | file | origines | paquet <scène> <programme> <dossier>".into(),
        ]),
    };
    match resultat {
        Ok(rapport) => {
            println!("{rapport}");
            ExitCode::SUCCESS
        }
        Err(fautes) => {
            for f in fautes.iter().take(40) {
                eprintln!("✗ {f}");
            }
            if fautes.len() > 40 {
                eprintln!("… et {} autres", fautes.len() - 40);
            }
            ExitCode::FAILURE
        }
    }
}

pub type Resultat = Result<String, Vec<String>>;

pub fn lire(chemin: &Path) -> Result<String, Vec<String>> {
    std::fs::read_to_string(chemin).map_err(|e| vec![format!("{} : {e}", chemin.display())])
}
