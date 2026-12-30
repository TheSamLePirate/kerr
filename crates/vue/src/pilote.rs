//! Conduite de la caméra : gestes, inertie et passages d'un corps à l'autre, en temps réel de l'hôte.
//!
//! Le point visé est décidé tout de suite. Seule l'image met du temps à y arriver : une sauvegarde prise pendant un
//! passage garde la destination.

use kerr_mesures::angle::Radians;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{PI, acos, exp, ln, racine, sin};
use kerr_mesures::repere::{Matrice3, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Tai};
use kerr_monde::systeme::Systeme;

use crate::point::{Camera, ErreurVue, LATITUDE_MAX, Point, angles, centrer, direction, rang};

/// Constante de temps des gestes [s] : l'image suit la main sans à-coup ni retard sensible.
const SUIVI: f64 = 0.06;
/// Durée d'un passage : une part fixe, puis une part par facteur e de distance parcourue.
const PASSAGE_BASE: f64 = 1.0;
const PASSAGE_PAR_E: f64 = 0.12;
const PASSAGE_MAX: f64 = 4.0;
/// Hauteur gardée au-dessus d'un corps traversé par le trajet, en rayons.
const GARDE: f64 = 0.05;

/// Geste continu du joueur, dans l'unité de l'image : 1 vaut la hauteur de la fenêtre.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Geste {
    pub orbite: (f64, f64),
    /// Positif : approcher. Un cran de molette vaut 1.
    pub approche: f64,
    pub regard: (f64, f64),
    /// Positif : champ plus étroit.
    pub loupe: f64,
}

/// Dernière image montrée, attachée à un corps : le départ exact du passage suivant, même en plein passage.
#[derive(Clone, Copy, Debug)]
struct Pose {
    astre: usize,
    /// De ce corps à la caméra [m], axes inertiels.
    ecart: Vec3,
    camera: Camera,
}

#[derive(Clone, Debug)]
struct Passage {
    depart: Pose,
    ecoule: f64,
    /// Fixée à la première image, une fois les deux bouts connus.
    duree: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Pilote {
    destination: Point,
    /// Point montré, qui rejoint la destination.
    montre: Point,
    passage: Option<Passage>,
    pose: Option<Pose>,
}

impl Pilote {
    pub fn new(systeme: &Systeme, mut point: Point) -> Self {
        let brut = point.clone();
        point.borner(systeme, &brut);
        Self {
            montre: point.clone(),
            destination: point,
            passage: None,
            pose: None,
        }
    }

    /// Ce que le joueur a choisi, même si l'image n'y est pas encore.
    pub fn destination(&self) -> &Point {
        &self.destination
    }
    /// Correction d'exposition montrée [diaphragmes].
    pub fn correction(&self) -> f64 {
        self.montre.correction
    }
    pub fn en_passage(&self) -> bool {
        self.passage.is_some()
    }

    pub fn geste(&mut self, systeme: &Systeme, g: Geste) {
        let avant = self.destination.clone();
        let p = &mut self.destination;
        let rayon = systeme
            .rang(&p.ancre)
            .map_or(0.0, |i| systeme.astres()[i].figure.demi_grand_axe().0);
        let altitude = (p.distance.0 - rayon).max(0.0);
        // Le sol suit la main : le même geste tourne moins quand on est près, ou à la loupe.
        let angle = (p.champ.0 * altitude / rayon.max(1.0)).min(PI);
        p.longitude.0 -= g.orbite.0 * angle;
        p.latitude.0 += g.orbite.1 * angle;
        p.distance = Metres(rayon + altitude * exp(-0.18 * g.approche));
        p.ecart.0.0 += g.regard.0 * p.champ.0;
        p.ecart.1.0 += g.regard.1 * p.champ.0;
        p.champ.0 *= exp(-0.12 * g.loupe);
        p.borner(systeme, &avant);
    }

    pub fn corriger_exposition(&mut self, systeme: &Systeme, diaphragmes: f64) {
        let avant = self.destination.clone();
        self.destination.correction += diaphragmes;
        self.destination.borner(systeme, &avant);
    }

    /// Change de point de vue. L'image y va en continu, sauf `coupe` ou si rien n'a encore été montré.
    pub fn aller(&mut self, systeme: &Systeme, mut point: Point, coupe: bool) -> Result<(), ErreurVue> {
        for n in [&point.ancre, &point.cible] {
            rang(systeme, n)?;
        }
        let avant = self.destination.clone();
        point.borner(systeme, &avant);
        self.passage = self.pose.filter(|_| !coupe).map(|depart| Passage {
            depart,
            ecoule: 0.0,
            duree: None,
        });
        // L'exposition rejoint la nouvelle consigne en douceur, comme après un geste.
        self.montre = Point {
            correction: if coupe {
                point.correction
            } else {
                self.montre.correction
            },
            ..point.clone()
        };
        self.destination = point;
        Ok(())
    }

