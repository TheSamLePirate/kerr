//! Lecture seule de l'ancien jeu, toujours à la révision gelée.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

use crate::GEL;
use crate::registre::Entree;

fn git(depot: &Path, args: &[&str]) -> Result<String, String> {
    let s = Command::new("git")
        .arg("-C")
        .arg(depot)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if s.status.success() {
        Ok(String::from_utf8_lossy(&s.stdout).into_owned())
    } else {
        Err(format!(
            "git {args:?} : {}",
            String::from_utf8_lossy(&s.stderr).trim()
        ))
    }
}

/// Chaque entrée doit exister à la ligne citée. Chaque essai du jeu doit figurer au registre.
pub fn confronter(depot: &Path, entrees: &[Entree]) -> Result<(usize, Vec<String>), String> {
    let chemins: BTreeSet<String> = git(depot, &["ls-tree", "-r", "-t", "--name-only", GEL])?
        .lines()
        .map(str::to_owned)
        .collect();
    let mut textes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let (mut lus, mut fautes) = (0, Vec::new());
    for e in entrees
        .iter()
        // « kerr: » : un défaut né dans ce dépôt, que l'ancien jeu ne connaît pas.
        .filter(|e| {
            !["local:", "git:", "kerr:"]
                .iter()
                .any(|p| e.source.starts_with(p))
        })
    {
        lus += 1;
        let (chemin, ligne) = e.source.split_once("#L").unwrap_or((&e.source, ""));
        if !chemins.contains(chemin) {
            fautes.push(format!("{} : {chemin} absent à la révision gelée", e.id));
            continue;
        }
        if ligne.is_empty() {
            continue;
        }
        if !textes.contains_key(chemin) {
            let t = git(depot, &["show", &format!("{GEL}:{chemin}")])?;
            textes.insert(chemin.to_owned(), t.lines().map(str::to_owned).collect());
        }
        let n: usize = ligne.parse().map_err(|_| format!("{} : ligne {ligne}", e.id))?;
        if !declare(&textes[chemin], n, &e.repere) {
            fautes.push(format!("{} : « {} » introuvable en {}", e.id, e.repere, e.source));
        }
    }
    let connus: BTreeSet<&str> = entrees
        .iter()
        .filter(|e| e.famille() == "TST")
        .map(|e| e.source.as_str())
        .collect();
    for c in chemins
        .iter()
        .filter(|c| c.starts_with("tests/") && c.ends_with("test.ts"))
    {
        // Les essais propres à l'invité Linux sont exclus du périmètre, leur nom le dit.
        let invite = c.contains("obc") || c.contains("unkernel");
        if !connus.contains(c.as_str()) && !invite {
            fautes.push(format!("{c} : essai du jeu absent du registre"));
        }
    }
    Ok((lus, fautes))
}

/// Le repère figure à la ligne citée ou dans les trois suivantes (ouverture d'objet, commentaires). Une clé
/// calculée (`[SOHO_SCENE]: {`) ne porte pas son texte : la ligne suffit.
fn declare(lignes: &[String], n: usize, repere: &str) -> bool {
    let extrait = n
        .checked_sub(1)
        .and_then(|i| lignes.get(i..(i + 4).min(lignes.len())))
        .unwrap_or_default();
    let Some(premiere) = extrait.first().map(|l| l.trim()).filter(|l| !l.is_empty()) else {
        return false;
    };
    premiere.starts_with('[') || extrait.join("\n").replace('\\', "").contains(repere)
}

#[cfg(test)]
mod essais {
    use super::declare;

    #[test]
    fn un_repere_deplace_est_vu() {
        let l: Vec<String> = [
            "a: 1,",
            "",
            "{",
            "// note",
            "id: \"vue\",",
            "[CLE]: {",
            "\"Mont \\\"Blanc\\\"\": {}",
        ]
        .map(String::from)
        .into();
        assert!(declare(&l, 3, "vue") && declare(&l, 6, "Titre calculé") && declare(&l, 7, "Mont \"Blanc\""));
        assert!(
            !declare(&l, 1, "Blanc")
                && !declare(&l, 2, "vue")
                && !declare(&l, 0, "a")
                && !declare(&l, 99, "a")
        );
    }
}
