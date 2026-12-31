//! Le cliché : tout ce qu'une image montre, à un instant, sans référence au monde qui l'a produite.
//!
//! Les positions restent en double précision et partent de la caméra. Le moteur les convertit au dernier moment.

use kerr_mesures::math::racine;
use kerr_mesures::repere::{Matrice3, Vec3};
use kerr_mesures::temps::{Duree, Instant, Tai};
use kerr_mesures::unite::VITESSE_LUMIERE;
use kerr_monde::ephemeride::{Corps, aberration};
use kerr_monde::systeme::Systeme;

use crate::point::{Camera, ErreurVue};

/// Planètes montrées comme des points, quand la scène ne les dessine pas.
pub const PLANETES: [Corps; 5] = [Corps(1), Corps(2), Corps(4), Corps(5), Corps(6)];

#[derive(Clone, Debug, PartialEq)]
pub struct Cliche {
    pub instant: Instant<Tai>,
    /// Lignes : droite, haut, arrière, en axes inertiels.
    pub axes: Matrice3,
    /// Champ vertical [rad].
    pub champ: f64,
    /// Vitesse de l'observateur rapportée à celle de la lumière.
    pub beta: Vec3,
    /// Années juliennes depuis J2000, pour le mouvement propre des étoiles.
    pub annees: f64,
    /// Correction d'exposition, en diaphragmes.
    pub correction: f64,
    /// Dans l'ordre du système.
    pub corps: Vec<CorpsVu>,
    pub planetes: Vec<PlaneteVue>,
}

/// Un corps tel que sa lumière arrive.
#[derive(Clone, Debug, PartialEq)]
pub struct CorpsVu {
    /// De la caméra au centre apparent [m], axes inertiels, temps de trajet et aberration compris.
    pub vers: Vec3,
    /// Des axes inertiels à ceux du corps, au départ de la lumière du lieu le plus proche.
    pub axes: Matrice3,
    /// Demi-axes équatorial et polaire [m].
    pub rayons: (f64, f64),
    /// Du centre de ce corps vers chaque corps du système [m], comme il les voit. Zéro pour lui-même.
    pub voisins: Vec<Vec3>,
}

/// Planète réduite à un point : sa direction apparente et la géométrie qui fixe son éclat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneteVue {
    pub corps: Corps,
    pub direction: Vec3,
    pub distance: f64,
    pub distance_soleil: f64,
    /// Angle Soleil, planète, observateur [rad].
    pub phase: f64,
}

impl Cliche {
    pub fn prendre(
        systeme: &Systeme,
        camera: &Camera,
        correction: f64,
        t: Instant<Tai>,
    ) -> Result<Self, ErreurVue> {
        let e = systeme.ephemeride();
        let tdb = t.vers_tt().vers_tdb();
        let apparent = |vers: Vec3| match vers.unitaire() {
            // Dans le repère de la caméra, la distance change avec la direction (facteur Doppler). Sans elle, la Terre, qui avance de
            // 640 m pendant que sa lumière arrive, serait plus basse ou plus haute sous une caméra qui avance avec elle.
            Some(u) => {
                let b = camera.vitesse.v * (1.0 / VITESSE_LUMIERE);
                let doppler = (1.0 + u.scalaire(b)) / racine(1.0 - b.scalaire(b));
                aberration(u, camera.vitesse) * (vers.norme() * doppler)
            }
            None => vers,
        };
        let mut corps = Vec::with_capacity(systeme.astres().len());
        for a in systeme.astres() {
            let v = e.vue(a.corps, camera.position, tdb)?;
            let ici = e.etat(a.corps, v.depart)?.position;
            let mut voisins = Vec::with_capacity(systeme.astres().len());
            for b in systeme.astres() {
                voisins.push(if a.nom == b.nom {
                    Vec3::NUL
                } else {
                    e.vue(b.corps, ici, v.depart)?.vers.v
                });
            }
            let rayon = a.figure.demi_grand_axe().0;
            // On voit la surface, pas le centre. Sur Terre, ces 21 ms de trajet en trop décaleraient le sol de dix mètres.
            let avance = Duree::depuis_secondes(rayon.min(v.vers.v.norme()) / VITESSE_LUMIERE);
            let depart = v.depart - tdb + avance.unwrap_or(Duree::ZERO);
            corps.push(CorpsVu {
                vers: apparent(v.vers.v),
                axes: a.rotation.matrice(t + depart),
                rayons: (rayon, a.figure.demi_petit_axe().0),
                voisins,
            });
        }
        let mut planetes = Vec::new();
        for p in PLANETES {
            // Une éphéméride réduite ou un corps déjà dessiné : rien à ajouter.
            if systeme.astres().iter().any(|a| a.corps == p) || !e.corps().any(|c| c == p) {
                continue;
            }
            let v = e.vue(p, camera.position, tdb)?;
            let ici = e.etat(p, v.depart)?.position.v;
            let soleil = e.etat(Corps::SOLEIL, v.depart)?.position.v - ici;
            let (vers, d) = (v.vers.v, v.vers.v.norme());
            let cosinus = -vers.scalaire(soleil) / (d * soleil.norme());
            planetes.push(PlaneteVue {
                corps: p,
                direction: apparent(vers).unitaire().unwrap_or(Vec3::NUL),
                distance: d,
                distance_soleil: soleil.norme(),
                phase: kerr_mesures::math::acos(cosinus.clamp(-1.0, 1.0)),
            });
        }
        Ok(Self {
            instant: t,
            axes: camera.axes,
            champ: camera.champ.0,
            beta: camera.vitesse.v * (1.0 / VITESSE_LUMIERE),
            annees: t.vers_tt().depuis_origine().en_secondes() / (365.25 * 86_400.0),
            correction,
            corps,
            planetes,
        })
    }
}
