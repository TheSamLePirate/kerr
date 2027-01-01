//! Une partie : la scène, la session qui fait autorité sur le temps, et la caméra.

use std::sync::Arc;

use kerr_contenu::ErreurContenu;
use kerr_contenu::scene::{Lire, Scene};
use kerr_langue::Titre;
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::{HauteurEllipsoidale, Metres};
use kerr_mesures::math::{atan2, cos, hypot, sin};
use kerr_mesures::repere::Position;
use kerr_mesures::temps::{DateUtc, Duree, Instant, QualiteUtc, Tai};
use kerr_mesures::unite::Unite;
use kerr_monde::figure::Geodesique;
use kerr_monde::systeme::Systeme;
use kerr_session::{
    Action, Attendu, Auteur, Canal, Champ, ErreurDocument, ErreurSauvegarde, Fabriques, IdOrdre, IdSession,
    Issue, Ordre, Permission, Quand, Refus, Session, Valeur, cible_session,
};
use kerr_vue::cliche::{Cliche, CorpsVu};
use kerr_vue::pilote::{DEBOUT, Pilote};
use kerr_vue::point::{Camera, ErreurVue, Point};

use crate::commande::{Commande, VITESSES};
use crate::moment::{Prise, Reglages};
use crate::vue::Vue;

/// Hauteur au-dessus du sol sous laquelle la caméra tourne avec lui [m].
const ATTACHE: f64 = 50_000.0;
/// Une première fois quand le sol se découvre, une seconde quand son relief fin arrive.
const CORRECTIONS: u8 = 2;

/// Version du document d'une partie, qui contient celui de la session.
const VERSION: u32 = 1;
/// Marge gardée au bord des dates couvertes : la lumière du Soleil et des planètes part avant.
const MARGE: Duree = Duree::secondes(2 * 86_400);

#[derive(Clone, Debug, PartialEq)]
pub enum RefusPartie {
    Session(Refus),
    Vue(ErreurVue),
    /// L'éphéméride de la scène ne va pas jusque-là.
    HorsDates {
        debut: DateUtc,
        fin: DateUtc,
    },
    Valeur,
}

impl From<ErreurVue> for RefusPartie {
    fn from(e: ErreurVue) -> Self {
        Self::Vue(e)
    }
}

#[derive(Debug, PartialEq)]
pub enum ErreurOuverture {
    Contenu(ErreurContenu),
    Document(ErreurDocument),
    /// Le document est intact, mais ce n'est pas une partie lisible par cette version.
    Illisible,
}

impl From<ErreurContenu> for ErreurOuverture {
    fn from(e: ErreurContenu) -> Self {
        Self::Contenu(e)
    }
}

/// Ce que l'interface affiche. Elle ne lit rien d'autre.
#[derive(Clone, Debug, PartialEq)]
pub struct Tableau {
    pub titre: Titre,
    pub date: DateUtc,
    pub qualite: QualiteUtc,
    pub pause: bool,
    pub vitesse: f64,
    pub ancre: Titre,
    pub cible: Titre,
    pub solidaire: bool,
    /// Altitude au-dessus de l'ellipsoïde de l'ancre [m].
    pub altitude: f64,
    /// Hauteur au-dessus du sol dessiné sous la caméra [m], quand ce sol est connu.
    pub hauteur: Option<f64>,
    /// Distance à la cible [m].
    pub distance: f64,
    /// Champ vertical [degrés].
    pub champ: f64,
    pub correction: f64,
    /// La fin des dates couvertes a arrêté le temps.
    pub bute: bool,
}

pub struct Partie {
    nom: String,
    scene: Arc<Scene>,
    systeme: Arc<Systeme>,
    session: Session,
    pilote: Pilote,
    bute: bool,
    /// Caméra, correction et instant du dernier cliché. Ne se sauvegardent pas : la vue suffit à les retrouver.
    derniere: Option<(Camera, f64, Instant<Tai>)>,
    /// Hauteur demandée [m] et corrections qui restent : de loin, le sol est mal connu. Ne se sauvegarde pas.
    visee: Option<(f64, u8)>,
}

