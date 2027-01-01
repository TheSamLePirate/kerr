//! Conduite de la caméra : gestes, inertie et passages d'un corps à l'autre, en temps réel de l'hôte.
//!
//! Le point visé est décidé tout de suite. Seule l'image met du temps à y arriver : une sauvegarde prise pendant un
//! passage garde la destination.

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{FRAC_PI_2, PI, acos, cos, exp, ln, racine, sin};
use kerr_mesures::repere::{Matrice3, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, Instant, Tai};
use kerr_monde::systeme::Systeme;

use crate::elan::{self, Allure, Elan, PAS};
use crate::point::{Camera, ErreurVue, HAUT_MAX, LATITUDE_MAX, Point, angles, centrer, direction, rang};

/// Constante de temps des gestes [s] : l'image suit la main sans à-coup ni retard sensible.
const SUIVI: f64 = 0.06;
/// Durée d'un passage : une part fixe, puis une part par facteur e de distance parcourue.
const PASSAGE_BASE: f64 = 1.0;
const PASSAGE_PAR_E: f64 = 0.12;
const PASSAGE_MAX: f64 = 4.0;
/// Hauteur gardée au-dessus d'un corps traversé par le trajet, en rayons.
const GARDE: f64 = 0.05;
/// Hauteur gardée au-dessus du sol [m] : celle d'un regard debout.
pub const DEBOUT: f64 = 1.7;

/// Altitudes, en rayons, entre lesquelles le regard passe de l'image à l'horizon. Terre : de 1 300 à 190 km.
const LOIN: f64 = 0.2;
const PRES: f64 = 0.03;

