//! Un mobile ponctuel en chute libre autour d'un corps, avec des impulsions.
//!
//! Domaine : deux corps, masse centrale ponctuelle. Ni atmosphère, ni relief, ni perturbation. Un corps libre
//! dont le périapside passe sous `rayon_libre` sort de ce domaine : l'impulsion qui y mènerait est refusée.

use kerr_mesures::identite::Nom;
use kerr_mesures::releve::Puits;
use kerr_mesures::repere::{Inertiel, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Simulation};
use kerr_mesures::unite::Dimension;
use kerr_session::{
    ActionValidee, Bloc, Champ, Contexte, Contribution, DescripteurAction, EtatMobile, Genre, Parametre, Pas,
    Permission, Preparation, Refus,
};

use crate::deux_corps::{passage_periapside, periapside, propager};

/// Impulsion maximale par ordre et par axe : au-delà, l'hypothèse d'une poussée instantanée ne tient plus.
const DV_MAX: f64 = 5_000.0;
const COMPOSANTE: Genre = Genre::Nombre {
    dimension: Dimension::Vitesse,
    min: -DV_MAX,
    max: DV_MAX,
};

const CATALOGUE: &[DescripteurAction] = &[DescripteurAction {
    nom: "orbite.impulsion",
    version: 1,
    permission: Permission::Pilotage,
    parametres: &[
        Parametre {
            nom: "prograde",
            genre: COMPOSANTE,
            requis: true,
        },
        Parametre {
            nom: "normale",
            genre: COMPOSANTE,
            requis: false,
        },
        Parametre {
            nom: "radiale",
            genre: COMPOSANTE,
            requis: false,
        },
    ],
}];

#[derive(Clone, Debug, PartialEq)]
pub struct CorpsLibre {
    corps: Nom,
    mu: f64,
    rayon_libre: f64,
    /// État à la dernière impulsion. Toute autre date s'en déduit d'un seul calcul, sans cumul.
    depart: Instant<Simulation>,
    r0: Vec3,
    v0: Vec3,
}

impl CorpsLibre {
    pub const GENRE: &str = "kerr:corps-libre";

    /// Relecture d'une sauvegarde. Les mêmes contrôles qu'à la création s'appliquent.
    pub fn relire(version: u32, c: &Champ) -> Option<Box<dyn Contribution>> {
        let vecteur = |nom| match c.lire(nom)? {
            Champ::Liste(l) => match l.as_slice() {
                [Champ::Reel(x), Champ::Reel(y), Champ::Reel(z)] => Some(Vec3::new(*x, *y, *z)),
                _ => None,
            },
            _ => None,
        };
        if version != 1 {
            return None;
        }
        let lu = Self::new(
            Nom::new(c.texte("corps")?).ok()?,
            c.reel("mu")?,
            c.reel("rayon_libre")?,
            Instant::new(Duree::flicks(c.entier("depart")?)),
            Position::new(vecteur("r0")?),
            Vitesse::new(vecteur("v0")?),
        )?;
        Some(Box::new(lu))
    }

    /// `None` si l'orbite est dégénérée ou descend sous `rayon_libre`.
    pub fn new(
        corps: Nom,
        mu: f64,
        rayon_libre: f64,
        depart: Instant<Simulation>,
        r: Position<Inertiel>,
        v: Vitesse<Inertiel>,
    ) -> Option<Self> {
        let sain = mu > 0.0 && r.v.est_fini() && v.v.est_fini() && r.v.vectoriel(v.v).norme() > 0.0;
        (sain && periapside(mu, r.v, v.v) >= rayon_libre).then_some(Self {
            corps,
            mu,
            rayon_libre,
            depart,
            r0: r.v,
            v0: v.v,
        })
    }

    pub fn etat(&self, t: Instant<Simulation>) -> Option<(Position<Inertiel>, Vitesse<Inertiel>)> {
        propager(self.mu, self.r0, self.v0, (t - self.depart).en_secondes())
            .map(|(r, v)| (Position::new(r), Vitesse::new(v)))
    }

