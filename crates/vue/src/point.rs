//! Point de vue : ce que le joueur a choisi, en termes qui survivent à une sauvegarde.

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{FRAC_PI_2, PI, acos, asin, atan2, cos, racine, sin};
use kerr_mesures::repere::{Barycentrique, Matrice3, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Instant, Tai};
use kerr_monde::ephemeride::ErreurEphemeride;
use kerr_monde::systeme::Systeme;

pub const DISTANCE_MAX: f64 = 1.0e13;
pub const CHAMP_MIN: f64 = 1.0e-4;
pub const CHAMP_MAX: f64 = 2.1;
/// Au-delà, la verticale de l'image n'est plus définie.
pub const LATITUDE_MAX: f64 = FRAC_PI_2 - 1.0e-3;
/// Regard levé le plus haut, depuis la verticale descendante.
pub const HAUT_MAX: f64 = PI - 1.0e-3;
/// Écart à la verticale du sol sous lequel l'image n'a pas d'horizon à redresser [rad].
const A_PIC: f64 = 0.03;
/// Correction d'exposition admise, en diaphragmes.
pub const CORRECTION_MAX: f64 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// Corps auquel la caméra est attachée.
    pub ancre: Nom,
    /// Corps au centre de l'image.
    pub cible: Nom,
    /// Vrai : attachée au sol du corps. Faux : axes fixes par rapport aux étoiles, alignés sur le pôle.
    pub solidaire: bool,
    pub longitude: Radians,
    pub latitude: Radians,
    /// Au centre de l'ancre.
    pub distance: Metres,
    /// Champ vertical.
    pub champ: Radians,
    /// Écart du regard par rapport à la cible : vers la droite, puis vers le haut.
    pub ecart: (Radians, Radians),
    /// Direction du haut de l'image depuis le nord, vers l'est. Ne sert qu'autour du corps visé.
    pub cap: Radians,
    /// Écart à l'exposition automatique, en diaphragmes. Positif : plus clair.
    pub correction: f64,
}

/// Caméra résolue à un instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub position: Position<Barycentrique>,
    /// Celle de l'ancre : la caméra l'accompagne.
    pub vitesse: Vitesse<Barycentrique>,
    /// Lignes : droite, haut, arrière, en axes inertiels.
    pub axes: Matrice3,
    pub champ: Radians,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurVue {
    CorpsInconnu(Nom),
    Ephemeride(ErreurEphemeride),
}

impl From<ErreurEphemeride> for ErreurVue {
    fn from(e: ErreurEphemeride) -> Self {
        Self::Ephemeride(e)
    }
}

impl Point {
    /// Ramène chaque valeur dans ses bornes. Une valeur non finie reprend celle de `secours`.
    pub fn borner(&mut self, systeme: &Systeme, secours: &Self) {
        self.borner_sur(systeme, secours, None);
    }

    /// Les mêmes bornes, avec la plus petite distance au centre [m] quand le sol sous la caméra est connu.
    pub(crate) fn borner_sur(&mut self, systeme: &Systeme, secours: &Self, plancher: Option<f64>) {
        let fini = |v: f64, s: f64| if v.is_finite() { v } else { s };
        let plancher = plancher.unwrap_or_else(|| {
            systeme.rang(&self.ancre).map_or(0.0, |i| {
                let a = &systeme.astres()[i];
                a.figure.demi_grand_axe().0 + a.altitude_min
            })
        });
        let r = |v: Radians, s: Radians| Radians(fini(v.0, s.0));
        self.longitude = centrer(r(self.longitude, secours.longitude));
        self.latitude = Radians(
            r(self.latitude, secours.latitude)
                .0
                .clamp(-LATITUDE_MAX, LATITUDE_MAX),
        );
        let d = fini(self.distance.0, secours.distance.0);
        self.distance = Metres(d.clamp(plancher, DISTANCE_MAX));
        self.champ = Radians(r(self.champ, secours.champ).0.clamp(CHAMP_MIN, CHAMP_MAX));
        // Au-dessus du corps visé, l'horizon est à un quart de tour du regard : on lève les yeux jusqu'au zénith. Loin de tout,
        // l'image peut avoir la tête en bas.
        let haut = if self.cible == self.ancre { PI } else { FRAC_PI_2 };
        let e = |v: Radians, s: Radians, max: f64| Radians(r(v, s).0.clamp(-max, max));
        self.ecart = (
            e(self.ecart.0, secours.ecart.0, FRAC_PI_2),
            e(self.ecart.1, secours.ecart.1, haut),
        );
        self.cap = centrer(r(self.cap, secours.cap));
        self.correction = fini(self.correction, secours.correction).clamp(-CORRECTION_MAX, CORRECTION_MAX);
    }

    /// Axes de l'orbite de la caméra : ceux du corps, ou les mêmes sans la rotation diurne.
    pub fn repere(&self, systeme: &Systeme, t: Instant<Tai>) -> Result<Matrice3, ErreurVue> {
        let i = rang(systeme, &self.ancre)?;
        let m = systeme.astres()[i].rotation.matrice(t);
        Ok(if self.solidaire { m } else { equatorial(m.0[2]) })
    }