    /// Même caméra, exprimée autour d'un autre corps ou dans d'autres axes. L'image ne bouge pas.
    pub fn solidariser(
        &mut self,
        systeme: &Systeme,
        t: Instant<Tai>,
        solidaire: bool,
    ) -> Result<(), ErreurVue> {
        for p in [&mut self.destination, &mut self.montre] {
            if p.solidaire == solidaire {
                continue;
            }
            let avant = p.repere(systeme, t)?;
            p.solidaire = solidaire;
            let apres = p.repere(systeme, t)?;
            let d = avant.transposee().appliquer(direction(p.longitude, p.latitude));
            (p.longitude, p.latitude) = angles(apres.appliquer(d));
            // L'aller-retour par les vecteurs peut dépasser la borne d'un arrondi.
            p.latitude.0 = p.latitude.0.clamp(-LATITUDE_MAX, LATITUDE_MAX);
        }
        Ok(())
    }

    /// Avance l'image de `dt` et rend la caméra à montrer.
    pub fn camera(&mut self, systeme: &Systeme, t: Instant<Tai>, dt: Duree) -> Result<Camera, ErreurVue> {
        let dt = dt.en_secondes().clamp(0.0, 1.0);
        self.suivre(1.0 - exp(-dt / SUIVI));
        let arrivee = self.montre.camera(systeme, t)?;
        let tdb = t.vers_tt().vers_tdb();
        let centre = |i: usize| {
            Ok::<_, ErreurVue>(
                systeme
                    .ephemeride()
                    .etat(systeme.astres()[i].corps, tdb)?
                    .position
                    .v,
            )
        };
        let but = rang(systeme, &self.montre.ancre)?;
        let cb = centre(but)?;
        let mut astre = but;
        let mut camera = arrivee;
        if let Some(p) = &mut self.passage {
            let ca = centre(p.depart.astre)?;
            let mut depart = p.depart.camera;
            depart.position = Position::new(ca + p.depart.ecart);
            let duree = *p
                .duree
                .get_or_insert_with(|| duree(p.depart.astre == but, &depart, ca, &arrivee, cb));
            p.ecoule += dt;
            if p.ecoule < duree {
                let s = p.ecoule / duree;
                // Départ et arrivée à vitesse et accélération nulles.
                let s = s * s * s * (s * (6.0 * s - 15.0) + 10.0);
                let rayon = |i: usize| systeme.astres()[i].figure.demi_grand_axe().0;
                let ici = (ca, rayon(p.depart.astre));
                camera = trajet(
                    p.depart.astre == but,
                    (&depart, ici),
                    (&arrivee, (cb, rayon(but))),
                    s,
                );
                if s < 0.5 {
                    astre = p.depart.astre;
                }
            } else {
                self.passage = None;
            }
        }
        self.pose = Some(Pose {
            astre,
            ecart: camera.position.v - centre(astre)?,
            camera,
        });
        Ok(camera)
    }

