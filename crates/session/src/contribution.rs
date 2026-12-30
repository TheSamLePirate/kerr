use std::collections::BTreeMap;

use kerr_mesures::identite::Nom;
use kerr_mesures::releve::Puits;
use kerr_mesures::repere::{Inertiel, Position, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Simulation, Tt};

use crate::axes::{Axes, Commande, DescripteurAxe};
use crate::catalogue::{Arguments, DescripteurAction};
use crate::horloge::Regime;
use crate::refus::Refus;
use crate::sauvegarde::Bloc;

/// Instant où une contribution est consultée ou avancée.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contexte {
    pub instant: Instant<Simulation>,
    /// Date du scénario à cet instant.
    pub date: Instant<Tt>,
}

/// Un pas à accomplir : ses bornes, et ce que l'entité peut lire pendant ce pas.
#[derive(Clone, Copy)]
pub struct Pas<'a> {
    pub debut: Contexte,
    pub fin: Contexte,
    entite: Option<&'a Nom>,
    descripteurs: &'static [DescripteurAxe],
    axes: &'a Axes,
    lecture: &'a BTreeMap<Nom, Vec<EtatMobile>>,
}

impl<'a> Pas<'a> {
    pub(crate) fn new(
        debut: Contexte,
        fin: Instant<Simulation>,
        axes: &'a Axes,
        lecture: &'a BTreeMap<Nom, Vec<EtatMobile>>,
    ) -> Self {
        let fin = Contexte {
            instant: fin,
            date: debut.date + (fin - debut.instant),
        };
        Self {
            debut,
            fin,
            entite: None,
            descripteurs: &[],
            axes,
            lecture,
        }
    }

    /// Le même départ, vu par une entité et jusqu'à `fin`.
    pub(crate) fn pour(
        &self,
        entite: &'a Nom,
        descripteurs: &'static [DescripteurAxe],
        fin: Instant<Simulation>,
    ) -> Self {
        Self {
            entite: Some(entite),
            descripteurs,
            ..Self::new(self.debut, fin, self.axes, self.lecture)
        }
    }

    pub fn duree(&self) -> Duree {
        self.fin.instant - self.debut.instant
    }
    /// Valeur d'un axe de cette entité pendant tout le pas. `None` si elle ne l'a pas déclaré.
    pub fn axe(&self, nom: &str) -> Option<Commande> {
        let d = self.descripteurs.iter().find(|d| d.nom == nom)?;
        Some(self.axes.lire(self.entite?, d))
    }
    /// État d'une autre entité au début du pas, si elle figure dans [`Contribution::lectures`] et qu'elle est
    /// présente. Toutes lisent le même instant : l'ordre d'avance n'a aucun effet.
    pub fn voir(&self, entite: &Nom) -> Option<&[EtatMobile]> {
        self.lecture.get(entite).map(Vec::as_slice)
    }
}

/// Action dont le schéma, les unités, les bornes et les droits ont été vérifiés.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionValidee {
    pub nom: &'static str,
    pub arguments: Arguments,
}

/// État candidat, construit hors de l'état vivant.
pub struct Preparation {
    pub suivant: Box<dyn Contribution>,
    /// Codes stables des effets, publiés seulement si l'ordre s'engage.
    pub effets: Vec<&'static str>,
}

/// Un système hébergé par une session : une famille de simulation, une activité, un objet.
///
/// `preparer` reçoit `&self` et rend un état candidat. La session le publie si toutes les actions de l'ordre
/// aboutissent, sinon elle le jette : un refus tardif n'a rien pu modifier.
pub trait Contribution: Send + Sync {
    /// Une copie indépendante : aucun état partagé modifiable avec l'original.
    fn cloner(&self) -> Box<dyn Contribution>;

    fn catalogue(&self) -> &'static [DescripteurAction];

    fn preparer(&self, contexte: &Contexte, action: &ActionValidee) -> Result<Preparation, Refus>;

    fn axes(&self) -> &'static [DescripteurAxe] {
        &[]
    }

    /// Entités dont l'état publié est lu pendant un pas.
    fn lectures(&self) -> &[Nom] {
        &[]
    }

    /// Avance d'un pas. Déterministe : même état, mêmes instants et mêmes lectures, mêmes bits.
    fn avancer(&mut self, pas: &Pas);

    /// Premier événement dans `]debut, fin]` : contact, séparation, changement de domaine. Le pas de toute la
    /// session s'arrête à cet instant exact. Il ne doit pas dépendre de `fin`, qui varie avec la cadence.
    fn prochain_evenement(&self, _pas: &Pas) -> Option<Instant<Simulation>> {
        None
    }

    /// Traite l'événement annoncé, une fois l'état avancé jusqu'à lui. Rend des codes stables.
    fn evenement(&mut self, _contexte: &Contexte) -> Vec<&'static str> {
        Vec::new()
    }

    /// Plus grand pas admis, ou `None` si la solution est exacte pour tout intervalle.
    fn pas_max(&self) -> Option<Duree> {
        None
    }

    /// Accélération du temps la plus forte compatible avec la précision annoncée.
    fn regime_max(&self) -> Option<Regime> {
        None
    }

    /// Coupe toutes les aides et toutes les consignes automatiques. Ne peut pas échouer.
    fn couper_automatismes(&mut self);

    /// Décrit tout l'état qui influence la suite, dans un ordre fixe.
    fn decrire(&self, puits: &mut dyn Puits);

    /// Tout ce qu'il faut pour reprendre à cet instant. Le genre et ses anciennes versions restent relisibles.
    fn sauver(&self) -> Bloc;

    /// Ce que les lecteurs voient à cet instant.
    fn publier(&self, contexte: &Contexte) -> Vec<EtatMobile>;
}

/// Pose publiée d'un mobile, dans le repère inertiel de son corps de référence.
#[derive(Clone, Debug, PartialEq)]
pub struct EtatMobile {
    pub corps: Nom,
    pub position: Position<Inertiel>,
    pub vitesse: Vitesse<Inertiel>,
}