/// Hauteurs [m] entre lesquelles on passe de la marche au vol.
const MARCHE: f64 = 3.0;
const VOL: f64 = 12.0;
/// Part de la hauteur choisie que le relief laisse toujours sous la caméra.
const RELIEF: f64 = 0.5;
/// Temps mis à suivre le relief [s].
const SOUPLESSE: f64 = 0.2;
/// Pas de calcul d'un déplacement, et plus grand angle fait en un pas [rad].
const PAS_PAR_SECONDE: f64 = 120.0;
const PAS_MAX: f64 = 0.2;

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
    /// Distance du centre au sol sous la caméra [m], une fois ce sol connu.
    sol: Option<f64>,
    /// Ce que le joueur tient enfoncé, et l'allure atteinte.
    elan: Elan,
    allure: Allure,
    /// Hauteur choisie au départ du mouvement [m] : le relief qui monte ne la réduit pas de plus de moitié.
    tenue: Option<f64>,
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
            sol: None,
            elan: Elan::default(),
            allure: Allure::default(),
            tenue: None,
        }
    }

    /// Reprend une vue enregistrée, au-dessus du sol qu'elle survolait. Sans lui, une caméra posée au sol remonterait au plancher
    /// de la scène : le relief n'est pas encore chargé. Un sol à plus d'un centième du rayon n'est pas cru.
    pub fn rouvrir(systeme: &Systeme, mut point: Point, sol: Option<f64>) -> Self {
        let figure = systeme.rang(&point.ancre).map(|i| systeme.astres()[i].figure);
        let sol = sol.filter(|s| {
            figure.is_some_and(|f| (0.99 * f.demi_petit_axe().0..=1.01 * f.demi_grand_axe().0).contains(s))
        });
        let brut = point.clone();
        point.borner_sur(systeme, &brut, sol.map(|s| s + DEBOUT));
        Self {
            montre: point.clone(),
            destination: point,
            passage: None,
            pose: None,
            sol,
            elan: Elan::default(),
            allure: Allure::default(),
            tenue: None,
        }
    }

    /// Distance du centre au sol sous la destination [m], si ce sol est connu.
    pub fn sol(&self) -> Option<f64> {
        self.sol
    }

    /// Ce que le joueur a choisi, même si l'image n'y est pas encore.
    pub fn destination(&self) -> &Point {
        &self.destination
    }
    /// Ce que l'image montre, une fois tout passage fini.
    pub fn montre(&self) -> &Point {
        &self.montre
    }
    /// Correction d'exposition montrée [diaphragmes].
    pub fn correction(&self) -> f64 {
        self.montre.correction
    }
    pub fn en_passage(&self) -> bool {
        self.passage.is_some()
    }

    /// Hauteur de la dernière caméra montrée au-dessus du sol [m], telle que l'image la connaît. Les gestes s'y mesurent, et la
    /// caméra ne descend pas plus bas que lui.
    pub fn survoler(&mut self, systeme: &Systeme, hauteur: f64) {
        // En passage, l'image n'est pas encore au-dessus de la destination.
        if self.passage.is_some() {
            return;
        }
        let ici = systeme.rang(&self.montre.ancre);
        self.sol = self
            .pose
            .filter(|p| Some(p.astre) == ici && hauteur.is_finite())
            .map(|p| p.ecart.norme() - hauteur);
    }
    fn plancher(&self) -> Option<f64> {
        self.sol.map(|s| s + DEBOUT)
    }

    pub fn geste(&mut self, systeme: &Systeme, g: Geste) {
        let (avant, sol, plancher) = (self.destination.clone(), self.sol, self.plancher());
        let p = &mut self.destination;
        let rayon = systeme
            .rang(&p.ancre)
            .map_or(0.0, |i| systeme.astres()[i].figure.demi_grand_axe().0);
        let pied = sol.unwrap_or(rayon);
        // Au ras du sol, un geste garde de quoi avancer et remonter.
        let altitude = (p.distance.0 - pied).max(if sol.is_some() { DEBOUT } else { 0.0 });
        // Le sol suit la main : le même geste tourne moins quand on est près, ou à la loupe.
        let angle = (p.champ.0 * altitude / rayon.max(1.0)).min(PI);
        // De loin, le regard s'écarte dans l'image. Près du sol, il tourne autour de la verticale : l'horizon reste droit.
        let pres = pres(p, altitude, rayon);
        // Vers la droite et vers le haut de l'image, puis vers l'est et vers le nord.
        let (x, y) = (-g.orbite.0 * angle, g.orbite.1 * angle);
        let (c, s) = if p.cible == p.ancre {
            (cos(p.cap.0), sin(p.cap.0))
        } else {
            (1.0, 0.0)
        };
        // Un degré de longitude est plus court loin de l'équateur : sans cela, on ne marcherait pas droit devant soi.
        let est = 1.0 + (cos(p.latitude.0) - 1.0) * pres;
        p.longitude.0 += (x * c + y * s) / est;
        p.latitude.0 += y * c - x * s;
        p.distance = Metres(pied + altitude * exp(-0.18 * g.approche));
        p.ecart.0.0 += g.regard.0 * p.champ.0 * (1.0 - pres);
        p.cap.0 += g.regard.0 * p.champ.0 * pres;
        // Baisser les yeux s'arrête un quart de tour sous le corps. Une image déjà plus renversée le reste.
        let (bas, haut) = (p.ecart.1.0.min(-FRAC_PI_2), p.ecart.1.0.max(HAUT_MAX));
        p.ecart.1.0 = (p.ecart.1.0 + g.regard.1 * p.champ.0).clamp(bas, haut);
        dresser(p, pres);
        p.champ.0 *= exp(-0.12 * g.loupe);
        p.borner_sur(systeme, &avant, plancher);
    }

    /// Ce que le joueur tient enfoncé, jusqu'au prochain appel.
    pub fn tenir(&mut self, elan: Elan) {
        self.elan = elan;
    }

    /// Avance la destination de ce que les touches tenues ont demandé pendant `dt` secondes.
    fn mouvoir(&mut self, systeme: &Systeme, t: Instant<Tai>, dt: f64) -> Result<(), ErreurVue> {
        // Un passage conduit seul. L'élan d'avant ne détourne pas la vue d'arrivée, une touche encore tenue repart après.
        if self.passage.is_some() {
            self.allure = Allure::default();
        }
        if self.passage.is_some() || (self.elan == Elan::default() && self.allure.nulle()) {
            self.tenue = None;
            return Ok(());
        }
        // Un pas trop long prendrait un virage à angle droit.
        let n = (dt * PAS_PAR_SECONDE).ceil().max(1.0);
        for _ in 0..n as u32 {
            let (deplacement, regard) = self.allure.avancer(&self.elan, dt / n);
            if regard != [0.0; 2] {
                self.geste(
                    systeme,
                    Geste {
                        regard: (regard[0], regard[1]),
                        ..Geste::default()
                    },
                );
            }
            if deplacement != [0.0; 3] {
                self.deplacer(systeme, t, deplacement, dt / n)?;
            }
        }
        if self.allure.immobile() {
            self.tenue = None;
        }
        Ok(())
    }

    /// Un pas : `part` est le chemin en parts de la hauteur, vers l'avant, la droite et le haut.
    fn deplacer(
        &mut self,
        systeme: &Systeme,
        t: Instant<Tai>,
        part: [f64; 3],
        dt: f64,
    ) -> Result<(), ErreurVue> {
        // Prendre les commandes libère le regard : il cesse de suivre un autre corps, sans que l'image bouge.
        for d in [&mut self.destination, &mut self.montre] {
            if d.cible != d.ancre {
                attacher(d, systeme, t, d.ancre.clone())?;
            }
        }
        let ici = rang(systeme, &self.destination.ancre)?;
        let rayon = |i: usize| systeme.astres()[i].figure.demi_grand_axe().0;
        // Le relief qui monte pousse la caméra avant qu'elle ne le touche. Un marcheur suit aussi le sol qui descend.
        let pied = self
            .sol
            .unwrap_or(rayon(ici) + systeme.astres()[ici].altitude_min - DEBOUT);
        let avant = (self.destination.distance.0 - pied).max(DEBOUT);
        let tenue = *self.tenue.get_or_insert(avant);
        let mut hauteur = avant;
        if self.sol.is_some() {
            let garde = avant.max(tenue * RELIEF);
            let voulue = garde + (tenue - garde) * a_pied(tenue);
            hauteur += (voulue - avant) * (1.0 - exp(-dt / SOUPLESSE));
        }
        // Le corps le plus proche règle l'allure.
        let tdb = t.vers_tt().vers_tdb();
        let position = self.destination.camera(systeme, t)?.position;
        let mut hauteurs = vec![hauteur];
        for (i, a) in systeme.astres().iter().enumerate().filter(|(i, _)| *i != ici) {
            let centre = systeme.ephemeride().etat(a.corps, tdb)?.position;
            hauteurs.push(((position - centre).v.norme() - rayon(i)).max(DEBOUT));
        }
        let echelle = elan::hauteur_douce(hauteurs.iter().copied()) + PAS;
        let chemin = part.map(|p| p * echelle);

        // La main et l'image avancent du même pas : le retard de l'une sur l'autre reste celui des gestes.
        let ensemble = self.montre == self.destination;
        let plancher = self.plancher();
        let releve = hauteur - avant;
        for d in [&mut self.destination, &mut self.montre] {
            d.distance.0 += releve;
            glisser(d, systeme, t, (pied, rayon(ici)), chemin)?;
            let secours = d.clone();
            d.borner_sur(systeme, &secours, plancher);
        }
        if ensemble {
            self.montre = self.destination.clone();
        }
        let apres = (self.destination.distance.0 - pied).max(DEBOUT);
        self.tenue = Some((tenue * apres / hauteur).max(DEBOUT));
        self.rejoindre_le_plus_proche(systeme, t, &hauteurs, ici)
    }

    /// Un autre corps est devenu nettement plus proche : la caméra s'y attache, sans que l'image bouge.
    fn rejoindre_le_plus_proche(
        &mut self,
        systeme: &Systeme,
        t: Instant<Tai>,
        hauteurs: &[f64],
        ici: usize,
    ) -> Result<(), ErreurVue> {
        let autres = (0..systeme.astres().len()).filter(|i| *i != ici);
        let Some((vers, _)) = autres
            .zip(&hauteurs[1..])
            .filter(|(_, h)| **h < 0.5 * hauteurs[0])
            .min_by(|a, b| a.1.total_cmp(b.1))
        else {
            return Ok(());
        };
        let nom = &systeme.astres()[vers].nom;
        attacher(&mut self.destination, systeme, t, nom.clone())?;
        attacher(&mut self.montre, systeme, t, nom.clone())?;
        self.sol = None;
        self.tenue = None;
        Ok(())
    }

    pub fn corriger_exposition(&mut self, systeme: &Systeme, diaphragmes: f64) {
        let avant = self.destination.clone();
        self.destination.correction += diaphragmes;
        let plancher = self.plancher();
        self.destination.borner_sur(systeme, &avant, plancher);
    }

    /// Change de point de vue. L'image y va en continu, sauf `coupe` ou si rien n'a encore été montré.
    pub fn aller(&mut self, systeme: &Systeme, mut point: Point, coupe: bool) -> Result<(), ErreurVue> {
        for n in [&point.ancre, &point.cible] {
            rang(systeme, n)?;
        }
        let avant = self.destination.clone();
        // Regarder ailleurs, monter ou descendre tout droit : le sol sous la caméra reste le même.
        let lieu = |p: &Point| (p.ancre.clone(), p.solidaire, p.longitude, p.latitude);
        self.sol = self.sol.filter(|_| lieu(&point) == lieu(&avant));
        let plancher = self.plancher();
        point.borner_sur(systeme, &avant, plancher);
        self.tenue = None;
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
        self.mouvoir(systeme, t, dt)?;
        self.suivre(1.0 - exp(-dt / SUIVI));
        // Le relief monte sous une caméra qui avance : elle passe au-dessus, puis retrouve sa hauteur.
        if let Some(p) = self.plancher() {
            self.montre.distance.0 = self.montre.distance.0.max(p);
        }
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
        // Au plus court : la tête en bas, monter le regard passe par la verticale du ciel.
        m.ecart.1.0 += centrer(Radians(d.ecart.1.0 - m.ecart.1.0)).0 * k;
        m.cap = centrer(Radians(m.cap.0 + centrer(Radians(d.cap.0 - m.cap.0)).0 * k));
        m.correction = vers(m.correction, d.correction);
    }
}

