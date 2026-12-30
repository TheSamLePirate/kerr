//! Registre fonctionnel : inventaire engendré, compléments et décisions tenus à la main.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::{Resultat, jeu, lire};

#[derive(Clone, Debug)]
pub struct Entree {
    pub id: String,
    pub libelle: String,
    pub source: String,
    /// Texte à retrouver à la ligne citée.
    pub repere: String,
}

impl Entree {
    pub fn famille(&self) -> &str {
        self.id.split_once('-').map_or(self.id.as_str(), |x| x.0)
    }
}

const CLASSEMENTS: [&str; 5] = [
    "conservation",
    "correction",
    "fusion",
    "remplacement",
    "suppression",
];

/// Une règle de décision. Le sélecteur est un identifiant, ou un préfixe terminé par `*`.
struct Decision {
    selecteur: String,
    classement: String,
    approuvee: bool,
}

struct Registre {
    entrees: Vec<Entree>,
    decisions: Vec<Decision>,
}

fn lignes(texte: &str) -> impl Iterator<Item = (usize, Vec<&str>)> {
    texte
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with('#') && !l.is_empty())
        .map(|(i, l)| (i + 1, l.split('\t').collect()))
}

fn charger(racine: &Path) -> Result<Registre, Vec<String>> {
    let mut fautes = Vec::new();
    let mut entrees = Vec::new();
    for fichier in ["inventaire.tsv", "complements.tsv"] {
        for (n, c) in lignes(&lire(&racine.join("registre").join(fichier))?) {
            match c.as_slice() {
                [id, libelle, source, repere] => entrees.push(Entree {
                    id: (*id).into(),
                    libelle: (*libelle).into(),
                    source: (*source).into(),
                    repere: (*repere).into(),
                }),
                _ => fautes.push(format!("{fichier}:{n} : 4 colonnes attendues, {} lues", c.len())),
            }
        }
    }
    let mut vus = BTreeSet::new();
    fautes.extend(
        entrees
            .iter()
            .filter(|e| !vus.insert(&e.id))
            .map(|e| format!("{} : identifiant en double", e.id)),
    );

    let mut decisions = Vec::new();
    for (n, c) in lignes(&lire(&racine.join("registre/decisions.tsv"))?) {
        let [selecteur, classement, jalons, statut, date, motif] = c.as_slice() else {
            fautes.push(format!(
                "decisions.tsv:{n} : 6 colonnes attendues, {} lues",
                c.len()
            ));
            continue;
        };
        let jalons_ok = jalons.split(',').all(|j| {
            j.strip_prefix('J')
                .and_then(|x| x.parse::<u8>().ok())
                .is_some_and(|x| x <= 17)
        });
        if !CLASSEMENTS.contains(classement) || !jalons_ok || date.len() != 10 || motif.is_empty() {
            fautes.push(format!(
                "decisions.tsv:{n} : classement, jalons, date ou motif invalide"
            ));
        }
        if !["propose", "approuve"].contains(statut) {
            fautes.push(format!("decisions.tsv:{n} : statut « {statut} » inconnu"));
        }
        let d = Decision {
            selecteur: (*selecteur).into(),
            classement: (*classement).into(),
            approuvee: *statut == "approuve",
        };
        if !entrees.iter().any(|e| vise(&d.selecteur, &e.id)) {
            fautes.push(format!(
                "decisions.tsv:{n} : « {selecteur} » ne vise aucune entrée"
            ));
        }
        decisions.push(d);
    }
    if fautes.is_empty() {
        Ok(Registre { entrees, decisions })
    } else {
        Err(fautes)
    }
}

fn vise(selecteur: &str, id: &str) -> bool {
    match selecteur.strip_suffix('*') {
        Some(prefixe) => id.starts_with(prefixe),
        None => selecteur == id,
    }
}

impl Registre {
    /// La règle la plus précise l'emporte : l'identifiant exact, puis le préfixe le plus long.
    fn decision(&self, id: &str) -> Option<&Decision> {
        self.decisions
            .iter()
            .filter(|d| vise(&d.selecteur, id))
            .max_by_key(|d| (!d.selecteur.ends_with('*'), d.selecteur.len()))
    }
}

