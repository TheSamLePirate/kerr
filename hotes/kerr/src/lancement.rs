//! Options de la ligne de commande et lancement.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kerr_jeu::parcours::{self, Parcours};
use kerr_jeu::vue::Vue;
use kerr_langue::Langue;
use kerr_rendu::cartes::Finesse;
use kerr_rendu::reglages::Reglages;

pub struct Options {
    pub scene: String,
    pub contenu: PathBuf,
    pub sauvegardes: PathBuf,
    pub finesse: Finesse,
    pub taille: Option<(u32, u32)>,
    /// Fenêtre toujours devant les autres : une image cachée ne se mesure pas.
    pub devant: bool,
    /// Images préparées d'avance. Avec une seule, processeur et GPU s'attendent, l'horloge du GPU ralentit et l'image
    /// arrive plus tard qu'avec deux : 37 à 61 ms après le geste contre 20 à 43, mesuré sur M1 Max.
    pub avance: u32,
    pub parcours: Parcours,
    /// Vue notée à rouvrir, à la place du départ de la scène.
    pub vue: Option<Vue>,
    pub releve: Option<PathBuf>,
    /// Volume demandé, en centièmes. Sans lui, un test n'ouvre pas la carte son.
    pub son: Option<u8>,
    /// Langue demandée. Sinon, celle que le joueur a choisie, ou celle du système.
    pub langue: Option<Langue>,
    /// Rien n'a été demandé : le jeu s'ouvre sur son accueil.
    pub accueil: bool,
}

/// À côté du programme pour un paquet, sinon dans le dépôt pendant le développement.
fn contenu_par_defaut() -> PathBuf {
    let voisin = std::env::current_exe()
        .ok()
        .and_then(|e| Some(e.parent()?.join("contenu")))
        .filter(|d| d.join("scenes").is_dir());
    voisin.unwrap_or_else(|| "contenu".into())
}

fn sauvegardes_par_defaut() -> PathBuf {
    let variable = |n: &str| std::env::var_os(n).map(PathBuf::from);
    let base = if cfg!(windows) {
        variable("APPDATA")
    } else {
        variable("HOME").map(|h| h.join("Library/Application Support"))
    };
    base.unwrap_or_default().join("Kerr")
}

fn lire_options(args: &[String]) -> Result<Options, String> {
    let mut o = Options {
        scene: "terre-lune".into(),
        contenu: contenu_par_defaut(),
        sauvegardes: sauvegardes_par_defaut(),
        finesse: Finesse::Haute,
        taille: None,
        devant: false,
        avance: 2,
        parcours: Parcours::default(),
        vue: None,
        releve: None,
        son: None,
        langue: None,
        accueil: true,
    };
    for a in args {
        let Some((k, v)) = a.split_once('=') else {
            if a.ends_with(".txt") {
                let t = std::fs::read_to_string(a).map_err(|e| format!("{a} : {e}"))?;
                let v = Vue::lire(&t).map_err(|e| format!("{a} : {e}"))?;
                o.scene.clone_from(&v.scene);
                // La même image demande la même fenêtre.
                o.taille = o.taille.or_else(|| {
                    let (l, h) = v.note("taille")?.split_once('x')?;
                    Some((l.parse().ok()?, h.parse().ok()?))
                });
                o.vue = Some(v);
                o.accueil = false;
                continue;
            }
            o.scene = a.clone();
            o.accueil = false;
            continue;
        };
        match k {
            "contenu" => o.contenu = v.into(),
            "sauvegardes" => o.sauvegardes = v.into(),
            "finesse" => {
                o.finesse = match v {
                    "haute" => Finesse::Haute,
                    "moyenne" => Finesse::Moyenne,
                    "basse" => Finesse::Basse,
                    _ => return Err(format!("finesse inconnue : {v}")),
                }
            }
            "taille" => {
                let lue = v
                    .split_once('x')
                    .and_then(|(l, h)| Some((l.parse().ok()?, h.parse().ok()?)));
                o.taille = Some(lue.ok_or("taille=1920x1080 attendu")?);
            }
            "parcours" => {
                let t = std::fs::read_to_string(Path::new(v)).map_err(|e| format!("{v} : {e}"))?;
                o.parcours = parcours::lire(&t, &|cle, valeur| Reglages::default().poser(cle, valeur))?;
                o.accueil = false;
            }
            "devant" => o.devant = v == "oui",
            "avance" => {
                o.avance = match v {
                    "1" => 1,
                    "2" => 2,
                    _ => return Err("avance=1 ou avance=2 attendu".into()),
                }
            }
            "son" => o.son = Some(crate::son::Son::lire(v).ok_or("son=0 à son=100 attendu")?),
            "langue" => o.langue = Some(Langue::lire(v).ok_or("langue=fr ou langue=en attendu")?),
            "releve" => o.releve = Some(v.into()),
            _ => return Err(format!("clé inconnue : {k}")),
        }
    }
    Ok(o)
}

pub fn lancer() -> ExitCode {
    let _eveil = crate::veille::rester_eveille();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match lire_options(&args).and_then(crate::application::executer) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}
