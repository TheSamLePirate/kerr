//! Hôte sans écran : ni fenêtre, ni GPU, ni réseau.

mod j01;
mod trace;

use std::process::ExitCode;

use kerr_session::{EchecRelecture, IdSession, relire};

const USAGE: &str = "\
kerr-banc j01                    deux sessions entrelacées, relecture et réouverture de la partie J01
kerr-banc j01 --temoin-fautif    même contrôle avec un ordre altéré : il doit échouer
kerr-banc enregistrer <fichier> [--fautif]    archive de la partie J01
kerr-banc relire <fichier>       rejoue une archive et compare chaque point de contrôle
kerr-banc trace                  suit des ordres du geste à l'image, en temps virtuel";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let resultat = match args.as_slice() {
        ["j01"] => j01::controler(false),
        ["j01", "--temoin-fautif"] => j01::controler(true),
        ["enregistrer", fichier] => enregistrer(fichier, false),
        ["enregistrer", fichier, "--fautif"] => enregistrer(fichier, true),
        ["trace"] => trace::mesurer(600, 5, 2).map(|l| {
            let ms = |d: kerr_mesures::temps::Duree| d.en_secondes() * 1000.0;
            format!(
                "{} ordres suivis, médiane {:.3} ms, p95 {:.3} ms, max {:.3} ms (temps virtuel)",
                l.nombre,
                ms(l.mediane),
                ms(l.p95),
                ms(l.max)
            )
        }),
        ["relire", fichier] => std::fs::read(fichier)
            .map_err(|e| e.to_string())
            .and_then(|o| rejouer(&o)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    println!("hôte {} {}", std::env::consts::OS, std::env::consts::ARCH);
    match resultat {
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

fn enregistrer(fichier: &str, fautif: bool) -> Result<String, String> {
    let octets = j01::enregistrer(fautif)?;
    std::fs::write(fichier, &octets).map_err(|e| e.to_string())?;
    Ok(format!("{} octets écrits", octets.len()))
}

fn rejouer(octets: &[u8]) -> Result<String, String> {
    let c = relire(octets, IdSession(1), &j01::fabriques()).map_err(|e| match e {
        EchecRelecture::Divergence(d) => d.to_string(),
        autre => format!("{autre:?}"),
    })?;
    let fin = c.fin.depuis_origine().en_secondes();
    Ok(format!(
        "archive conforme : {} points de contrôle, {} ordres, {fin} s",
        c.controles, c.ordres
    ))
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Enregistrées une fois sur macOS ARM. Chaque hôte doit rendre le même verdict. Ne pas les régénérer.
    const SAINE: &[u8] = include_bytes!("../archives/j01-v1.kerr");
    const FAUTIVE: &[u8] = include_bytes!("../archives/j01-v1-fautive.kerr");

    #[test]
    fn la_partie_j01_est_identique_partout() {
        j01::controler(false).unwrap();
    }
    #[test]
    fn un_ordre_altere_est_detecte() {
        assert!(j01::controler(true).unwrap_err().contains("divergent"));
    }
    #[test]
    fn l_archive_d_un_autre_hote_est_conforme() {
        rejouer(SAINE).unwrap();
        assert_eq!(j01::enregistrer(false).unwrap(), SAINE);
    }
    #[test]
    fn la_divergence_volontaire_est_situee() {
        let e = rejouer(FAUTIVE).unwrap_err();
        assert!(
            e.starts_with("divergence entre 152 s et 1152 s, champ v0.x"),
            "{e}"
        );
    }
}
