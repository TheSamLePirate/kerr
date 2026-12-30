//! Sonde graphique : dit quel adaptateur tourne vraiment et s'il rend les résultats attendus.
//!
//!     kerr-sonde              matériel
//!     kerr-sonde --logiciel   rendu logiciel du système (WARP sous Windows)
//!
//! Code 0 : conforme. 1 : écart. 3 : rien n'a été exécuté, faute d'adaptateur ou de capacités.

use std::process::ExitCode;

use kerr_rendu::epreuves::{self, Echec};
use kerr_rendu::peripherique::{Adaptateur, ErreurGpu, Peripherique};

fn main() -> ExitCode {
    let choix = match std::env::args().nth(1).as_deref() {
        None => Adaptateur::Materiel,
        Some("--logiciel") => Adaptateur::Logiciel,
        Some(_) => {
            eprintln!("usage : kerr-sonde [--logiciel]");
            return ExitCode::from(2);
        }
    };
    println!("hôte {} {}", std::env::consts::OS, std::env::consts::ARCH);
    let p = match Peripherique::ouvrir(choix) {
        Ok(p) => p,
        Err(e @ (ErreurGpu::AucunAdaptateur(_) | ErreurGpu::CapacitesManquantes(_))) => {
            eprintln!("NON EXÉCUTÉ : {e}");
            return ExitCode::from(3);
        }
        Err(e) => {
            eprintln!("✗ ouverture : {e}");
            return ExitCode::FAILURE;
        }
    };
    println!("{}", p.fiche());
    let mut echecs = 0;
    let mut noter = |nom: &str, r: Result<(), Echec>| match r {
        Ok(()) => println!("✓ {nom}"),
        Err(e) => {
            echecs += 1;
            match e {
                Echec::Ecart(d) => println!("✗ {nom} : {d}"),
                Echec::Gpu(e) => println!("✗ {nom} : {e}"),
            }
        }
    };
    for e in &epreuves::EPREUVES {
        noter(e.nom, e.juger(&p));
    }
    noter("shader invalide refusé proprement", epreuves::shader_invalide(&p));
    noter(
        "perte du périphérique puis reprise",
        epreuves::perte_et_reprise(p, || Peripherique::ouvrir(choix)),
    );
    if echecs == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
