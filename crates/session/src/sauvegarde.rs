//! Sauvegarde et réouverture d'une session.
//!
//! La lecture construit une session neuve : la partie en cours n'est touchée que si l'hôte la remplace. Une entité
//! que cette version ne sait pas lire est mise de côté, intacte, et réécrite telle quelle.
//!
//! Non conservés : les droits (l'hôte les accorde), les axes tenus (personne ne tient plus rien), le gel, le journal.

use std::collections::BTreeMap;
use std::sync::Arc;

use kerr_mesures::identite::{Generation, Nom};
use kerr_mesures::temps::{DateUtc, Duree, Instant, Simulation};
use kerr_mesures::unite::Unite;

use crate::contribution::Contribution;
use crate::document::{Champ, ErreurDocument};
use crate::horloge::Regime;
use crate::ordre::{Action, Attendu, Auteur, Canal, IdOrdre, IdSession, Issue, Ordre, Quand, Valeur};
use crate::session::{ErreurEntite, Session};

/// État enregistré d'une contribution : son genre, la version de son schéma et ses champs.
#[derive(Clone, Debug, PartialEq)]
pub struct Bloc {
    pub genre: &'static str,
    pub version: u32,
    pub champs: Champ,
}

/// Relit un genre. Reçoit la version écrite, à convertir si elle est ancienne. `None` : version inconnue ou contenu
/// invalide.
pub type Fabrique = fn(version: u32, champs: &Champ) -> Option<Box<dyn Contribution>>;

/// Genres que cet hôte sait relire.
pub type Fabriques = BTreeMap<&'static str, Fabrique>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotifAbsence {
    GenreInconnu,
    /// Le genre est connu, pas ce contenu : version plus récente ou valeurs invalides.
    Illisible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurSauvegarde {
    Document(ErreurDocument),
    /// Le document est intact, mais ce n'est pas une session lisible.
    Contenu,
}

/// Session rouverte, et ce qui n'a pas pu l'être. L'hôte décide quoi en faire avant de jouer.
pub struct Ouverture {
    pub session: Session,
    pub absentes: BTreeMap<Nom, MotifAbsence>,
}

impl Session {
    pub fn sauvegarder(&self) -> Vec<u8> {
        self.document().encoder()
    }

    /// L'état à enregistrer, à placer seul ou dans un document plus grand.
    pub fn document(&self) -> Champ {
        let h = &self.horloge;
        let mut entites = self.absentes.clone();
        for (nom, c) in &self.entites {
            let b = c.sauver();
            let bloc = Champ::objet([
                ("genre", Champ::Texte(b.genre.into())),
                ("version", Champ::Entier(b.version.into())),
                ("champs", b.champs),
            ]);
            entites.insert(nom.clone(), bloc);
        }
        let differes = self
            .differes
            .iter()
            .map(|((t, _), o)| Champ::objet([("a", instant(*t)), ("ordre", ecrire_ordre(o))]));
        let numeros = self.sorts.keys().map(|a| {
            Champ::objet([
                ("auteur", ecrire_auteur(a)),
                ("suivant", Champ::Entier(self.prochain_numero(a).into())),
            ])
        });
        Champ::objet([
            ("contenu", Champ::Texte("session".into())),
            ("epoque", Champ::Entier(h.epoque.depuis_origine().en_flicks())),
            ("accepte", instant(h.accepte)),
            ("pause", Champ::Booleen(h.pause)),
            ("regime", Champ::Entier(h.regime.en_milliemes().into())),
            ("monde", Champ::Entier(self.monde.0.into())),
            ("autorite", Champ::Entier(self.autorite.0.into())),
            (
                "entites",
                Champ::Objet(entites.into_iter().map(|(n, c)| (n.to_string(), c)).collect()),
            ),
            ("differes", Champ::Liste(differes.collect())),
            ("numeros", Champ::Liste(numeros.collect())),
        ])
    }

    pub fn ouvrir(
        octets: &[u8],
        id: IdSession,
        fabriques: &Fabriques,
    ) -> Result<Ouverture, ErreurSauvegarde> {
        let d = Champ::decoder(octets).map_err(ErreurSauvegarde::Document)?;
        Self::depuis_document(&d, id, fabriques)
    }

    /// Inverse de [`Session::document`].
    pub fn depuis_document(
        d: &Champ,
        id: IdSession,
        fabriques: &Fabriques,
    ) -> Result<Ouverture, ErreurSauvegarde> {
        lire_session(d, id, fabriques).ok_or(ErreurSauvegarde::Contenu)
    }