/// À 1, on marche : le regard ne fait ni monter ni descendre.
fn a_pied(hauteur: f64) -> f64 {
    1.0 - lisse((hauteur - MARCHE) / (VOL - MARCHE))
}

/// Déplace une vue de `chemin` mètres vers l'avant du regard, la droite et le haut. `pied` et `rayon` : distances du centre au
/// sol et à l'équateur.
fn glisser(
    d: &mut Point,
    systeme: &Systeme,
    t: Instant<Tai>,
    (pied, rayon): (f64, f64),
    chemin: [f64; 3],
) -> Result<(), ErreurVue> {
    let repere = d.repere(systeme, t)?;
    let axes = d.camera(systeme, t)?.axes.0;
    let axes = [axes[0], axes[1], -axes[2]].map(|v| repere.appliquer(v));
    let [droite, haut, avant] = axes;
    let p = direction(d.longitude, d.latitude);
    let hauteur = (d.distance.0 - pied).max(DEBOUT);
    let pres = pres(d, hauteur, rayon);
    // À pied, lever les yeux ne fait pas décoller. Les baisser fait descendre, jusqu'à la hauteur des yeux.
    let devant = p.vectoriel(droite).unitaire().unwrap_or(avant);
    let a_plat = if avant.scalaire(p) * chemin[0] > 0.0 {
        a_pied(hauteur)
    } else {
        1.0 - ((hauteur - DEBOUT) / (MARCHE - DEBOUT)).clamp(0.0, 1.0)
    };
    let avant = (avant * (1.0 - a_plat) + devant * a_plat)
        .unitaire()
        .unwrap_or(devant);
    let monter = (haut * (1.0 - pres) + p * pres).unitaire().unwrap_or(p);
    let droit = avant * chemin[0];
    let autour = droite * chemin[1] + monter * chemin[2];

    // En proportion de la hauteur, comme la vitesse : le sol s'approche sans jamais être atteint d'un coup.
    let vertical = (droit + autour).scalaire(p);
    let h = (hauteur + PAS) * exp(vertical / (hauteur + PAS)) - PAS;
    // Le long du sol : sur un grand cercle, sans tourner la tête.
    let distance = pied + hauteur;
    let plat = |v: Vec3| v - p * v.scalaire(p);
    let long = plat(droit + autour);
    let (mut q, mut tourne) = (p, axes);
    if let Some(u) = long.unitaire() {
        let angle = (long.norme() / distance).min(PAS_MAX);
        let axe = p.vectoriel(u);
        q = elan::tourner(p, axe, angle).unitaire().unwrap_or(p);
        tourne = axes.map(|v| elan::tourner(v, axe, angle));
    }
    // Loin du sol, aller vers l'avant est une ligne droite : le regard garde sa direction parmi les étoiles.
    if let Some(u) = plat(droit).unitaire().filter(|_| pres < 1.0) {
        let angle = (plat(droit).norme() / distance).min(PAS_MAX) * (1.0 - pres);
        tourne = tourne.map(|v| elan::tourner(v, p.vectoriel(u), -angle));
    }
    (d.longitude, d.latitude) = angles(q);
    d.distance = Metres(pied + h.max(DEBOUT));
    if d.cible == d.ancre {
        orienter(d, q, tourne);
        dresser(d, pres);
    }
    Ok(())
}