    pub fn camera(&self, systeme: &Systeme, t: Instant<Tai>) -> Result<Camera, ErreurVue> {
        let tdb = t.vers_tt().vers_tdb();
        let corps = |n: &Nom| Ok::<_, ErreurVue>(systeme.astres()[rang(systeme, n)?].corps);
        let ancre = systeme.ephemeride().etat(corps(&self.ancre)?, tdb)?;
        let repere = self.repere(systeme, t)?;
        let vertical = repere
            .transposee()
            .appliquer(direction(self.longitude, self.latitude));
        let position = Position::new(ancre.position.v + vertical * self.distance.0);
        let (vers, haut) = if self.cible == self.ancre {
            (-vertical, repere.0[2])
        } else {
            let cible = systeme.ephemeride().vue(corps(&self.cible)?, position, tdb)?;
            (cible.vers.v, vertical)
        };
        let mut axes = regard(vers, haut);
        if self.cible == self.ancre && self.cap.0 != 0.0 {
            axes = Matrice3::autour_z(-self.cap.0).apres(&axes);
        }
        let (droite, haut) = (self.ecart.0.0, self.ecart.1.0);
        let axes = Matrice3::autour_x(haut)
            .apres(&Matrice3::autour_y(-droite))
            .apres(&axes);
        Ok(Camera {
            position,
            vitesse: ancre.vitesse,
            axes,
            champ: self.champ,
        })
    }
}

impl Point {
    /// Réduit l'écart vers la droite à `limite` sans changer la direction du regard : le cap et la hauteur prennent le reste.
    /// À zéro, l'horizon est droit. Presque à la verticale du sol, il faudrait pour cela faire tourner l'image sur elle-même :
    /// c'est le regard qui cède, d'un angle qui ne se voit pas.
    pub(crate) fn redresser(&mut self, limite: f64) {
        let penche = acos((cos(self.ecart.0.0) * cos(self.ecart.1.0)).clamp(-1.0, 1.0));
        let exces = self.ecart.0.0 - self.ecart.0.0.clamp(-limite, limite);
        self.ecart.0.0 -= exces * (1.0 - ((penche - A_PIC) / A_PIC).clamp(0.0, 1.0));
        let (d, h) = (self.ecart.0.0, self.ecart.1.0);
        if d.abs() <= limite {
            return;
        }
        let voulu = limite.copysign(d);
        let vers = |d: f64, h: f64| atan2(sin(d) * cos(h), sin(h));
        let haut = acos((cos(d) * cos(h) / cos(voulu)).clamp(-1.0, 1.0)).copysign(h);
        self.cap = centrer(Radians(self.cap.0 + vers(d, h) - vers(voulu, haut)));
        self.ecart = (Radians(voulu), Radians(haut));
    }
}

/// Dans un demi-tour de chaque côté de zéro. Un angle déjà dans ces bornes garde tous ses bits.
pub(crate) fn centrer(a: Radians) -> Radians {
    if a.0.abs() <= PI { a } else { a.centre() }
}

pub(crate) fn rang(systeme: &Systeme, nom: &Nom) -> Result<usize, ErreurVue> {
    systeme
        .rang(nom)
        .ok_or_else(|| ErreurVue::CorpsInconnu(nom.clone()))
}

pub fn direction(longitude: Radians, latitude: Radians) -> Vec3 {
    let c = cos(latitude.0);
    Vec3::new(c * cos(longitude.0), c * sin(longitude.0), sin(latitude.0))
}

/// Inverse de [`direction`]. La longitude d'un pôle vaut zéro.
pub fn angles(d: Vec3) -> (Radians, Radians) {
    let r = racine(d.x * d.x + d.y * d.y);
    let lat = asin((d.z / d.norme()).clamp(-1.0, 1.0));
    (Radians(if r > 0.0 { atan2(d.y, d.x) } else { 0.0 }), Radians(lat))
}

/// Repère droit d'axe z donné, dont x est le plus proche possible de l'équinoxe.
fn equatorial(pole: Vec3) -> Matrice3 {
    let x = Vec3::new(1.0, 0.0, 0.0);
    // Le pôle d'aucun corps du système solaire n'approche l'équinoxe : Uranus en reste à 77°.
    let x = (x - pole * pole.x).unitaire().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    Matrice3([x, pole.vectoriel(x), pole])
}

/// Axes d'une caméra tournée vers `vers`, l'image dressée selon `haut`.
fn regard(vers: Vec3, haut: Vec3) -> Matrice3 {
    let arriere = -vers.unitaire().unwrap_or(Vec3::new(0.0, 1.0, 0.0));
    let secours = [Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0)];
    let droite = [haut, secours[0], secours[1]]
        .into_iter()
        .map(|h| h.vectoriel(arriere))
        // Une visée le long de la verticale n'a pas de droite : on en prend une autre, fixe.
        .find(|d| d.norme() > 1e-4)
        .and_then(Vec3::unitaire)
        .unwrap_or(Vec3::new(1.0, 0.0, 0.0));
    // Presque le long de la verticale, `droite` garde l'arrondi d'une petite différence : on redresse par le haut.
    let haut = arriere.vectoriel(droite).unitaire().unwrap_or(haut);
    Matrice3([haut.vectoriel(arriere), haut, arriere])
}