    /// Premier passage au périapside strictement après `t`. Compté depuis la dernière impulsion : la réponse ne
    /// dépend ni du découpage du temps, ni du passage précédent. `None` sur une orbite sans périapside net.
    pub fn prochain_periapside(&self, t: Instant<Simulation>) -> Option<Instant<Simulation>> {
        let (premier, periode) = passage_periapside(self.mu, self.r0, self.v0)?;
        let passage =
            |k: f64| Duree::depuis_secondes(premier + k * periode.unwrap_or(0.0)).map(|d| self.depart + d);
        let Some(p) = periode else {
            return passage(0.0).filter(|x| *x > t);
        };
        let k = (((t - self.depart).en_secondes() - premier) / p).floor();
        // L'arrondi du quotient peut décaler d'un tour : on prend le premier qui convient.
        [k, k + 1.0, k + 2.0]
            .into_iter()
            .filter_map(passage)
            .find(|x| *x > t)
    }

    fn impulsion(&self, t: Instant<Simulation>, a: &ActionValidee) -> Result<Self, Refus> {
        let (r, v) = self
            .etat(t)
            .ok_or_else(|| Refus::impossible("orbite.non_convergee"))?;
        let axe = |nom| a.arguments.nombre(nom).unwrap_or(0.0);
        let degenere = || Refus::impossible("orbite.degeneree");
        let prograde = v.v.unitaire().ok_or_else(degenere)?;
        let normale = r.v.vectoriel(v.v).unitaire().ok_or_else(degenere)?;
        // Vers l'extérieur, dans le plan de l'orbite.
        let radiale = prograde.vectoriel(normale);
        let dv = prograde * axe("prograde") + normale * axe("normale") + radiale * axe("radiale");
        let v = Vitesse::new(v.v + dv);
        Self::new(self.corps.clone(), self.mu, self.rayon_libre, t, r, v)
            .ok_or_else(|| Refus::impossible("orbite.periapside_trop_bas"))
    }
}

impl Contribution for CorpsLibre {
    fn cloner(&self) -> Box<dyn Contribution> {
        Box::new(self.clone())
    }

    fn catalogue(&self) -> &'static [DescripteurAction] {
        CATALOGUE
    }

    fn preparer(&self, contexte: &Contexte, action: &ActionValidee) -> Result<Preparation, Refus> {
        match action.nom {
            "orbite.impulsion" => Ok(Preparation {
                suivant: Box::new(self.impulsion(contexte.instant, action)?),
                effets: vec!["orbite.impulsion_donnee"],
            }),
            autre => Err(Refus::ActionInconnue(autre.to_owned())),
        }
    }

    /// Rien à cumuler : l'état se calcule depuis la dernière impulsion.
    fn avancer(&mut self, _pas: &Pas) {}

    fn prochain_evenement(&self, pas: &Pas) -> Option<Instant<Simulation>> {
        self.prochain_periapside(pas.debut.instant)
            .filter(|t| *t <= pas.fin.instant)
    }

    fn evenement(&mut self, _contexte: &Contexte) -> Vec<&'static str> {
        vec!["orbite.periapside"]
    }

    /// Un corps libre n'a aucune aide en cours. Ses impulsions différées appartiennent à la session.
    fn couper_automatismes(&mut self) {}

    fn decrire(&self, p: &mut dyn Puits) {
        p.texte("corps", self.corps.as_str());
        p.reel("mu", self.mu);
        p.reel("rayon_libre", self.rayon_libre);
        p.entier("depart", self.depart.depuis_origine().en_flicks());
        for (champ, x) in [
            ("r0.x", self.r0.x),
            ("r0.y", self.r0.y),
            ("r0.z", self.r0.z),
            ("v0.x", self.v0.x),
            ("v0.y", self.v0.y),
            ("v0.z", self.v0.z),
        ] {
            p.reel(champ, x);
        }
    }

    fn sauver(&self) -> Bloc {
        let vecteur = |v: Vec3| Champ::Liste([v.x, v.y, v.z].map(Champ::Reel).into());
        Bloc {
            genre: Self::GENRE,
            version: 1,
            champs: Champ::objet([
                ("corps", Champ::Texte(self.corps.to_string())),
                ("mu", Champ::Reel(self.mu)),
                ("rayon_libre", Champ::Reel(self.rayon_libre)),
                ("depart", Champ::Entier(self.depart.depuis_origine().en_flicks())),
                ("r0", vecteur(self.r0)),
                ("v0", vecteur(self.v0)),
            ]),
        }
    }

    fn publier(&self, contexte: &Contexte) -> Vec<EtatMobile> {
        self.etat(contexte.instant)
            .map(|(position, vitesse)| EtatMobile {
                corps: self.corps.clone(),
                position,
                vitesse,
            })
            .into_iter()
            .collect()
    }
}