/// Exprime la même caméra autour de ce corps, qui devient aussi celui du regard. L'image ne bouge pas.
fn attacher(d: &mut Point, systeme: &Systeme, t: Instant<Tai>, nom: Nom) -> Result<(), ErreurVue> {
    let camera = d.camera(systeme, t)?;
    let corps = systeme.astres()[rang(systeme, &nom)?].corps;
    let centre = systeme.ephemeride().etat(corps, t.vers_tt().vers_tdb())?.position;
    let meme = d.ancre == nom;
    (d.ancre, d.cible) = (nom.clone(), nom);
    let repere = d.repere(systeme, t)?;
    let [droite, haut, arriere] = camera.axes.0;
    let axes = [droite, haut, -arriere].map(|v| repere.appliquer(v));
    if !meme {
        let vers = repere.appliquer((camera.position - centre).v);
        (d.longitude, d.latitude) = angles(vers.unitaire().unwrap_or(vers));
        d.distance = Metres(vers.norme());
    }
    orienter(d, direction(d.longitude, d.latitude), axes);
    let secours = d.clone();
    // La place est déjà libre : seul le sol, une fois connu, relève la caméra.
    d.borner_sur(systeme, &secours, Some(0.0));
    Ok(())
}

/// Donne à une vue de son propre corps la droite, le haut et l'avant voulus.
fn orienter(d: &mut Point, p: Vec3, axes: [Vec3; 3]) {
    let (cap, x, y) = elan::orientation(p, axes);
    (d.cap, d.ecart) = (Radians(cap), (Radians(x), Radians(y)));
}