    fn suivre(&mut self, k: f64) {
        let (m, d) = (&mut self.montre, &self.destination);
        let vers = |a: f64, b: f64| a + (b - a) * k;
        m.longitude = centrer(Radians(
            m.longitude.0 + centrer(Radians(d.longitude.0 - m.longitude.0)).0 * k,
        ));
        m.latitude.0 = vers(m.latitude.0, d.latitude.0);
        // En proportion : aussi doux à cent kilomètres du sol qu'à un million.
        m.distance = Metres(m.distance.0 * exp(ln(d.distance.0 / m.distance.0) * k));
        m.champ.0 = m.champ.0 * exp(ln(d.champ.0 / m.champ.0) * k);
        m.ecart.0.0 = vers(m.ecart.0.0, d.ecart.0.0);
        m.ecart.1.0 = vers(m.ecart.1.0, d.ecart.1.0);
        m.correction = vers(m.correction, d.correction);
    }
}

fn duree(meme: bool, a: &Camera, ca: Vec3, b: &Camera, cb: Vec3) -> f64 {
    let (ra, rb) = ((a.position.v - ca).norme(), (b.position.v - cb).norme());
    let etendue = if meme {
        ln(ra / rb).abs()
    } else {
        let l = (b.position.v - a.position.v).norme();
        ln(1.0 + l / ra) + ln(1.0 + l / rb)
    };
    (PASSAGE_BASE + PASSAGE_PAR_E * etendue).min(PASSAGE_MAX)
}

/// Caméra à la part `s` du passage. Chaque bout vient avec le centre et le rayon de son corps.
fn trajet(
    meme: bool,
    (a, (ca, ra)): (&Camera, (Vec3, f64)),
    (b, (cb, rb)): (&Camera, (Vec3, f64)),
    s: f64,
) -> Camera {
    let (u, v) = (a.position.v - ca, b.position.v - cb);
    let (du, dv) = (u.norme(), v.norme());
    let mut position = if meme {
        // Autour du même corps : arc de cercle, distance en proportion.
        ca + entre_directions(u * (1.0 / du), v * (1.0 / dv), s) * (du * exp(ln(dv / du) * s))
    } else {
        // D'un corps à l'autre : départ et arrivée ralentis en proportion de la distance au corps quitté ou rejoint.
        let corde = b.position.v - a.position.v;
        a.position.v + corde * progression(corde.norme(), du, dv, s)
    };
    for (centre, rayon, bout) in [(ca, ra, du), (cb, rb, dv)] {
        // Une vue plus basse que la garde reste accessible : la garde ne dépasse jamais le bout du trajet.
        let libre = (rayon * (1.0 + GARDE)).min(bout);
        let d = position - centre;
        if d.norme() < libre {
            position = centre + d.unitaire().unwrap_or(u * (1.0 / du)) * libre;
        }
    }
    Camera {
        position: Position::new(position),
        vitesse: Vitesse::new(a.vitesse.v * (1.0 - s) + b.vitesse.v * s),
        axes: entre_axes(&a.axes, &b.axes, s),
        champ: Radians(a.champ.0 * exp(ln(b.champ.0 / a.champ.0) * s)),
    }
}

/// Part du chemin faite à `s`, pour une longueur `l` entre un corps vu de `a` et un autre vu de `b`.
fn progression(l: f64, a: f64, b: f64, s: f64) -> f64 {
    let demi = |r: f64, u: f64| r * (exp(ln(1.0 + l / (2.0 * r)) * u) - 1.0);
    let f = if s < 0.5 {
        demi(a, 2.0 * s)
    } else {
        l - demi(b, 2.0 * (1.0 - s))
    };
    if l > 0.0 { f / l } else { s }
}

/// Sur le grand cercle. Deux directions opposées passent par une perpendiculaire fixe.
fn entre_directions(u: Vec3, v: Vec3, s: f64) -> Vec3 {
    let c = u.scalaire(v).clamp(-1.0, 1.0);
    if c > 1.0 - 1e-12 {
        return (u * (1.0 - s) + v * s).unitaire().unwrap_or(v);
    }
    let a = acos(c);
    let travers = (v - u * c).unitaire().unwrap_or_else(|| {
        let e = if u.z.abs() < 0.9 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        u.vectoriel(e).unitaire().unwrap_or(v)
    });
    u * kerr_mesures::math::cos(a * s) + travers * sin(a * s)
}

/// Rotation la plus courte entre deux repères, parcourue à vitesse angulaire constante.
fn entre_axes(a: &Matrice3, b: &Matrice3, s: f64) -> Matrice3 {
    let (p, q) = (quaternion(a), quaternion(b));
    let c: f64 = p.iter().zip(q).map(|(x, y)| x * y).sum();
    let q = if c < 0.0 { q.map(|x| -x) } else { q };
    let c = c.abs().min(1.0);
    let angle = acos(c);
    let (u, v) = if angle < 1e-9 {
        (1.0 - s, s)
    } else {
        (sin((1.0 - s) * angle) / sin(angle), sin(s * angle) / sin(angle))
    };
    let mut r = [0.0; 4];
    for i in 0..4 {
        r[i] = p[i] * u + q[i] * v;
    }
    let n = racine(r.iter().map(|x| x * x).sum());
    matrice(r.map(|x| x / n))
}

/// (w, x, y, z) de la matrice, par sa plus grande composante : jamais de division par presque zéro.
fn quaternion(m: &Matrice3) -> [f64; 4] {
    let [a, b, c] = m.0;
    let quatre = [
        1.0 + a.x + b.y + c.z,
        1.0 + a.x - b.y - c.z,
        1.0 - a.x + b.y - c.z,
        1.0 - a.x - b.y + c.z,
    ];
    let mut k = 0;
    for i in 1..4 {
        if quatre[i] > quatre[k] {
            k = i;
        }
    }
    let (x, y, z) = (c.y - b.z, a.z - c.x, b.x - a.y);
    let (xy, xz, yz) = (a.y + b.x, a.z + c.x, b.z + c.y);
    let l = match k {
        0 => [quatre[0], x, y, z],
        1 => [x, quatre[1], xy, xz],
        2 => [y, xy, quatre[2], yz],
        _ => [z, xz, yz, quatre[3]],
    };
    let n = racine(l.iter().map(|v| v * v).sum());
    l.map(|v| v / n)
}

fn matrice([w, x, y, z]: [f64; 4]) -> Matrice3 {
    Matrice3([
        Vec3::new(
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
        ),
        Vec3::new(
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ),
        Vec3::new(
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
        ),
    ])
}