    /// Entités conservées sans être lues.
    pub fn absentes(&self) -> impl Iterator<Item = &Nom> {
        self.absentes.keys()
    }

    /// Abandonne définitivement une entité illisible, pour libérer son nom. C'est un choix du joueur.
    pub fn abandonner_absente(&mut self, nom: &Nom) -> Result<(), ErreurEntite> {
        self.absentes.remove(nom).map(|_| ()).ok_or(ErreurEntite::Absente)
    }
}

pub(crate) fn lire_session(d: &Champ, id: IdSession, fabriques: &Fabriques) -> Option<Ouverture> {
    if d.texte("contenu")? != "session" {
        return None;
    }
    let accepte = lire_instant(d, "accepte").filter(|t| *t >= Instant::ORIGINE)?;
    let mut s = Session::new(id, Instant::new(Duree::flicks(d.entier("epoque")?)));
    s.horloge.accepte = accepte;
    s.horloge.pause = d.booleen("pause")?;
    s.horloge.regime = Regime::milliemes(d.entier("regime")?)?;
    s.monde = Generation(d.entier("monde")?);
    s.autorite = Generation(d.entier("autorite")?);

    let mut absentes = BTreeMap::new();
    let Champ::Objet(entites) = d.lire("entites")? else {
        return None;
    };
    for (nom, bloc) in entites {
        let nom = Nom::new(nom).ok()?;
        let lue = match fabriques.get(bloc.texte("genre")?) {
            None => Err(MotifAbsence::GenreInconnu),
            Some(f) => f(bloc.entier("version")?, bloc.lire("champs")?).ok_or(MotifAbsence::Illisible),
        };
        match lue {
            Ok(c) => {
                s.entites.insert(nom, c);
            }
            Err(motif) => {
                s.absentes.insert(nom.clone(), bloc.clone());
                absentes.insert(nom, motif);
            }
        }
    }

    let Champ::Liste(numeros) = d.lire("numeros")? else {
        return None;
    };
    for n in numeros {
        // Les anciens résultats sont oubliés : aucun de leurs numéros ne peut resservir.
        let suivant: u64 = n.entier("suivant")?;
        s.sorts
            .entry(lire_auteur(n.lire("auteur")?)?)
            .or_default()
            .plancher = suivant.checked_sub(1);
    }
    let Champ::Liste(differes) = d.lire("differes")? else {
        return None;
    };
    for x in differes {
        let t = lire_instant(x, "a").filter(|t| *t > accepte)?;
        let ordre = Arc::new(lire_ordre(x.lire("ordre")?, id)?);
        let sorts = s.sorts.entry(ordre.id.auteur.clone()).or_default();
        sorts
            .connus
            .insert(ordre.id.numero, (ordre.empreinte(), Issue::Differe { a: t }));
        s.differes.insert((t, s.sequence), ordre);
        s.sequence += 1;
    }
    Some(Ouverture { session: s, absentes })
}

pub(crate) fn instant(t: Instant<Simulation>) -> Champ {
    Champ::Entier(t.depuis_origine().en_flicks())
}
pub(crate) fn lire_instant(c: &Champ, nom: &str) -> Option<Instant<Simulation>> {
    c.entier(nom).map(|n| Instant::new(Duree::flicks(n)))
}

// Ces noms sont écrits dans les fichiers : ils ne changent plus.
const CANAUX: [(Canal, &str); 4] = [
    (Canal::Joueur, "joueur"),
    (Canal::Crew, "crew"),
    (Canal::Tars, "tars"),
    (Canal::Automatisation, "automatisation"),
];

pub(crate) fn ecrire_auteur(a: &Auteur) -> Champ {
    let canal = CANAUX.iter().find(|c| c.0 == a.canal).map_or("", |c| c.1);
    Champ::objet([
        ("canal", Champ::Texte(canal.into())),
        ("nom", Champ::Texte(a.nom.to_string())),
    ])
}
pub(crate) fn lire_auteur(c: &Champ) -> Option<Auteur> {
    let canal = c.texte("canal")?;
    let canal = CANAUX.iter().find(|x| x.1 == canal)?.0;
    Some(Auteur {
        canal,
        nom: Nom::new(c.texte("nom")?).ok()?,
    })
}

