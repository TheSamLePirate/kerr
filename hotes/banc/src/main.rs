//! Hôte sans écran : ni fenêtre, ni GPU, ni réseau.
//!
//!     kerr-banc j01                   deux sessions entrelacées jouent la partie J01, puis comparaison
//!     kerr-banc j01 --temoin-fautif   même contrôle avec un ordre altéré : il doit échouer

mod j01;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let fautif = match args.as_slice() {
        ["j01"] => false,
        ["j01", "--temoin-fautif"] => true,
        _ => {
            eprintln!("usage : kerr-banc j01 [--temoin-fautif]");
            return ExitCode::from(2);
        }
    };
    println!("hôte {} {}", std::env::consts::OS, std::env::consts::ARCH);
    match j01::controler(fautif) {
        Ok(rapport) => {
            println!("{rapport}");
            ExitCode::SUCCESS
        }
        Err(ecart) => {
            eprintln!("✗ {ecart}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod essais {
    #[test]
    fn la_partie_j01_est_identique_partout() {
        crate::j01::controler(false).unwrap();
    }
    #[test]
    fn un_ordre_altere_est_detecte() {
        assert!(crate::j01::controler(true).unwrap_err().contains("divergent"));
    }
}