fn joueur() -> Auteur {
    Auteur {
        nom: Nom::new("kerr:joueur").expect("nom constant valide"),
        canal: Canal::Joueur,
    }
}

fn depart(s: &Scene) -> Point {
    let v = &s.vue;
    Point {
        ancre: v.ancre.clone(),
        cible: v.cible.clone(),
        solidaire: v.solidaire,
        longitude: v.longitude,
        latitude: v.latitude,
        distance: v.distance,
        champ: v.champ,
        ecart: v.regard,
        cap: Radians(0.0),
        correction: 0.0,
    }
}

impl Partie {
    /// Commence la scène `nom` du dossier de contenus.
    pub fn commencer(nom: &str, id: IdSession, lire: Lire<'_>) -> Result<Self, ErreurOuverture> {
        let scene = Scene::ouvrir(nom, lire)?;
        let systeme = scene.systeme(lire)?;
        // `systeme` a déjà refusé une date que la conversion refuserait.
        let date = scene.date.vers_tai().map_err(|_| ErreurOuverture::Illisible)?.0;
        let session = Session::new(id, date.vers_tt());
        let pilote = Pilote::new(&systeme, depart(&scene));
        Ok(Self::assembler(nom, scene, systeme, session, pilote))
    }

    fn assembler(nom: &str, scene: Scene, systeme: Systeme, mut session: Session, pilote: Pilote) -> Self {
        session.accorder(joueur(), [Permission::Temps, Permission::Monde]);
        Self {
            nom: nom.to_owned(),
            scene: Arc::new(scene),
            systeme: Arc::new(systeme),
            session,
            pilote,
            bute: false,
            derniere: None,
            visee: None,
        }
    }

    /// Nom de la scène dans le dossier des contenus.
    pub fn nom(&self) -> &str {
        &self.nom
    }
    pub fn scene(&self) -> &Arc<Scene> {
        &self.scene
    }
    pub fn session(&self) -> &Session {
        &self.session
    }
    pub fn point(&self) -> &Point {
        self.pilote.destination()
    }
    pub fn date(&self) -> Instant<Tai> {
        self.session.date().vers_tai()
    }

    // --- Commandes

    fn ordonner(&mut self, action: Action) -> Result<(), RefusPartie> {
        let auteur = joueur();
        let ordre = Ordre {
            id: IdOrdre {
                numero: self.session.prochain_numero(&auteur),
                auteur,
            },
            session: self.session.id(),
            actions: vec![action],
            quand: Quand::Maintenant,
            expire: None,
            attendu: Attendu::default(),
        };
        match self.session.soumettre(ordre) {
            Issue::Refuse(r) => Err(RefusPartie::Session(r)),
            _ => Ok(()),
        }
    }

    fn bornes(&self) -> (Instant<Tai>, Instant<Tai>) {
        // TDB et TT diffèrent de 2 ms, la marge les couvre.
        let (debut, fin) = self.systeme.ephemeride().couverture();
        let tai = |t: Duree| kerr_mesures::temps::Instant::<kerr_mesures::temps::Tt>::new(t).vers_tai();
        (
            tai(debut.depuis_origine() + MARGE),
            tai(fin.depuis_origine() - MARGE),
        )
    }

    fn changer_date(&mut self, t: Instant<Tai>) -> Result<(), RefusPartie> {
        let (debut, fin) = self.bornes();
        let civil = |t| DateUtc::depuis_tai(t).map(|d| d.0);
        if t < debut || t > fin {
            return match (civil(debut), civil(fin)) {
                (Ok(debut), Ok(fin)) => Err(RefusPartie::HorsDates { debut, fin }),
                _ => Err(RefusPartie::Valeur),
            };
        }
        let date = civil(t).map_err(|_| RefusPartie::Valeur)?;
        self.ordonner(Action::new(&cible_session(), "date.changer").avec("date", Valeur::Date(date)))?;
        self.bute = false;
        Ok(())
    }

    fn vitesse(&mut self, facteur: f64) -> Result<(), RefusPartie> {
        let v = Valeur::Nombre(facteur, Unite::SansUnite);
        self.ordonner(Action::new(&cible_session(), "temps.regime").avec("facteur", v))
    }