/// Part de « près du sol » : à 1, le regard tourne autour de la verticale et l'horizon reste droit.
fn pres(p: &Point, altitude: f64, rayon: f64) -> f64 {
    if p.cible == p.ancre {
        1.0 - lisse((altitude / rayon.max(1.0) - PRES) / (LOIN - PRES))
    } else {
        0.0
    }
}

/// Redresse l'image à mesure qu'on approche du sol.
fn dresser(p: &mut Point, pres: f64) {
    if pres > 0.0 {
        let limite = 1.0 - pres;
        p.ecart.1.0 = p.ecart.1.0.clamp(-HAUT_MAX * limite, HAUT_MAX);
        p.redresser(FRAC_PI_2 * limite);
    }
}

fn lisse(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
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

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_mesures::math::cos;

    const O: Vec3 = Vec3::NUL;
    const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const Z: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    fn proche(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12 * b.abs().max(1.0), "{a} au lieu de {b}");
    }
    fn ici(a: Vec3, b: Vec3) {
        assert!(
            (a - b).norme() < 1e-12 * b.norme().max(1.0),
            "{a:?} au lieu de {b:?}"
        );
    }
    fn memes_axes(a: &Matrice3, b: &Matrice3) {
        for (a, b) in a.0.into_iter().zip(b.0) {
            ici(a, b);
        }
    }
    fn camera(position: Vec3, vitesse: Vec3, axes: Matrice3, champ: f64) -> Camera {
        Camera {
            position: Position::new(position),
            vitesse: Vitesse::new(vitesse),
            axes,
            champ: Radians(champ),
        }
    }
    fn en(position: Vec3) -> Camera {
        camera(position, O, Matrice3::IDENTITE, 1.0)
    }

    #[test]
    fn toute_orientation_revient_de_son_quaternion() {
        // Le demi-tour autour de chaque axe prend chacune des quatre composantes à son tour.
        let angles = [-3.0, -1.7, -0.4, 0.0, 0.3, 1.2, 2.9, PI];
        for a in angles {
            for b in angles {
                for c in angles {
                    let m = Matrice3::autour_x(a)
                        .apres(&Matrice3::autour_y(b))
                        .apres(&Matrice3::autour_z(c));
                    let q = quaternion(&m);
                    proche(q.iter().map(|x| x * x).sum(), 1.0);
                    // La composante la plus grande vaut au moins la moitié : la division reste sûre.
                    assert!(q.iter().any(|x| x.abs() >= 0.5 - 1e-12));
                    memes_axes(&matrice(q), &m);
                }
            }
        }
    }

    #[test]
    fn les_axes_tournent_au_plus_court_et_a_vitesse_constante() {
        type Tour = fn(f64) -> Matrice3;
        for tour in [Matrice3::autour_x as Tour, Matrice3::autour_y, Matrice3::autour_z] {
            for s in [0.0, 0.2, 0.5, 0.9, 1.0] {
                for a in [-3.0, -0.5, 1e-10, 1e-5, 0.7, 3.1] {
                    memes_axes(&entre_axes(&Matrice3::IDENTITE, &tour(a), s), &tour(a * s));
                    memes_axes(&entre_axes(&tour(0.4), &tour(0.4 + a), s), &tour(0.4 + a * s));
                }
                // Quatre radians dans un sens : l'autre sens est plus court.
                let court = 4.0 - 2.0 * PI;
                memes_axes(&entre_axes(&Matrice3::IDENTITE, &tour(4.0), s), &tour(court * s));
            }
        }
    }

    #[test]
    fn les_directions_suivent_le_grand_cercle() {
        ici(
            entre_directions(X, Y, 1.0 / 3.0),
            Vec3::new(cos(PI / 6.0), 0.5, 0.0),
        );
        let v = Vec3::new(cos(2.0), 0.0, sin(2.0));
        ici(entre_directions(X, v, 0.25), Vec3::new(cos(0.5), 0.0, sin(0.5)));
        // Presque confondues : le calcul par l'angle n'aurait plus de chiffres.
        let v = Vec3::new(1.0, 1e-8, 0.0).unitaire().unwrap();
        ici(entre_directions(X, v, 0.5) * 1e8, Vec3::new(1e8, 0.5, 0.0));
        // Opposées : à mi-chemin, une perpendiculaire, puis l'arrivée exacte.
        for u in [X, Y, Z, Vec3::new(0.1, 0.0, 0.99).unitaire().unwrap()] {
            let milieu = entre_directions(u, -u, 0.5);
            assert!(milieu.scalaire(u).abs() < 1e-12);
            proche(milieu.norme(), 1.0);
            ici(entre_directions(u, -u, 1.0), -u);
        }
    }

    /// À mi-temps d'une moitié, la distance au corps quitté ou rejoint est la moyenne géométrique de ses bouts.
    #[test]
    fn le_trajet_ralentit_pres_de_chaque_corps() {
        for (l, a, b) in [(1000.0, 2.0, 30.0), (5.0, 7.0, 0.1), (3.8e8, 6.5e6, 1.9e6)] {
            for (s, voulu) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)] {
                proche(progression(l, a, b, s), voulu);
            }
            let quitte = a + l * progression(l, a, b, 0.25);
            proche(quitte / racine(a * (a + l / 2.0)), 1.0);
            let rejoint = b + l * (1.0 - progression(l, a, b, 0.75));
            proche(rejoint / racine(b * (b + l / 2.0)), 1.0);
        }
        proche(progression(0.0, 1.0, 1.0, 0.3), 0.3);
    }

    #[test]
    fn la_duree_suit_le_logarithme_du_chemin() {
        // Corps au centre : dix fois plus près prend une part par facteur e, dans les deux sens.
        for (a, b) in [(X * 70.0, Y * 7.0), (X * 7.0, Y * 70.0)] {
            proche(duree(true, &en(a), O, &en(b), O), 1.0 + 0.12 * ln(10.0));
        }
        // D'un corps à l'autre, à 100 l'un de l'autre : 10 du premier, 4 du second.
        let (a, b) = (en(X * 20.0), en(X * 120.0));
        proche(
            duree(false, &a, X * 10.0, &b, X * 116.0),
            1.0 + 0.12 * ln(11.0 * 26.0),
        );
        proche(duree(true, &en(X), O, &en(X * 1e30), O), 4.0);
    }

    #[test]
    fn autour_d_un_corps_le_trajet_est_un_arc() {
        let centre = Vec3::new(50.0, -20.0, 7.0);
        let a = camera(centre + X * 2.0, X * 3.0, Matrice3::IDENTITE, 0.2);
        let b = camera(centre + Y * 8.0, Y * 5.0, Matrice3::autour_z(1.0), 0.8);
        let bout = (centre, 1.0);
        let c = trajet(true, (&a, bout), (&b, bout), 0.5);
        ici(c.position.v - centre, (X + Y).unitaire().unwrap() * 4.0);
        ici(c.vitesse.v, X * 1.5 + Y * 2.5);
        proche(c.champ.0, 0.4);
        memes_axes(&c.axes, &Matrice3::autour_z(0.5));
        let quart = trajet(true, (&a, bout), (&b, bout), 0.25);
        ici(quart.vitesse.v, X * 2.25 + Y * 1.25);
        proche((quart.position.v - centre).norme(), 2.0 * racine(2.0));
    }

    #[test]
    fn un_corps_sur_le_chemin_se_contourne_a_sa_garde() {
        let (ca, cb) = (O, X * 1000.0);
        // Départ derrière le corps, légèrement de côté : la ligne droite le traverse.
        let (a, b) = (en(Vec3::new(-3.0, 0.1, 0.0)), en(X * 990.0));
        let mut touche = 0;
        for i in 0..=1000 {
            let s = f64::from(i) / 1000.0;
            let p = trajet(false, (&a, (ca, 1.0)), (&b, (cb, 2.0)), s).position.v;
            let d = (p - ca).norme();
            assert!(d > 1.05 - 1e-12 && (p - cb).norme() > 2.1 - 1e-12, "{s}");
            touche += i32::from((d - 1.05).abs() < 1e-12);
        }
        assert!(touche > 10, "la garde n'a jamais servi");
        // Une vue plus basse que la garde n'est pas repoussée.
        let bas = en(X * -1.01);
        ici(
            trajet(false, (&bas, (ca, 1.0)), (&b, (cb, 2.0)), 0.0).position.v,
            bas.position.v,
        );
    }
}