/// `id  chemin::fonction  portée` : la fonction d'essai citée doit exister.
fn verifier_preuves(racine: &Path, r: &Registre) -> Result<usize, Vec<String>> {
    let (mut n, mut fautes) = (0, Vec::new());
    for (ligne, c) in lignes(&lire(&racine.join("registre/preuves.tsv"))?) {
        let [id, preuve, portee] = c.as_slice() else {
            fautes.push(format!("preuves.tsv:{ligne} : 3 colonnes attendues"));
            continue;
        };
        n += 1;
        if !r.entrees.iter().any(|e| e.id == *id) || portee.is_empty() {
            fautes.push(format!(
                "preuves.tsv:{ligne} : entrée {id} inconnue ou portée vide"
            ));
        }
        let existe = preuve.split_once("::").is_some_and(|(chemin, f)| {
            std::fs::read_to_string(racine.join(chemin)).is_ok_and(|t| t.contains(&format!("fn {f}(")))
        });
        if !existe {
            fautes.push(format!("preuves.tsv:{ligne} : {preuve} n'existe pas"));
        }
    }
    if fautes.is_empty() { Ok(n) } else { Err(fautes) }
}

pub fn verifier(racine: &Path, depot: Option<&Path>) -> Resultat {
    let r = charger(racine)?;
    let preuves = verifier_preuves(racine, &r)?;
    let mut rapport = String::from("famille   entrées  approuvées  proposées  sans décision\n");
    let mut familles: BTreeMap<&str, [usize; 4]> = BTreeMap::new();
    for e in &r.entrees {
        let c = familles.entry(e.famille()).or_default();
        c[0] += 1;
        c[r.decision(&e.id).map_or(3, |d| if d.approuvee { 1 } else { 2 })] += 1;
    }
    let mut total = [0; 4];
    for (f, c) in &familles {
        rapport.push_str(&format!(
            "{f:<8} {:>8} {:>11} {:>10} {:>14}\n",
            c[0], c[1], c[2], c[3]
        ));
        for i in 0..4 {
            total[i] += c[i];
        }
    }
    rapport.push_str(&format!(
        "{:<8} {:>8} {:>11} {:>10} {:>14}\n",
        "total", total[0], total[1], total[2], total[3]
    ));
    rapport.push_str(&format!("preuves liées : {preuves}"));
    if let Some(depot) = depot {
        let (lus, fautes) = jeu::confronter(depot, &r.entrees).map_err(|e| vec![e])?;
        if !fautes.is_empty() {
            return Err(fautes);
        }
        rapport.push_str(&format!("\n{lus} sources retrouvées dans le jeu gelé"));
    }
    Ok(rapport)
}

pub fn sortie_j00(racine: &Path) -> Resultat {
    let r = charger(racine)?;
    let ouvertes: Vec<_> = r
        .entrees
        .iter()
        .filter(|e| !r.decision(&e.id).is_some_and(|d| d.approuvee))
        .map(|e| {
            let etat = r
                .decision(&e.id)
                .map_or("sans décision", |d| d.classement.as_str());
            format!("{} ({etat}, à approuver) : {}", e.id, e.libelle)
        })
        .collect();
    if ouvertes.is_empty() {
        Ok("Registre J00 entièrement décidé".into())
    } else {
        Err(ouvertes)
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_regle_la_plus_precise_l_emporte() {
        let d = |s: &str, c: &str| Decision {
            selecteur: s.into(),
            classement: c.into(),
            approuvee: true,
        };
        let r = Registre {
            entrees: Vec::new(),
            decisions: vec![
                d("DG-10", "suppression"),
                d("DG-*", "correction"),
                d("DG-10*", "fusion"),
            ],
        };
        let c = |id| r.decision(id).map(|d| d.classement.as_str());
        assert_eq!(c("DG-10"), Some("suppression"));
        assert_eq!(c("DG-101"), Some("fusion"));
        assert_eq!(c("DG-2"), Some("correction"));
        assert_eq!(c("DL-8"), None);
    }
}