    fn pause(&mut self, active: bool) -> Result<(), RefusPartie> {
        self.ordonner(Action::new(&cible_session(), "temps.pause").avec("active", Valeur::Booleen(active)))
    }

    /// Une commande refusée ne change rien.
    pub fn commander(&mut self, c: Commande) -> Result<(), RefusPartie> {
        let facteur = f64::from(self.session.regime_effectif().en_milliemes()) / 1000.0;
        // Tout autre ordre est une nouvelle intention.
        self.visee = None;
        match c {
            Commande::Pause(active) => self.pause(active),
            Commande::BasculerPause => self.pause(!self.session.en_pause()),
            Commande::Vitesse(v) => self.vitesse(v),
            Commande::Accelerer(plus) => {
                let mut crans = VITESSES.iter().copied();
                let voulu = if plus {
                    crans.find(|v| *v > facteur * 1.001)
                } else {
                    crans.rev().find(|v| *v < facteur * 0.999)
                };
                // Au dernier cran, la touche n'a plus d'effet : ce n'est pas une faute.
                voulu.map_or(Ok(()), |v| self.vitesse(v))
            }
            Commande::Date(d) => {
                let t = d
                    .vers_tai()
                    .map_err(|_| RefusPartie::Session(Refus::impossible("date.avant_1972")))?;
                self.changer_date(t.0)
            }
            Commande::Decaler(s) => self.changer_date(self.date() + Duree::secondes(s)),
            Commande::Aller(nom) => {
                let rang = self
                    .systeme
                    .rang(&nom)
                    .ok_or(ErreurVue::CorpsInconnu(nom.clone()))?;
                let rayon = self.systeme.astres()[rang].figure.demi_grand_axe().0;
                let avant = self.point().clone();
                self.pilote.aller(
                    &self.systeme,
                    Point {
                        ancre: nom.clone(),
                        cible: nom,
                        // Le corps remplit la moitié de l'image, vu sous le même angle qu'avant.
                        distance: Metres(rayon * 3.5),
                        champ: Radians::depuis_degres(35.0),
                        ecart: (Radians(0.0), Radians(0.0)),
                        cap: Radians(0.0),
                        ..avant
                    },
                    false,
                )?;
                Ok(())
            }
            Commande::Viser(nom) => {
                let avant = self.point().clone();
                let point = Point {
                    cible: nom,
                    ecart: (Radians(0.0), Radians(0.0)),
                    cap: Radians(0.0),
                    ..avant
                };
                self.pilote.aller(&self.systeme, point, false)?;
                Ok(())
            }
            Commande::Lieu(longitude, latitude) => {
                if !(longitude.abs() <= 180.0 && latitude.abs() <= 90.0) {
                    return Err(RefusPartie::Valeur);
                }
                let avant = self.point().clone();
                let rang = self.systeme.rang(&avant.ancre).unwrap_or(0);
                // La caméra se place depuis le centre du corps, une carte se lit perpendiculaire au sol : jusqu'à 21 km d'écart.
                let sol = self.systeme.astres()[rang]
                    .figure
                    .vers_corps_fixe(Geodesique {
                        longitude: Radians::depuis_degres(longitude),
                        latitude: Radians::depuis_degres(latitude),
                        hauteur: HauteurEllipsoidale(Metres(0.0)),
                    })
                    .v;
                let point = Point {
                    cible: avant.ancre.clone(),
                    solidaire: true,
                    longitude: Radians(atan2(sol.y, sol.x)),
                    latitude: Radians(atan2(sol.z, hypot(sol.x, sol.y))),
                    ecart: (Radians(0.0), Radians(0.0)),
                    cap: Radians(0.0),
                    ..avant
                };
                self.pilote.aller(&self.systeme, point, false)?;
                Ok(())
            }
            Commande::Hauteur(h) => {
                if !(1.0..=4e8).contains(&h) {
                    return Err(RefusPartie::Valeur);
                }
                self.visee = Some((h, CORRECTIONS));
                self.monter_a(h)
            }
            Commande::Suivant => {
                let astres = self.systeme.astres();
                let i = self.systeme.rang(&self.point().ancre).unwrap_or(0);
                let nom = astres[(i + 1) % astres.len()].nom.clone();
                self.commander(Commande::Aller(nom))
            }
            Commande::Solidaire(oui) => {
                self.pilote.solidariser(&self.systeme, self.date(), oui)?;
                Ok(())
            }
            Commande::Exposer(d) => {
                self.pilote.corriger_exposition(&self.systeme, d);
                Ok(())
            }
            Commande::Geste(g) => {
                self.pilote.geste(&self.systeme, g);
                Ok(())
            }
            Commande::Tenir(e) => {
                self.pilote.tenir(e);
                Ok(())
            }
            Commande::Depart => {
                let t = self.scene.date.vers_tai().map_err(|_| RefusPartie::Valeur)?.0;
                self.changer_date(t)?;
                self.vitesse(1.0)?;
                self.pilote.aller(&self.systeme, depart(&self.scene), false)?;
                Ok(())
            }
        }
    }

