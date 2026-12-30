use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kerr_mesures::identite::{Generation, Nom};
use kerr_mesures::releve::{Empreinte, Puits, Releve};
use kerr_mesures::temps::{Duree, Instant, QualiteUtc, Simulation, Tt};
use kerr_mesures::unite::Dimension;

use crate::axes::{Axes, Lachee, Tenue};
use crate::catalogue::{self, Arguments, DescripteurAction, Genre, Parametre, Permission};
use crate::contribution::{ActionValidee, Contexte, Contribution, EtatMobile, Pas};
use crate::document::Champ;
use crate::horloge::{Arret, CompteRendu, Horloge, Regime};
use crate::journal::{Evenement, Journal, Nature};
use crate::ordre::{Auteur, IdOrdre, IdSession, Issue, Ordre, Quand};
use crate::refus::Refus;

/// Ordres différés en attente, toutes origines confondues.
const DIFFERES_MAX: usize = 256;
/// Résultats gardés par auteur pour reconnaître une répétition.
const SORTS_MAX: usize = 512;
const JOURNAL_MAX: usize = 4096;
/// Sous-pas par appel : au-delà, le retard est déclaré et abandonné.
const SOUS_PAS_MAX: u32 = 2_000;

const CATALOGUE: &[DescripteurAction] = &[
    DescripteurAction {
        nom: "temps.pause",
        version: 1,
        permission: Permission::Temps,
        parametres: &[Parametre {
            nom: "active",
            genre: Genre::Booleen,
            requis: true,
        }],
    },
    DescripteurAction {
        nom: "temps.regime",
        version: 1,
        permission: Permission::Temps,
        parametres: &[Parametre {
            nom: "facteur",
            genre: Genre::Nombre {
                dimension: Dimension::SansDimension,
                min: 0.001,
                max: 1e6,
            },
            requis: true,
        }],
    },
    DescripteurAction {
        nom: "date.changer",
        version: 1,
        permission: Permission::Monde,
        parametres: &[
            Parametre {
                nom: "date",
                genre: Genre::Date,
                requis: true,
            },
            Parametre {
                nom: "ordres_differes",
                genre: Genre::Choix(&["annuler"]),
                requis: false,
            },
        ],
    },
    DescripteurAction {
        nom: "automatismes.couper",
        version: 1,
        permission: Permission::Securite,
        parametres: &[],
    },
];