pub(crate) fn ecrire_ordre(o: &Ordre) -> Champ {
    let generation = |g: Option<Generation>| g.map_or(Champ::Booleen(false), |g| Champ::Entier(g.0.into()));
    let actions = o.actions.iter().map(|a| {
        let arguments = a
            .arguments
            .iter()
            .map(|(n, v)| (n.clone(), ecrire_valeur(v)))
            .collect();
        Champ::objet([
            ("cible", Champ::Texte(a.cible.to_string())),
            ("nom", Champ::Texte(a.nom.clone())),
            ("version", Champ::Entier(a.version.into())),
            ("arguments", Champ::Objet(arguments)),
        ])
    });
    Champ::objet([
        ("auteur", ecrire_auteur(&o.id.auteur)),
        ("numero", Champ::Entier(o.id.numero.into())),
        ("actions", Champ::Liste(actions.collect())),
        (
            "quand",
            if let Quand::A(t) = o.quand {
                instant(t)
            } else {
                Champ::Booleen(false)
            },
        ),
        ("expire", o.expire.map_or(Champ::Booleen(false), instant)),
        ("monde", generation(o.attendu.monde)),
        ("autorite", generation(o.attendu.autorite)),
    ])
}

/// `Some(None)` si le champ dit « absent », `None` s'il est invalide.
fn option<T: TryFrom<i128>>(c: &Champ, nom: &str) -> Option<Option<T>> {
    match c.lire(nom)? {
        Champ::Booleen(false) => Some(None),
        _ => c.entier(nom).map(Some),
    }
}

pub(crate) fn lire_ordre(c: &Champ, session: IdSession) -> Option<Ordre> {
    let Champ::Liste(actions) = c.lire("actions")? else {
        return None;
    };
    let lire_action = |a: &Champ| {
        let Champ::Objet(arguments) = a.lire("arguments")? else {
            return None;
        };
        Some(Action {
            cible: Nom::new(a.texte("cible")?).ok()?,
            nom: a.texte("nom")?.to_owned(),
            version: a.entier("version")?,
            arguments: arguments
                .iter()
                .map(|(n, v)| Some((n.clone(), lire_valeur(v)?)))
                .collect::<Option<_>>()?,
        })
    };
    let a = |n: Option<i128>| n.map(|n| Instant::new(Duree::flicks(n)));
    Some(Ordre {
        id: IdOrdre {
            auteur: lire_auteur(c.lire("auteur")?)?,
            numero: c.entier("numero")?,
        },
        session,
        actions: actions.iter().map(lire_action).collect::<Option<_>>()?,
        quand: a(option(c, "quand")?).map_or(Quand::Maintenant, Quand::A),
        expire: a(option(c, "expire")?),
        attendu: Attendu {
            monde: option(c, "monde")?.map(Generation),
            autorite: option(c, "autorite")?.map(Generation),
        },
    })
}

fn ecrire_valeur(v: &Valeur) -> Champ {
    match v {
        Valeur::Nombre(x, u) => Champ::objet([
            ("nombre", Champ::Reel(*x)),
            ("unite", Champ::Texte(u.symbole().into())),
        ]),
        Valeur::Texte(t) => Champ::Texte(t.clone()),
        Valeur::Booleen(b) => Champ::Booleen(*b),
        Valeur::Date(d) => {
            let (civil, fraction) = d.champs();
            let civil = civil.into_iter().map(|n| Champ::Entier(n.into())).collect();
            Champ::objet([
                ("date", Champ::Liste(civil)),
                ("fraction", Champ::Entier(fraction.into())),
            ])
        }
    }
}
fn lire_valeur(c: &Champ) -> Option<Valeur> {
    Some(match c {
        Champ::Texte(t) => Valeur::Texte(t.clone()),
        Champ::Booleen(b) => Valeur::Booleen(*b),
        Champ::Objet(o) if o.contains_key("nombre") => {
            Valeur::Nombre(c.reel("nombre")?, Unite::depuis_symbole(c.texte("unite")?)?)
        }
        Champ::Objet(_) => {
            let Champ::Liste(l) = c.lire("date")? else {
                return None;
            };
            let n = |i: usize| match l.get(i) {
                Some(Champ::Entier(n)) => i32::try_from(*n).ok(),
                _ => None,
            };
            let o = |i| n(i).and_then(|n| u8::try_from(n).ok());
            let d = DateUtc::new(n(0)?, o(1)?, o(2)?, o(3)?, o(4)?, o(5)?).ok()?;
            Valeur::Date(d.avec_fraction(c.entier("fraction")?).ok()?)
        }
        _ => return None,
    })
}
