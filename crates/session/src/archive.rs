//! Archive de relecture : un départ, ce qui a été accepté, et des points de contrôle.
//!
//! Elle se rejoue sur une autre machine ou une autre version. Une divergence est située entre deux points de
//! contrôle et nommée par son premier champ.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use kerr_mesures::releve::Releve;
use kerr_mesures::temps::{Instant, Simulation};

use crate::catalogue::Permission;
use crate::document::Champ;
use crate::journal::{Evenement, Lacune, Nature};
use crate::ordre::IdSession;
use crate::refus::Refus;
use crate::sauvegarde::{
    ErreurSauvegarde, Fabriques, ecrire_auteur, ecrire_ordre, instant, lire_auteur, lire_instant, lire_ordre,
    lire_session,
};
use crate::session::Session;

/// Éléments au plus : une archive de laboratoire reste bornée en mémoire.
const ELEMENTS_MAX: usize = 1 << 20;

// Ces noms sont écrits dans les fichiers : ils ne changent plus.
const PERMISSIONS: [(Permission, &str); 4] = [
    (Permission::Temps, "temps"),
    (Permission::Monde, "monde"),
    (Permission::Pilotage, "pilotage"),
    (Permission::Securite, "securite"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurEnregistrement {
    /// Le journal a perdu des événements : appeler [`Enregistreur::suivre`] plus souvent.
    Lacune(Lacune),
    /// Une entité a été ajoutée ou retirée : commencer une nouvelle archive.
    EntitesModifiees,
    Pleine,
}

/// Suit une session et construit son archive.
pub struct Enregistreur {
    depart: Champ,
    lu: u64,
    suite: Vec<Champ>,
}

impl Enregistreur {
    pub fn new(s: &Session) -> Self {
        // Les droits et les axes tenus ne sont pas dans une sauvegarde : ils ouvrent la suite.
        let t = s.instant();
        let droits = s.droits.iter().map(|(a, p)| droits(t, a, p));
        let axes =
            s.axes.par_rang().into_iter().map(|(cible, axe, auteur, valeur)| {
                tenu(t, ecrire_auteur(&auteur), cible.as_str(), axe, valeur)
            });
        Self {
            depart: s.document(),
            lu: s.journal().suivant(),
            suite: droits.chain(axes).collect(),
        }
    }

    /// Recopie les événements parus depuis le dernier appel. À appeler à chaque image.
    pub fn suivre(&mut self, s: &Session) -> Result<(), ErreurEnregistrement> {
        for e in s
            .journal()
            .depuis(self.lu)
            .map_err(ErreurEnregistrement::Lacune)?
        {
            if let Some(c) = ecrire_evenement(e)? {
                self.ajouter(c)?;
            }
            self.lu = e.numero + 1;
        }
        Ok(())
    }

    /// Point de contrôle : l'état accepté complet, champ par champ.
    pub fn controler(&mut self, s: &Session) -> Result<(), ErreurEnregistrement> {
        self.suivre(s)?;
        let mut r = Releve::default();
        s.decrire(&mut r);
        let champs =
            r.0.into_iter()
                .map(|(nom, v)| Champ::Liste(vec![Champ::Texte(nom), Champ::Texte(hexadecimal(&v))]));
        self.ajouter(element(
            "controle",
            s.instant(),
            [("champs", Champ::Liste(champs.collect()))],
        ))
    }

    /// Pose le dernier point de contrôle et rend le fichier.
    pub fn clore(mut self, s: &Session) -> Result<Vec<u8>, ErreurEnregistrement> {
        self.controler(s)?;
        let archive = Champ::objet([
            ("contenu", Champ::Texte("archive".into())),
            ("depart", self.depart),
            ("suite", Champ::Liste(self.suite)),
        ]);
        Ok(archive.encoder())
    }

    fn ajouter(&mut self, c: Champ) -> Result<(), ErreurEnregistrement> {
        if self.suite.len() >= ELEMENTS_MAX {
            return Err(ErreurEnregistrement::Pleine);
        }
        self.suite.push(c);
        Ok(())
    }
}

/// Relecture conforme.
#[derive(Clone, Debug, PartialEq)]
pub struct Conformite {
    pub controles: usize,
    pub ordres: usize,
    pub fin: Instant<Simulation>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EchecRelecture {
    Fichier(ErreurSauvegarde),
    /// Des entités de l'archive ne sont pas connues de cet hôte.
    EntitesIllisibles(Vec<String>),
    /// Un ordre accepté à l'origine est refusé ici.
    OrdreRefuse {
        instant: Instant<Simulation>,
        refus: Refus,
    },
    Divergence(Box<Divergence>),
}

/// Premier point de contrôle différent, et son premier champ. Valeurs en hexadécimal.
#[derive(Clone, Debug, PartialEq)]
pub struct Divergence {
    pub instant: Instant<Simulation>,
    /// Dernier point de contrôle conforme.
    pub depuis: Option<Instant<Simulation>>,
    pub champ: String,
    pub attendu: String,
    pub obtenu: String,
}

impl fmt::Display for Divergence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = |t: Instant<Simulation>| t.depuis_origine().en_secondes();
        let depuis = self.depuis.map_or("le départ".into(), |t| format!("{} s", s(t)));
        write!(
            f,
            "divergence entre {depuis} et {} s, champ {} : ",
            s(self.instant),
            self.champ
        )?;
        write!(
            f,
            "attendu {}, obtenu {}",
            lisible(&self.attendu),
            lisible(&self.obtenu)
        )
    }
}

/// Huit octets se lisent aussi comme un réel.
fn lisible(hexa: &str) -> String {
    match u64::from_str_radix(hexa, 16) {
        Ok(n) if hexa.len() == 16 => format!("{hexa} ({:e})", f64::from_bits(n.swap_bytes())),
        _ => hexa.to_owned(),
    }
}

/// Rejoue une archive et compare chaque point de contrôle.
pub fn relire(octets: &[u8], id: IdSession, fabriques: &Fabriques) -> Result<Conformite, EchecRelecture> {
    let contenu = || EchecRelecture::Fichier(ErreurSauvegarde::Contenu);
    let d = Champ::decoder(octets).map_err(|e| EchecRelecture::Fichier(ErreurSauvegarde::Document(e)))?;
    if d.texte("contenu") != Some("archive") {
        return Err(contenu());
    }
    let ouverture = d
        .lire("depart")
        .and_then(|s| lire_session(s, id, fabriques))
        .ok_or_else(contenu)?;
    if !ouverture.absentes.is_empty() {
        let noms = ouverture.absentes.keys().map(ToString::to_string).collect();
        return Err(EchecRelecture::EntitesIllisibles(noms));
    }
    let mut s = ouverture.session;
    s.preparer_relecture();
    let Some(Champ::Liste(suite)) = d.lire("suite") else {
        return Err(contenu());
    };
    let (mut controles, mut ordres, mut depuis) = (0, 0, None);
    for x in suite {
        let t = lire_instant(x, "t")
            .filter(|t| *t >= s.instant())
            .ok_or_else(contenu)?;
        if x.texte("genre") == Some("controle") {
            s.relire_jusqu_a(t);
            comparer(&s, x, depuis).ok_or_else(contenu)??;
            controles += 1;
            depuis = Some(t);
            continue;
        }
        let nature = lire_nature(&s, x, id).ok_or_else(contenu)?;
        ordres += usize::from(matches!(nature, Nature::OrdreAccepte(_)));
        s.relire(t, &nature)
            .map_err(|refus| EchecRelecture::OrdreRefuse { instant: t, refus })?;
    }
    // Une archive sans contrôle final n'atteste rien.
    if controles == 0 {
        return Err(contenu());
    }
    Ok(Conformite {
        controles,
        ordres,
        fin: s.instant(),
    })
}

fn comparer(
    s: &Session,
    x: &Champ,
    depuis: Option<Instant<Simulation>>,
) -> Option<Result<(), EchecRelecture>> {
    let mut r = Releve::default();
    s.decrire(&mut r);
    let Champ::Liste(attendus) = x.lire("champs")? else {
        return None;
    };
    let mut obtenus = r.0.iter();
    let ecart = |champ: &str, attendu: &str, obtenu: String| {
        let (champ, attendu) = (champ.to_owned(), attendu.to_owned());
        Some(Err(EchecRelecture::Divergence(Box::new(Divergence {
            instant: s.instant(),
            depuis,
            champ,
            attendu,
            obtenu,
        }))))
    };
    for a in attendus {
        let Champ::Liste(paire) = a else { return None };
        let [Champ::Texte(nom), Champ::Texte(valeur)] = paire.as_slice() else {
            return None;
        };
        match obtenus.next() {
            None => return ecart(nom, valeur, "absent".into()),
            Some((n, v)) if n != nom => return ecart(nom, valeur, format!("champ {n} = {}", hexadecimal(v))),
            Some((_, v)) if hexadecimal(v) != *valeur => return ecart(nom, valeur, hexadecimal(v)),
            Some(_) => {}
        }
    }
    match obtenus.next() {
        Some((n, v)) => ecart(n, "absent", hexadecimal(v)),
        None => Some(Ok(())),
    }
}

fn hexadecimal(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

fn element<const N: usize>(genre: &str, t: Instant<Simulation>, champs: [(&str, Champ); N]) -> Champ {
    let mut c = Champ::objet(champs);
    if let Champ::Objet(o) = &mut c {
        o.insert("genre".into(), Champ::Texte(genre.into()));
        o.insert("t".into(), instant(t));
    }
    c
}
fn droits(
    t: Instant<Simulation>,
    auteur: &crate::ordre::Auteur,
    permissions: &BTreeSet<Permission>,
) -> Champ {
    let noms = PERMISSIONS.iter().filter(|p| permissions.contains(&p.0));
    let noms = noms.map(|p| Champ::Texte(p.1.into())).collect();
    element(
        "droits",
        t,
        [
            ("auteur", ecrire_auteur(auteur)),
            ("permissions", Champ::Liste(noms)),
        ],
    )
}
fn tenu(t: Instant<Simulation>, auteur: Champ, cible: &str, axe: &str, valeur: f64) -> Champ {
    let (cible, axe) = (Champ::Texte(cible.into()), Champ::Texte(axe.into()));
    element(
        "axe_tenu",
        t,
        [
            ("auteur", auteur),
            ("cible", cible),
            ("axe", axe),
            ("valeur", Champ::Reel(valeur)),
        ],
    )
}

/// `None` pour un événement que la relecture retrouve d'elle-même.
fn ecrire_evenement(e: &Evenement) -> Result<Option<Champ>, ErreurEnregistrement> {
    let t = e.instant;
    Ok(Some(match &e.nature {
        Nature::OrdreAccepte(o) => element("ordre", t, [("ordre", ecrire_ordre(o))]),
        Nature::DroitsAccordes { auteur, permissions } => droits(t, auteur, permissions),
        Nature::AxeTenu {
            auteur,
            cible,
            axe,
            valeur,
        } => tenu(t, ecrire_auteur(auteur), cible.as_str(), axe, *valeur),
        Nature::AxeLache { auteur, cible, axe } => {
            let (cible, axe) = (Champ::Texte(cible.to_string()), Champ::Texte((*axe).into()));
            element(
                "axe_lache",
                t,
                [("auteur", ecrire_auteur(auteur)), ("cible", cible), ("axe", axe)],
            )
        }
        // Un pas demandé par l'hôte ou un ordre refusé à l'échéance ont coupé le temps ici.
        Nature::PasExplicite | Nature::OrdreRefuse(_) => element("borne", t, []),
        Nature::EntiteInscrite(_) | Nature::EntiteRetiree(_) => {
            return Err(ErreurEnregistrement::EntitesModifiees);
        }
        Nature::OrdreDiffere { .. }
        | Nature::OrdreAnnule
        | Nature::Effet { .. }
        | Nature::EvenementHorsPas(_)
        | Nature::RetardAbandonne(_) => return Ok(None),
    }))
}

fn lire_nature(s: &Session, x: &Champ, id: IdSession) -> Option<Nature> {
    let auteur = || lire_auteur(x.lire("auteur")?);
    // Le nom d'un axe vient du code : il est retrouvé chez l'entité visée.
    let axe = || {
        let (cible, c) = s
            .entites
            .iter()
            .find(|(n, _)| Some(n.as_str()) == x.texte("cible"))?;
        let axe = c.axes().iter().find(|d| Some(d.nom) == x.texte("axe"))?.nom;
        Some((cible.clone(), axe))
    };
    Some(match x.texte("genre")? {
        "ordre" => Nature::OrdreAccepte(Arc::new(lire_ordre(x.lire("ordre")?, id)?)),
        "droits" => {
            let Champ::Liste(noms) = x.lire("permissions")? else {
                return None;
            };
            let lire = |c: &Champ| {
                let Champ::Texte(t) = c else { return None };
                PERMISSIONS.iter().find(|p| p.1 == t).map(|p| p.0)
            };
            let permissions = noms.iter().map(lire).collect::<Option<BTreeSet<_>>>()?;
            Nature::DroitsAccordes {
                auteur: auteur()?,
                permissions: Arc::new(permissions),
            }
        }
        "axe_tenu" => {
            let (cible, axe) = axe()?;
            Nature::AxeTenu {
                auteur: auteur()?,
                cible,
                axe,
                valeur: x.reel("valeur")?,
            }
        }
        "axe_lache" => {
            let (cible, axe) = axe()?;
            Nature::AxeLache {
                auteur: auteur()?,
                cible,
                axe,
            }
        }
        "borne" => Nature::PasExplicite,
        _ => return None,
    })
}