/// Cible des actions de temps, de date et de coupure.
pub fn cible_session() -> Nom {
    Nom::new("kerr:session").expect("nom valide")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurEntite {
    DejaPresente,
    Absente,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Sorts {
    /// Plus grand numéro dont le résultat a été oublié.
    pub(crate) plancher: Option<u64>,
    pub(crate) connus: BTreeMap<u64, (Empreinte, Issue)>,
}

impl Sorts {
    fn retenir(&mut self, numero: u64, empreinte: Empreinte, issue: Issue) {
        self.connus.insert(numero, (empreinte, issue));
        if self.connus.len() > SORTS_MAX {
            // Un ordre encore différé garde sa place : il y en a moins que de places.
            let ancien = self
                .connus
                .iter()
                .find(|(_, s)| !matches!(s.1, Issue::Differe { .. }))
                .map(|s| *s.0);
            if let Some(n) = ancien {
                self.connus.remove(&n);
                self.plancher = self.plancher.max(Some(n));
            }
        }
    }
}

/// Vue immuable d'un instant accepté. Tout ce qu'elle contient vient du même pas et de la même génération.
#[derive(Clone, Debug, PartialEq)]
pub struct Instantane {
    pub session: IdSession,
    pub monde: Generation,
    pub instant: Instant<Simulation>,
    pub date: Instant<Tt>,
    pub mobiles: BTreeMap<Nom, Vec<EtatMobile>>,
    /// Numéro du premier événement que cette vue ne contient pas. Il relie un ordre à l'image qui le montre.
    pub evenements: u64,
}

pub struct Session {
    id: IdSession,
    pub(crate) horloge: Horloge,
    pub(crate) monde: Generation,
    pub(crate) autorite: Generation,
    pub(crate) entites: BTreeMap<Nom, Box<dyn Contribution>>,
    /// Entités d'une sauvegarde que cet hôte ne sait pas lire, gardées telles quelles.
    pub(crate) absentes: BTreeMap<Nom, Champ>,
    pub(crate) axes: Axes,
    pub(crate) droits: BTreeMap<Auteur, Arc<BTreeSet<Permission>>>,
    pub(crate) differes: BTreeMap<(Instant<Simulation>, u64), Arc<Ordre>>,
    pub(crate) sequence: u64,
    pub(crate) sorts: BTreeMap<Auteur, Sorts>,
    journal: Journal,
    /// Durée simulée due, pas encore acceptée (moins d'un pas de grille).
    reserve: Duree,
    /// Millièmes de flick laissés par la multiplication par le régime.
    reste: i128,
}

/// Modifications préparées hors de l'état vivant.
struct Brouillon {
    horloge: Horloge,
    entites: BTreeMap<Nom, Box<dyn Contribution>>,
    effets: Vec<(Nom, &'static str)>,
    date_changee: bool,
    coupe: bool,
    vider_differes: bool,
}

impl Session {
    pub fn new(id: IdSession, date: Instant<Tt>) -> Self {
        Self {
            id,
            horloge: Horloge {
                epoque: date,
                accepte: Instant::ORIGINE,
                pause: false,
                gel: false,
                regime: Regime::REEL,
            },
            monde: Generation::default(),
            autorite: Generation::default(),
            entites: BTreeMap::new(),
            absentes: BTreeMap::new(),
            axes: Axes::default(),
            droits: BTreeMap::new(),
            differes: BTreeMap::new(),
            sequence: 0,
            sorts: BTreeMap::new(),
            journal: Journal::new(id, JOURNAL_MAX),
            reserve: Duree::ZERO,
            reste: 0,
        }
    }

    /// Copie indépendante du monde accepté, avec son propre journal et sans ordre en attente.
    pub fn copier(&self, id: IdSession) -> Self {
        Self {
            id,
            horloge: self.horloge.clone(),
            monde: self.monde,
            autorite: self.autorite,
            entites: self
                .entites
                .iter()
                .map(|(n, c)| (n.clone(), c.cloner()))
                .collect(),
            absentes: self.absentes.clone(),
            axes: self.axes.clone(),
            droits: self.droits.clone(),
            differes: BTreeMap::new(),
            sequence: 0,
            sorts: BTreeMap::new(),
            journal: Journal::new(id, JOURNAL_MAX),
            reserve: Duree::ZERO,
            reste: 0,
        }
    }

    // --- Lecture

    pub fn id(&self) -> IdSession {
        self.id
    }
    pub fn instant(&self) -> Instant<Simulation> {
        self.horloge.accepte
    }
    pub fn date(&self) -> Instant<Tt> {
        self.horloge.date()
    }
    pub fn generation_monde(&self) -> Generation {
        self.monde
    }
    pub fn generation_autorite(&self) -> Generation {
        self.autorite
    }
    pub fn en_pause(&self) -> bool {
        self.horloge.pause
    }
    pub fn journal(&self) -> &Journal {
        &self.journal
    }
    pub fn ordres_en_attente(&self) -> usize {
        self.differes.len()
    }

    /// Schémas des actions d'une cible : la source unique de l'interface, de TARS, de Crew et des outils.
    pub fn catalogue(&self, cible: &Nom) -> Option<&'static [DescripteurAction]> {
        if *cible == cible_session() {
            return Some(CATALOGUE);
        }
        self.entites.get(cible).map(|c| c.catalogue())
    }

    /// Vitesse du temps appliquée : la demande, bornée par la famille la plus exigeante.
    pub fn regime_effectif(&self) -> Regime {
        let borne = self.entites.values().filter_map(|c| c.regime_max()).min();
        borne.map_or(self.horloge.regime, |b| b.min(self.horloge.regime))
    }

    pub fn publier(&self) -> Arc<Instantane> {
        let contexte = self.contexte();
        Arc::new(Instantane {
            session: self.id,
            monde: self.monde,
            instant: contexte.instant,
            date: contexte.date,
            evenements: self.journal.suivant(),
            mobiles: self
                .entites
                .iter()
                .map(|(n, c)| (n.clone(), c.publier(&contexte)))
                .collect(),
        })
    }

    /// État accepté : ce qu'une relecture doit retrouver au bit près.
    pub fn decrire(&self, p: &mut dyn Puits) {
        self.horloge.decrire(p);
        p.entier("monde", self.monde.0.into());
        p.entier("autorite", self.autorite.0.into());
        for (nom, c) in &self.entites {
            p.texte("entite", nom.as_str());
            c.decrire(p);
        }
        self.axes.decrire(p);
    }

    pub fn empreinte(&self) -> Empreinte {
        let mut e = Empreinte::default();
        self.decrire(&mut e);
        e
    }

    /// Tout sauf l'audit (journal et mémoire des résultats) : ce qu'un refus doit laisser intact.
    pub fn releve_complet(&self) -> Releve {
        let mut r = Releve::default();
        self.decrire(&mut r);
        // Un outil de laboratoire, pas un état de la partie.
        r.booleen("gel", self.horloge.gel);
        r.entier("reserve", self.reserve.en_flicks());
        r.entier("reste", self.reste);
        self.axes.decrire_echeances(&mut r);
        for nom in self.absentes.keys() {
            r.texte("absente", nom.as_str());
        }
        for (auteur, droits) in &self.droits {
            r.texte("droits", &format!("{auteur:?} {droits:?}"));
        }
        for ((instant, _), ordre) in &self.differes {
            r.entier("differe.instant", instant.depuis_origine().en_flicks());
            r.texte("differe.ordre", &ordre.empreinte().to_string());
        }
        r
    }

    fn contexte(&self) -> Contexte {
        Contexte {
            instant: self.horloge.accepte,
            date: self.horloge.date(),
        }
    }

    // --- Entités et droits : décisions de l'hôte

    pub fn inscrire(&mut self, nom: Nom, contribution: Box<dyn Contribution>) -> Result<(), ErreurEntite> {
        if nom == cible_session() || self.entites.contains_key(&nom) || self.absentes.contains_key(&nom) {
            return Err(ErreurEntite::DejaPresente);
        }
        self.entites.insert(nom.clone(), contribution);
        self.monde = self.monde.suivante();
        self.noter(None, Nature::EntiteInscrite(nom));
        Ok(())
    }

    /// Retire une entité et annule les ordres différés qui la visent.
    pub fn retirer(&mut self, nom: &Nom) -> Result<Box<dyn Contribution>, ErreurEntite> {
        let retiree = self.entites.remove(nom).ok_or(ErreurEntite::Absente)?;
        self.monde = self.monde.suivante();
        self.annuler_differes(|o| o.actions.iter().any(|a| a.cible == *nom));
        self.lacher_axes(|cible, _, _| cible == nom);
        self.noter(None, Nature::EntiteRetiree(nom.clone()));
        Ok(retiree)
    }

    /// Remplace les droits d'un auteur. Ils sont relus au moment où chaque ordre s'engage.
    pub fn accorder(&mut self, auteur: Auteur, permissions: impl IntoIterator<Item = Permission>) {
        let permissions = Arc::new(permissions.into_iter().collect::<BTreeSet<_>>());
        self.droits.insert(auteur.clone(), Arc::clone(&permissions));
        // Un axe tenu sans la permission voulue est lâché tout de suite.
        let entites = &self.entites;
        let perdues = self.axes.lacher(|cible, axe, a| {
            let permis = entites
                .get(cible)
                .and_then(|c| c.axes().iter().find(|d| d.nom == axe))
                .is_some_and(|d| permissions.contains(&d.permission));
            *a == auteur && !permis
        });
        self.noter(None, Nature::DroitsAccordes { auteur, permissions });
        self.noter_lachees(perdues);
    }

    /// Gel du laboratoire : plus aucun pas spontané, [`Session::pas`] reste possible.
    pub fn geler(&mut self, actif: bool) {
        self.horloge.gel = actif;
    }

    // --- Axes

    /// Tient ou lâche un axe. À renouveler avant l'expiration de l'axe, même sans changement.
    pub fn tenir(&mut self, t: Tenue) -> Result<(), Refus> {
        if t.session != self.id {
            return Err(Refus::MauvaiseSession);
        }
        let entite = self
            .entites
            .get(&t.cible)
            .ok_or_else(|| Refus::CibleInconnue(t.cible.to_string()))?;
        let d = entite
            .axes()
            .iter()
            .find(|d| d.nom == t.axe)
            .ok_or(Refus::AxeInconnu(t.axe))?;
        // Lâcher est toujours permis : la sécurité ne dépend ni des droits ni des générations.
        let Some(valeur) = t.valeur else {
            self.lacher_axes(|cible, axe, auteur| *cible == t.cible && axe == d.nom && *auteur == t.auteur);
            return Ok(());
        };
        self.verifier_autorite(&t.auteur, t.autorite)?;
        if !self
            .droits
            .get(&t.auteur)
            .is_some_and(|p| p.contains(&d.permission))
        {
            return Err(Refus::PermissionAbsente);
        }
        if !(d.min..=d.max).contains(&valeur) {
            return Err(Refus::HorsBornes {
                argument: d.nom,
                min: d.min,
                max: d.max,
            });
        }
        let echeance = self.horloge.accepte + d.expiration;
        if self
            .axes
            .tenir(&t.cible, d.nom, &t.auteur, valeur, Some(echeance))
        {
            let nature = Nature::AxeTenu {
                auteur: t.auteur,
                cible: t.cible,
                axe: d.nom,
                valeur,
            };
            self.noter(None, nature);
        }
        Ok(())
    }

    fn lacher_axes(&mut self, vise: impl Fn(&Nom, &'static str, &Auteur) -> bool) {
        let lachees = self.axes.lacher(vise);
        self.noter_lachees(lachees);
    }

    fn noter_lachees(&mut self, lachees: Vec<Lachee>) {
        for (cible, axe, auteur) in lachees {
            self.noter(None, Nature::AxeLache { auteur, cible, axe });
        }
    }

    // --- Ordres

    pub fn soumettre(&mut self, ordre: Ordre) -> Issue {
        let id = ordre.id.clone();
        // Un auteur inconnu n'a pas de mémoire : il ne peut pas faire grossir celle de la session.
        if ordre.session != self.id || !self.droits.contains_key(&id.auteur) {
            let refus = if ordre.session == self.id {
                Refus::PermissionAbsente
            } else {
                Refus::MauvaiseSession
            };
            self.noter(Some(id), Nature::OrdreRefuse(refus.clone()));
            return Issue::Refuse(refus);
        }
        let empreinte = ordre.empreinte();
        if let Some(sorts) = self.sorts.get(&id.auteur) {
            match sorts.connus.get(&id.numero) {
                Some((e, issue)) if *e == empreinte => return issue.clone(),
                Some(_) => return Issue::Refuse(Refus::IdentifiantReutilise),
                None if sorts.plancher.is_some_and(|p| id.numero <= p) => {
                    return Issue::Refuse(Refus::OrdreOublie);
                }
                None => {}
            }
        }
        let ordre = Arc::new(ordre);
        let resultat = match ordre.quand {
            Quand::A(t) if t < self.horloge.accepte => Err(Refus::InstantPasse),
            Quand::A(t) if t > self.horloge.accepte => self.differer(&ordre, t),
            _ => self.engager(&ordre).map(|()| Issue::Accepte {
                a: self.horloge.accepte,
            }),
        };
        let issue = resultat.unwrap_or_else(|refus| {
            self.noter(Some(id.clone()), Nature::OrdreRefuse(refus.clone()));
            Issue::Refuse(refus)
        });
        self.sorts
            .entry(id.auteur)
            .or_default()
            .retenir(id.numero, empreinte, issue.clone());
        issue
    }

    /// Premier numéro libre d'un auteur. À demander après une réouverture.
    pub fn prochain_numero(&self, auteur: &Auteur) -> u64 {
        self.sorts.get(auteur).map_or(0, |s| {
            let dernier = s.connus.last_key_value().map(|(n, _)| *n).max(s.plancher);
            dernier.map_or(0, |n| n.saturating_add(1))
        })
    }

    /// Sort actuel d'un ordre déjà soumis.
    pub fn sort(&self, id: &IdOrdre) -> Option<&Issue> {
        self.sorts.get(&id.auteur)?.connus.get(&id.numero).map(|s| &s.1)
    }

    /// Annule un ordre différé. Rend `false` s'il n'attend pas (déjà engagé, refusé, annulé ou inconnu).
    pub fn annuler(&mut self, id: &IdOrdre) -> bool {
        self.annuler_differes(|o| o.id == *id) > 0
    }

    fn differer(&mut self, ordre: &Arc<Ordre>, t: Instant<Simulation>) -> Result<Issue, Refus> {
        // Une erreur de forme ou de droit est dite tout de suite. Tout est revérifié à l'échéance.
        self.verifier(ordre)?;
        if ordre.expire.is_some_and(|e| e < t) {
            return Err(Refus::Expire);
        }
        if self.differes.len() >= DIFFERES_MAX {
            return Err(Refus::FilePleine);
        }
        self.differes.insert((t, self.sequence), Arc::clone(ordre));
        self.sequence += 1;
        self.noter(Some(ordre.id.clone()), Nature::OrdreDiffere { a: t });
        Ok(Issue::Differe { a: t })
    }

    fn annuler_differes(&mut self, vise: impl Fn(&Ordre) -> bool) -> usize {
        let cles: Vec<_> = self
            .differes
            .iter()
            .filter(|(_, o)| vise(o))
            .map(|(c, _)| *c)
            .collect();
        for cle in &cles {
            if let Some(ordre) = self.differes.remove(cle) {
                self.changer_sort(&ordre.id, Issue::Annule);
                self.noter(Some(ordre.id.clone()), Nature::OrdreAnnule);
            }
        }
        cles.len()
    }

    fn changer_sort(&mut self, id: &IdOrdre, issue: Issue) {
        if let Some(s) = self
            .sorts
            .get_mut(&id.auteur)
            .and_then(|s| s.connus.get_mut(&id.numero))
        {
            s.1 = issue;
        }
    }

    fn verifier_autorite(&self, auteur: &Auteur, attendue: Option<Generation>) -> Result<(), Refus> {
        match attendue {
            Some(g) if g != self.autorite => Err(Refus::AutoriteRevoquee),
            None if auteur.canal.est_automate() => Err(Refus::AutoriteRevoquee),
            _ => Ok(()),
        }
    }

    /// Expiration, générations, schéma et droits de chaque action.
    fn verifier(&self, ordre: &Ordre) -> Result<Vec<ActionValidee>, Refus> {
        if ordre.expire.is_some_and(|e| self.horloge.accepte > e) {
            return Err(Refus::Expire);
        }
        if ordre.attendu.monde.is_some_and(|g| g != self.monde) {
            return Err(Refus::GenerationPerimee);
        }
        self.verifier_autorite(&ordre.id.auteur, ordre.attendu.autorite)?;
        if ordre.actions.is_empty() {
            return Err(Refus::OrdreVide);
        }
        let droits = self.droits.get(&ordre.id.auteur);
        let valider = |action| {
            let action: &crate::ordre::Action = action;
            let schemas = self
                .catalogue(&action.cible)
                .ok_or_else(|| Refus::CibleInconnue(action.cible.as_str().to_owned()))?;
            let d = catalogue::trouver(schemas, action)?;
            if !droits.is_some_and(|p| p.contains(&d.permission)) {
                return Err(Refus::PermissionAbsente);
            }
            Ok(ActionValidee {
                nom: d.nom,
                arguments: d.valider(action)?,
            })
        };
        ordre.actions.iter().map(valider).collect()
    }

    /// Prépare toutes les actions, puis publie d'un coup. En cas de refus, `self` n'a pas changé.
    fn engager(&mut self, ordre: &Arc<Ordre>) -> Result<(), Refus> {
        let actions = self.verifier(ordre)?;
        let brouillon = self.preparer(ordre, &actions)?;
        self.publier_brouillon(ordre, brouillon);
        Ok(())
    }

    fn preparer(&self, ordre: &Ordre, actions: &[ActionValidee]) -> Result<Brouillon, Refus> {
        let mut b = Brouillon {
            horloge: self.horloge.clone(),
            entites: BTreeMap::new(),
            effets: Vec::new(),
            date_changee: false,
            coupe: false,
            vider_differes: false,
        };
        let session = cible_session();
        for (demande, action) in ordre.actions.iter().zip(actions) {
            if demande.cible == session {
                self.preparer_session(&mut b, action.nom, &action.arguments)?;
                continue;
            }
            let courante = match b.entites.get(&demande.cible) {
                Some(c) => c,
                None => &self.entites[&demande.cible],
            };
            // La contribution voit la date déjà changée par une action précédente du même ordre.
            let contexte = Contexte {
                instant: b.horloge.accepte,
                date: b.horloge.date(),
            };
            let p = courante.preparer(&contexte, action)?;
            b.effets
                .extend(p.effets.iter().map(|e| (demande.cible.clone(), *e)));
            b.entites.insert(demande.cible.clone(), p.suivant);
        }
        // Une action antérieure du même ordre a pu être rendue invalide par une suivante.
        let borne = self.borne_regime(&b.entites);
        if b.horloge.regime != self.horloge.regime && borne.is_some_and(|m| b.horloge.regime > m) {
            return Err(Self::regime_hors_bornes(borne));
        }
        Ok(b)
    }

    fn borne_regime(&self, remplacees: &BTreeMap<Nom, Box<dyn Contribution>>) -> Option<Regime> {
        self.entites
            .iter()
            .filter_map(|(n, c)| remplacees.get(n).unwrap_or(c).regime_max())
            .min()
    }

    fn regime_hors_bornes(borne: Option<Regime>) -> Refus {
        let max = f64::from(borne.unwrap_or(Regime::MAX).en_milliemes()) / 1000.0;
        Refus::HorsBornes {
            argument: "facteur",
            min: 0.001,
            max,
        }
    }

    fn preparer_session(&self, b: &mut Brouillon, nom: &str, a: &Arguments) -> Result<(), Refus> {
        match nom {
            "temps.pause" => {
                b.horloge.pause = a.booleen("active").ok_or(Refus::ArgumentManquant("active"))?
            }
            "temps.regime" => {
                let x = a.nombre("facteur").ok_or(Refus::ArgumentManquant("facteur"))?;
                b.horloge.regime = Regime::depuis_facteur(x)
                    .ok_or_else(|| Refus::impossible("temps.regime_non_representable"))?;
            }
            "date.changer" => {
                let date = a.date("date").ok_or(Refus::ArgumentManquant("date"))?;
                let (tai, qualite) = date
                    .vers_tai()
                    .map_err(|_| Refus::impossible("date.avant_1972"))?;
                if a.choix("ordres_differes") == Some("annuler") {
                    b.vider_differes = true;
                } else if !self.differes.is_empty() && !b.vider_differes {
                    // Une manœuvre préparée pour l'ancienne date n'a plus de sens : l'auteur décide.
                    return Err(Refus::choix("date.ordres_differes", vec!["annuler"]));
                }
                b.horloge.epoque = tai.vers_tt() + -b.horloge.accepte.depuis_origine();
                b.date_changee = true;
                if qualite == QualiteUtc::Extrapolee {
                    b.effets.push((cible_session(), "date.utc_extrapolee"));
                }
            }
            "automatismes.couper" => {
                for (nom, c) in &self.entites {
                    b.entites
                        .entry(nom.clone())
                        .or_insert_with(|| c.cloner())
                        .couper_automatismes();
                }
                b.coupe = true;
                b.vider_differes = true;
            }
            autre => return Err(Refus::ActionInconnue(autre.to_owned())),
        }
        Ok(())
    }

    /// Publication d'un brouillon complet. Ne peut pas échouer.
    fn publier_brouillon(&mut self, ordre: &Arc<Ordre>, b: Brouillon) {
        self.horloge = b.horloge;
        self.entites.extend(b.entites);
        if b.date_changee {
            self.monde = self.monde.suivante();
        }
        if b.coupe {
            self.autorite = self.autorite.suivante();
        }
        let cause = Some(ordre.id.clone());
        self.noter(cause.clone(), Nature::OrdreAccepte(Arc::clone(ordre)));
        for (entite, code) in b.effets {
            self.noter(cause.clone(), Nature::Effet { entite, code });
        }
        if b.vider_differes {
            self.annuler_differes(|_| true);
        }
        if b.coupe {
            // La main du joueur et celle de l'équipage restent sur les commandes.
            self.lacher_axes(|_, _, auteur| auteur.canal.est_automate());
        }
    }

    // --- Temps

    /// Avance selon le temps réel écoulé, par pas entiers de la grille. Le résultat à un instant accepté ne
    /// dépend pas du découpage des appels, donc pas de la cadence d'affichage.
    pub fn avancer(&mut self, reel: Duree) -> CompteRendu {
        let arret = if reel < Duree::ZERO {
            Some(Arret::DureeInvalide)
        } else if self.horloge.gel {
            Some(Arret::Gel)
        } else if self.horloge.pause {
            Some(Arret::Pause)
        } else {
            None
        };
        if let Some(arret) = arret {
            return self.immobile(Duree::ZERO, arret);
        }
        let n = reel.en_flicks() * i128::from(self.regime_effectif().en_milliemes()) + self.reste;
        self.reste = n.rem_euclid(1000);
        let due = self.reserve + Duree::flicks(n.div_euclid(1000));
        let (compte, reserve) = self.progresser(due, true);
        self.reserve = reserve;
        compte
    }

    /// Avance d'une durée simulée exacte, même sous le gel. Refusé en pause : la pause appartient au joueur.
    pub fn pas(&mut self, duree: Duree) -> CompteRendu {
        if duree < Duree::ZERO {
            return self.immobile(duree, Arret::DureeInvalide);
        }
        if self.horloge.pause {
            return self.immobile(duree, Arret::Pause);
        }
        let compte = self.progresser(duree, false).0;
        // La relecture doit retrouver ce découpage.
        self.noter(None, Nature::PasExplicite);
        compte
    }

    fn immobile(&self, demandee: Duree, arret: Arret) -> CompteRendu {
        CompteRendu {
            demandee,
            acceptee: Duree::ZERO,
            abandonnee: Duree::ZERO,
            sous_pas: 0,
            regime: self.regime_effectif(),
            arret,
        }
    }

    fn progresser(&mut self, due: Duree, sur_grille: bool) -> (CompteRendu, Duree) {
        let depart = self.horloge.accepte;
        let regime = self.regime_effectif();
        let (mut reserve, mut sous_pas, mut abandonnee) = (due, 0, Duree::ZERO);
        let arret = loop {
            if self.horloge.pause {
                // La pause s'est engagée pendant cette avance : le temps suivant n'est pas dû.
                reserve = Duree::ZERO;
                break Arret::Pause;
            }
            let fin = self.horloge.accepte + reserve;
            let Some(borne) = self.prochaine_borne(fin, sur_grille) else {
                break Arret::Termine;
            };
            if sous_pas == SOUS_PAS_MAX {
                abandonnee = reserve;
                reserve = Duree::ZERO;
                self.noter(None, Nature::RetardAbandonne(abandonnee));
                break Arret::Plafond;
            }
            let (instant, avant) = (self.horloge.accepte, self.regime_effectif());
            self.integrer(borne);
            reserve = reserve - (self.horloge.accepte - instant);
            sous_pas += 1;
            self.engager_echus();
            let apres = self.regime_effectif();
            if sur_grille && apres != avant {
                // Le temps réel restant se convertit au nouveau régime.
                let n = reserve.en_flicks() * i128::from(apres.en_milliemes());
                reserve = Duree::flicks(n / i128::from(avant.en_milliemes()));
            }
        };
        let acceptee = self.horloge.accepte - depart;
        (
            CompteRendu {
                demandee: due,
                acceptee,
                abandonnee,
                sous_pas,
                regime,
                arret,
            },
            reserve,
        )
    }

    /// Prochain instant où s'arrêter : grille, ordre différé, ou `fin`. `None` si rien n'est atteignable.
    fn prochaine_borne(&self, fin: Instant<Simulation>, sur_grille: bool) -> Option<Instant<Simulation>> {
        let maintenant = self.horloge.accepte;
        let grille = self
            .entites
            .values()
            .filter_map(|c| c.pas_max())
            .filter(|p| *p > Duree::ZERO)
            .min();
        let mut borne = match grille {
            None => fin,
            Some(p) => {
                let n = maintenant.depuis_origine().en_flicks().div_euclid(p.en_flicks()) + 1;
                Instant::new(Duree::flicks(n * p.en_flicks()))
            }
        };
        if let Some(((t, _), _)) = self.differes.first_key_value() {
            borne = borne.min(*t);
        }
        if !sur_grille {
            borne = borne.min(fin);
        }
        (borne > maintenant && borne <= fin).then_some(borne)
    }

    /// Avance jusqu'à `borne`, ou jusqu'au premier événement annoncé avant elle.
    fn integrer(&mut self, borne: Instant<Simulation>) {
        let expirees = self.axes.expirer(self.horloge.accepte);
        self.noter_lachees(expirees);

        let debut = self.contexte();
        // Seuls les états demandés sont publiés, une fois, au début du pas.
        let lues: BTreeSet<&Nom> = self.entites.values().flat_map(|c| c.lectures()).collect();
        let lecture = lues
            .into_iter()
            .filter_map(|n| self.entites.get(n).map(|c| (n.clone(), c.publier(&debut))))
            .collect();

        let mut pas = Pas::new(debut, borne, &self.axes, &lecture);
        let (mut annonces, mut hors_pas) = (Vec::new(), Vec::new());
        for (nom, c) in &self.entites {
            match c.prochain_evenement(&pas.pour(nom, c.axes(), borne)) {
                None => {}
                Some(t) if t <= debut.instant || t > borne => hors_pas.push(nom.clone()),
                Some(t) if t > pas.fin.instant => {}
                Some(t) => {
                    if t < pas.fin.instant {
                        annonces.clear();
                    }
                    pas = Pas::new(debut, t, &self.axes, &lecture);
                    annonces.push(nom.clone());
                }
            }
        }
        let fin = pas.fin.instant;
        for (nom, c) in &mut self.entites {
            let descripteurs = c.axes();
            c.avancer(&pas.pour(nom, descripteurs, fin));
        }
        self.horloge.accepte = fin;
        let contexte = self.contexte();
        for nom in hors_pas {
            self.noter(None, Nature::EvenementHorsPas(nom));
        }
        for entite in annonces {
            let codes = self
                .entites
                .get_mut(&entite)
                .map(|c| c.evenement(&contexte))
                .unwrap_or_default();
            for code in codes {
                self.noter(
                    None,
                    Nature::Effet {
                        entite: entite.clone(),
                        code,
                    },
                );
            }
        }
    }

    fn engager_echus(&mut self) {
        while let Some(e) = self
            .differes
            .first_entry()
            .filter(|e| e.key().0 <= self.horloge.accepte)
        {
            let ordre = e.remove();
            let issue = match self.engager(&ordre) {
                Ok(()) => Issue::Accepte {
                    a: self.horloge.accepte,
                },
                Err(refus) => {
                    self.noter(Some(ordre.id.clone()), Nature::OrdreRefuse(refus.clone()));
                    Issue::Refuse(refus)
                }
            };
            self.changer_sort(&ordre.id, issue);
        }
    }

    // --- Relecture

    /// Rejoue des événements acceptés jusqu'à `fin`. Partir d'une [`Session::copier`] prise au premier d'entre eux.
    pub fn rejouer<'a>(
        &mut self,
        evenements: impl IntoIterator<Item = &'a Evenement>,
        fin: Instant<Simulation>,
    ) -> Result<(), Box<EcartRelecture>> {
        self.preparer_relecture();
        for e in evenements {
            self.relire(e.instant, &e.nature).map_err(|refus| {
                Box::new(EcartRelecture {
                    evenement: e.numero,
                    refus,
                })
            })?;
        }
        self.relire_jusqu_a(fin);
        Ok(())
    }

    /// Les ordres différés et les expirations viendront du journal, à leur instant.
    pub(crate) fn preparer_relecture(&mut self) {
        self.differes.clear();
        self.axes.sans_echeance();
    }

    /// Avance jusqu'à `instant` et y refait un événement du journal.
    pub(crate) fn relire(&mut self, instant: Instant<Simulation>, nature: &Nature) -> Result<(), Refus> {
        self.relire_jusqu_a(instant);
        match nature {
            Nature::OrdreAccepte(ordre) => self.engager(ordre)?,
            Nature::DroitsAccordes { auteur, permissions } => {
                self.accorder(auteur.clone(), permissions.iter().copied());
            }
            Nature::AxeTenu {
                auteur,
                cible,
                axe,
                valeur,
            } => {
                self.axes.tenir(cible, axe, auteur, *valeur, None);
            }
            Nature::AxeLache { auteur, cible, axe } => {
                self.lacher_axes(|c, x, a| c == cible && x == *axe && a == auteur);
            }
            Nature::EntiteInscrite(_) | Nature::EntiteRetiree(_) => {
                return Err(Refus::impossible("relecture.entites_modifiees"));
            }
            _ => {}
        }
        Ok(())
    }

    /// Comme l'avance d'origine, mais la pause ne compte pas : elle n'a duré que du temps réel.
    pub(crate) fn relire_jusqu_a(&mut self, t: Instant<Simulation>) {
        while let Some(borne) = self.prochaine_borne(t, false) {
            self.integrer(borne);
        }
    }

    fn noter(&mut self, cause: Option<IdOrdre>, nature: Nature) {
        self.journal.noter(self.horloge.accepte, cause, nature);
    }
}

/// Un ordre accepté à l'origine est refusé à la relecture : l'état de départ ou le code diffère.
#[derive(Clone, Debug, PartialEq)]
pub struct EcartRelecture {
    pub evenement: u64,
    pub refus: Refus,
}