    // --- Temps et image

    /// Avance du temps réel écoulé. Au bord des dates couvertes, le temps s'arrête et la partie se met en pause.
    pub fn avancer(&mut self, reel: Duree) {
        let fin = self.bornes().1;
        let regime = i128::from(self.session.regime_effectif().en_milliemes());
        let prevu = self.date() + Duree::flicks(reel.en_flicks() * regime / 1000);
        if !self.session.en_pause() && prevu >= fin {
            self.bute = self.pause(true).is_ok();
            return;
        }
        self.session.avancer(reel);
        if !self.session.en_pause() {
            self.bute = false;
        }
    }

    /// Va à cette hauteur, tout droit.
    fn monter_a(&mut self, h: f64) -> Result<(), RefusPartie> {
        let avant = self.point().clone();
        // Le rayon du sol sous la caméra, ou celui de l'ellipsoïde à cette latitude.
        let rayon = self.pilote.sol().unwrap_or_else(|| {
            let rang = self.systeme.rang(&avant.ancre).unwrap_or(0);
            let f = self.systeme.astres()[rang].figure;
            let (a, b) = (f.demi_grand_axe().0, f.demi_petit_axe().0);
            a * b / hypot(b * cos(avant.latitude.0), a * sin(avant.latitude.0))
        });
        let point = Point {
            distance: Metres(rayon + h),
            ..avant
        };
        self.pilote.aller(&self.systeme, point, false)?;
        Ok(())
    }

    /// Hauteur de la caméra au-dessus du sol sur la dernière image [m]. Près du sol, la caméra s'y attache : fixe par rapport aux
    /// étoiles, elle le verrait filer à la vitesse de la rotation, 465 m/s à l'équateur.
    pub fn survoler(&mut self, hauteur: f64) {
        self.pilote.survoler(&self.systeme, hauteur);
        if let Some((h, reste)) = self.visee.filter(|_| !self.pilote.en_passage()) {
            self.visee = None;
            // Un centième d'écart ne se voit pas. Une hauteur sous celle des yeux reste à celle des yeux.
            if (hauteur - h.max(DEBOUT)).abs() > (0.01 * h).max(1.0) && reste > 0 && self.monter_a(h).is_ok()
            {
                self.visee = Some((h, reste - 1));
            }
        }
        if hauteur < ATTACHE && !self.pilote.en_passage() && !self.point().solidaire {
            // Un refus laisse la vue comme elle est : rien d'autre à faire.
            let _ = self.pilote.solidariser(&self.systeme, self.date(), true);
        }
    }

    /// Cliché à dessiner. `dt` : temps réel depuis le précédent, pour la caméra.
    pub fn cliche(&mut self, dt: Duree) -> Result<Cliche, ErreurVue> {
        let t = self.date();
        let camera = self.pilote.camera(&self.systeme, t, dt)?;
        self.derniere = Some((camera, self.pilote.correction(), t));
        Cliche::prendre(&self.systeme, &camera, self.pilote.correction(), t)
    }

    pub fn systeme(&self) -> &Systeme {
        &self.systeme
    }

