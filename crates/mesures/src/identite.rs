//! Identités persistantes (noms avec espace de noms) et références d'exécution (index et génération).

use core::fmt;

/// Nom stable d'une entité, d'un auteur ou d'un contenu : `espace:chemin`, en minuscules ASCII.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Nom(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NomInvalide(pub String);

impl Nom {
    pub const LONGUEUR_MAX: usize = 128;

    pub fn new(texte: &str) -> Result<Self, NomInvalide> {
        let segment = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.'))
        };
        let valide = texte.len() <= Self::LONGUEUR_MAX
            && texte
                .split_once(':')
                .is_some_and(|(e, c)| segment(e) && c.split('/').all(segment));
        if valide {
            Ok(Self(texte.to_owned()))
        } else {
            Err(NomInvalide(texte.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Nom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Numéro d'époque d'un état. Une réponse préparée pour une génération passée est refusée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Generation(pub u64);

impl Generation {
    pub fn suivante(self) -> Self {
        Self(self.0 + 1)
    }
}

/// Référence compacte vers une case d'[`Arene`]. Périmée dès que la case est libérée.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reference {
    case: u32,
    generation: u32,
}

/// Stockage à cases réutilisables. Une référence retirée ne désigne jamais le nouvel occupant.
#[derive(Clone, Debug)]
pub struct Arene<T> {
    cases: Vec<(u32, Option<T>)>,
    libres: Vec<u32>,
}

impl<T> Default for Arene<T> {
    fn default() -> Self {
        Self {
            cases: Vec::new(),
            libres: Vec::new(),
        }
    }
}

impl<T> Arene<T> {
    pub fn inserer(&mut self, valeur: T) -> Reference {
        if let Some(case) = self.libres.pop() {
            let c = &mut self.cases[case as usize];
            c.1 = Some(valeur);
            return Reference {
                case,
                generation: c.0,
            };
        }
        let case = u32::try_from(self.cases.len()).expect("arène : plus de 2^32 cases");
        self.cases.push((0, Some(valeur)));
        Reference { case, generation: 0 }
    }

    pub fn retirer(&mut self, r: Reference) -> Option<T> {
        let c = self
            .cases
            .get_mut(r.case as usize)
            .filter(|c| c.0 == r.generation)?;
        let valeur = c.1.take()?;
        // Une case dont le compteur est épuisé n'est jamais réutilisée : aucune référence ne peut revivre.
        if let Some(g) = c.0.checked_add(1) {
            c.0 = g;
            self.libres.push(r.case);
        }
        Some(valeur)
    }

    pub fn lire(&self, r: Reference) -> Option<&T> {
        self.cases
            .get(r.case as usize)
            .filter(|c| c.0 == r.generation)?
            .1
            .as_ref()
    }

    pub fn modifier(&mut self, r: Reference) -> Option<&mut T> {
        self.cases
            .get_mut(r.case as usize)
            .filter(|c| c.0 == r.generation)?
            .1
            .as_mut()
    }

    pub fn nombre(&self) -> usize {
        self.cases.iter().filter(|c| c.1.is_some()).count()
    }
}
