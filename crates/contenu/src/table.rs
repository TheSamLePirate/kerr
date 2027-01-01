//! Lecture stricte d'une table TOML : chaque clé est attendue, typée, bornée, et nommée dans l'erreur.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use kerr_langue::Titre;
use toml::{Table, Value};

use crate::{ErreurContenu, erreur};

pub(crate) struct Cles<'a> {
    pub lieu: String,
    table: &'a Table,
    lues: RefCell<BTreeSet<String>>,
}

impl<'a> Cles<'a> {
    pub fn new(lieu: impl Into<String>, table: &'a Table) -> Self {
        Self {
            lieu: lieu.into(),
            table,
            lues: RefCell::default(),
        }
    }
    pub fn sous(&self, cle: &str) -> String {
        format!("{}.{cle}", self.lieu)
    }
    pub fn valeur(&self, cle: &str) -> Option<&'a Value> {
        self.lues.borrow_mut().insert(cle.to_owned());
        self.table.get(cle)
    }
    fn exiger(&self, cle: &str) -> Result<&'a Value, ErreurContenu> {
        match self.valeur(cle) {
            Some(v) => Ok(v),
            None => erreur(&self.sous(cle), "clé absente"),
        }
    }
    pub fn texte(&self, cle: &str) -> Result<&'a str, ErreurContenu> {
        match self.exiger(cle)?.as_str() {
            Some(t) if !t.trim().is_empty() => Ok(t),
            _ => erreur(&self.sous(cle), "texte attendu"),
        }
    }
    /// « Toulon », pareil dans toutes les langues, ou { fr = "Terre", en = "Earth" }.
    pub fn titre(&self, cle: &str) -> Result<Titre, ErreurContenu> {
        if !matches!(self.exiger(cle)?, Value::Table(_)) {
            return self.texte(cle).map(Titre::partout);
        }
        let t = self.table(cle)?;
        let titre = Titre::nouveau(t.texte("fr")?, t.texte("en")?);
        t.finir()?;
        Ok(titre)
    }
    /// Chemin d'une ressource, relatif à la racine des contenus, qui ne peut pas en sortir.
    pub fn chemin(&self, cle: &str) -> Result<String, ErreurContenu> {
        self.verifier_chemin(cle, self.texte(cle)?)
    }
    fn verifier_chemin(&self, cle: &str, t: &str) -> Result<String, ErreurContenu> {
        let sain = t.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c))
        });
        if sain {
            Ok(t.to_owned())
        } else {
            erreur(&self.sous(cle), format!("chemin refusé « {t} »"))
        }
    }
    pub fn chemin_facultatif(&self, cle: &str) -> Result<Option<String>, ErreurContenu> {
        self.valeur(cle).map(|_| self.chemin(cle)).transpose()
    }
    /// Aucun, un seul ou une liste de chemins.
    pub fn chemins(&self, cle: &str) -> Result<Vec<String>, ErreurContenu> {
        let Some(Value::Array(liste)) = self.valeur(cle) else {
            return Ok(self.chemin_facultatif(cle)?.into_iter().collect());
        };
        liste
            .iter()
            .map(|v| match v.as_str() {
                Some(t) => self.verifier_chemin(cle, t),
                None => erreur(&self.sous(cle), "chemin attendu"),
            })
            .collect()
    }
    pub fn reel(&self, cle: &str, bornes: RangeInclusive<f64>) -> Result<f64, ErreurContenu> {
        nombre(&self.sous(cle), self.exiger(cle)?, &bornes)
    }
    pub fn entier(&self, cle: &str) -> Result<i64, ErreurContenu> {
        match self.exiger(cle)?.as_integer() {
            Some(n) => Ok(n),
            None => erreur(&self.sous(cle), "entier attendu"),
        }
    }
    pub fn booleen(&self, cle: &str) -> Result<bool, ErreurContenu> {
        match self.exiger(cle)?.as_bool() {
            Some(b) => Ok(b),
            None => erreur(&self.sous(cle), "vrai ou faux attendu"),
        }
    }
    pub fn triplet(&self, cle: &str, bornes: RangeInclusive<f64>) -> Result<[f64; 3], ErreurContenu> {
        let lieu = self.sous(cle);
        let Some([a, b, c]) = self.exiger(cle)?.as_array().map(Vec::as_slice) else {
            return erreur(&lieu, "trois nombres attendus");
        };
        Ok([
            nombre(&lieu, a, &bornes)?,
            nombre(&lieu, b, &bornes)?,
            nombre(&lieu, c, &bornes)?,
        ])
    }
    pub fn table(&self, cle: &str) -> Result<Cles<'a>, ErreurContenu> {
        match self.exiger(cle)?.as_table() {
            Some(t) => Ok(Cles::new(self.sous(cle), t)),
            None => erreur(&self.sous(cle), "table attendue"),
        }
    }
    /// À appeler une fois tout lu : une clé que personne n'a demandée est une faute.
    pub fn finir(self) -> Result<(), ErreurContenu> {
        let lues = self.lues.borrow();
        match self.table.keys().find(|k| !lues.contains(*k)) {
            Some(k) => erreur(&self.sous(k), "clé inconnue"),
            None => Ok(()),
        }
    }
}

fn nombre(lieu: &str, v: &Value, bornes: &RangeInclusive<f64>) -> Result<f64, ErreurContenu> {
    match v.as_float().or_else(|| v.as_integer().map(|n| n as f64)) {
        Some(x) if bornes.contains(&x) => Ok(x),
        Some(x) => erreur(lieu, format!("{x} hors de {} à {}", bornes.start(), bornes.end())),
        None => erreur(lieu, "nombre attendu"),
    }
}

/// `dessus` complète et remplace `dessous`. Une liste de tables nommées se fusionne par `nom`.
pub(crate) fn fusionner(dessous: &mut Table, dessus: Table) {
    for (cle, v) in dessus {
        match (dessous.get_mut(&cle), v) {
            // Un titre se remplace entier : sinon, la langue oubliée garderait celui de la base.
            (_, v) if cle == "titre" => {
                dessous.insert(cle, v);
            }
            (Some(Value::Table(a)), Value::Table(b)) => fusionner(a, b),
            (Some(Value::Array(a)), Value::Array(b)) if nommees(a) && nommees(&b) => {
                for t in b {
                    let place = a.iter_mut().find(|x| x.get("nom") == t.get("nom"));
                    match (place, t) {
                        (Some(Value::Table(x)), Value::Table(t)) => fusionner(x, t),
                        (_, t) => a.push(t),
                    }
                }
            }
            (_, v) => {
                dessous.insert(cle, v);
            }
        }
    }
}

fn nommees(l: &[Value]) -> bool {
    l.iter().all(|v| v.get("nom").is_some())
}