    /// De quoi refaire le dernier cliché.
    pub fn prise(&self, ecoule: Duree, coupe: bool, reglages: Arc<Reglages>) -> Option<Prise> {
        self.derniere.map(|(camera, correction, instant)| Prise {
            ecoule,
            coupe,
            instant,
            camera,
            correction,
            reglages,
        })
    }

    /// Hauteur au-dessus du sol [m], si ce sol est connu.
    pub fn hauteur(&self) -> Option<f64> {
        self.pilote.sol().map(|s| self.pilote.montre().distance.0 - s)
    }

    /// Rang, dans un cliché, du corps auquel la caméra est attachée.
    pub fn rang_ancre(&self) -> usize {
        self.systeme.rang(&self.point().ancre).unwrap_or(0)
    }

    /// Hauteur au-dessus de l'ellipsoïde du corps [m]. Depuis un pôle, le rayon de l'équateur se trompait de 21 km.
    fn altitude(&self, rang: usize, vu: &CorpsVu) -> f64 {
        let camera = Position::new(vu.axes.appliquer(-vu.vers));
        self.systeme.astres()[rang]
            .figure
            .depuis_corps_fixe(camera)
            .map_or(vu.vers.norme() - vu.rayons.0, |g| g.hauteur.0.0)
    }

    pub fn tableau(&self, c: &Cliche) -> Tableau {
        let p = self.point();
        let rang = |n: &Nom| self.systeme.rang(n).unwrap_or(0);
        let titre = |n: &Nom| {
            self.scene
                .corps(n)
                .map_or_else(|| Titre::partout(&n.to_string()), |c| c.titre.clone())
        };
        let (a, b) = (&c.corps[rang(&p.ancre)], &c.corps[rang(&p.cible)]);
        let (date, qualite) =
            DateUtc::depuis_tai(c.instant).unwrap_or((self.scene.date, QualiteUtc::Extrapolee));
        Tableau {
            titre: self.scene.titre.clone(),
            date,
            qualite,
            pause: self.session.en_pause(),
            vitesse: f64::from(self.session.regime_effectif().en_milliemes()) / 1000.0,
            ancre: titre(&p.ancre),
            cible: titre(&p.cible),
            solidaire: p.solidaire,
            altitude: self.altitude(rang(&p.ancre), a),
            hauteur: self.pilote.sol().map(|s| a.vers.norme() - s),
            distance: b.vers.norme(),
            champ: c.champ.to_degrees(),
            correction: p.correction,
            bute: self.bute,
        }
    }

    // --- Vue notée

    /// L'image va encore d'un point à un autre : elle n'est la vue de personne.
    pub fn en_passage(&self) -> bool {
        self.pilote.en_passage()
    }

    /// Ce que la dernière image montrait. L'hôte y ajoute ses réglages et ses notes.
    pub fn noter_vue(&self) -> Vue {
        Vue {
            scene: self.nom.clone(),
            instant: self.date(),
            pause: self.session.en_pause(),
            vitesse: f64::from(self.session.regime_effectif().en_milliemes()) / 1000.0,
            point: self.pilote.montre().clone(),
            sol: self.pilote.sol(),
            reglages: Vec::new(),
            notes: Vec::new(),
        }
    }

    /// Une partie neuve, arrêtée sur cette vue. En pause : rien n'y bouge avant qu'on l'ait regardée.
    pub fn depuis_vue(v: &Vue, id: IdSession, lire: Lire<'_>) -> Result<Self, String> {
        let mut p = Self::commencer(&v.scene, id, lire).map_err(|e| format!("{} : {e:?}", v.scene))?;
        p.changer_date(v.instant).map_err(|e| format!("date : {e:?}"))?;
        p.vitesse(v.vitesse).map_err(|e| format!("vitesse : {e:?}"))?;
        p.pause(true).map_err(|e| format!("pause : {e:?}"))?;
        for n in [&v.point.ancre, &v.point.cible] {
            p.systeme
                .rang(n)
                .ok_or_else(|| format!("{n} n'est pas dans cette scène"))?;
        }
        // Le sol monte parfois d'un rien entre l'image et sa mesure : la caméra reste où elle était, pas un cheveu plus haut.
        let sol = v.sol.map(|s| s.min(v.point.distance.0 - DEBOUT));
        p.pilote = Pilote::rouvrir(&p.systeme, v.point.clone(), sol);
        Ok(p)
    }

    // --- Sauvegarde

    pub fn sauvegarder(&self) -> Vec<u8> {
        let p = self.point();
        let nom = |n: &Nom| Champ::Texte(n.to_string());
        Champ::objet([
            ("contenu", Champ::Texte("partie".into())),
            ("version", Champ::Entier(VERSION.into())),
            ("scene", Champ::Texte(self.nom.clone())),
            ("session", self.session.document()),
            (
                "vue",
                Champ::objet([
                    ("ancre", nom(&p.ancre)),
                    ("cible", nom(&p.cible)),
                    ("solidaire", Champ::Booleen(p.solidaire)),
                    ("longitude", Champ::Reel(p.longitude.0)),
                    ("latitude", Champ::Reel(p.latitude.0)),
                    ("distance", Champ::Reel(p.distance.0)),
                    // Zéro : aucun sol connu sous la caméra.
                    ("sol", Champ::Reel(self.pilote.sol().unwrap_or(0.0))),
                    ("champ", Champ::Reel(p.champ.0)),
                    ("ecart_droite", Champ::Reel(p.ecart.0.0)),
                    ("ecart_haut", Champ::Reel(p.ecart.1.0)),
                    ("cap", Champ::Reel(p.cap.0)),
                    ("correction", Champ::Reel(p.correction)),
                ]),
            ),
        ])
        .encoder()
    }

    /// Rouvre une partie. La scène est relue depuis ses contenus : la sauvegarde ne la recopie pas.
    pub fn rouvrir(octets: &[u8], id: IdSession, lire: Lire<'_>) -> Result<Self, ErreurOuverture> {
        use ErreurOuverture::Illisible;
        let d = Champ::decoder(octets).map_err(ErreurOuverture::Document)?;
        if d.texte("contenu") != Some("partie") || d.entier::<u32>("version") != Some(VERSION) {
            return Err(Illisible);
        }
        let nom = d.texte("scene").ok_or(Illisible)?;
        let scene = Scene::ouvrir(nom, lire)?;
        let systeme = scene.systeme(lire)?;
        let document = d.lire("session").ok_or(Illisible)?;
        let session = Session::depuis_document(document, id, &Fabriques::new())
            .map_err(|e| match e {
                ErreurSauvegarde::Document(e) => ErreurOuverture::Document(e),
                ErreurSauvegarde::Contenu => Illisible,
            })?
            .session;
        let vue = d.lire("vue").ok_or(Illisible)?;
        let point = lire_point(vue).ok_or(Illisible)?;
        if systeme.rang(&point.ancre).is_none() || systeme.rang(&point.cible).is_none() {
            return Err(Illisible);
        }
        let pilote = Pilote::rouvrir(&systeme, point, vue.reel("sol"));
        let p = Self::assembler(nom, scene, systeme, session, pilote);
        let (debut, fin) = p.bornes();
        if p.date() < debut || p.date() > fin {
            return Err(Illisible);
        }
        Ok(p)
    }
}

fn lire_point(d: &Champ) -> Option<Point> {
    let reel = |n: &str| d.reel(n).filter(|x| x.is_finite());
    let nom = |n: &str| Nom::new(d.texte(n)?).ok();
    Some(Point {
        ancre: nom("ancre")?,
        cible: nom("cible")?,
        solidaire: d.booleen("solidaire")?,
        longitude: Radians(reel("longitude")?),
        latitude: Radians(reel("latitude")?),
        distance: Metres(reel("distance")?),
        champ: Radians(reel("champ")?),
        ecart: (Radians(reel("ecart_droite")?), Radians(reel("ecart_haut")?)),
        // Absent des parties d'avant le cap : le nord était toujours en haut.
        cap: Radians(if d.lire("cap").is_some() {
            reel("cap")?
        } else {
            0.0
        }),
        correction: reel("correction")?,
    })
}
