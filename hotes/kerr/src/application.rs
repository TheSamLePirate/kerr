//! La fenêtre : événements, images, fichiers. Les décisions du jeu sont dans `kerr-jeu`.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kerr_hote::disque::Dossier;
use kerr_hote::horloge::Horloge;
use kerr_jeu::commande::{Commande, lire_date};
use kerr_jeu::partie::{Partie, RefusPartie};
use kerr_mesures::identite::Nom;
use kerr_mesures::math::hypot;
use kerr_mesures::temps::{Duree, Instant, Monotone};
use kerr_rendu::fenetre::{Prise, Surface};
use kerr_rendu::moteur::{Demande, Moteur, SceneGpu};
use kerr_rendu::peripherique::{Adaptateur, ErreurGpu, Peripherique};
use kerr_rendu::texte::{Page, Plume};
use kerr_services::stockage::{self, Source};
use kerr_session::{Champ, IdSession, Refus};
use kerr_vue::cliche::Cliche;
use kerr_vue::pilote::Geste;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::chargement::{Avancement, Chargeur};
use crate::endurance::Endurance;
use crate::interface::{self, Bandeau, Contexte, chrono};
use crate::lancement::Options;
use crate::mesures::{Image, Mesures};
use crate::parcours::Etape;

const FICHIER: &str = "partie.kerr";
/// Cadence la plus haute, décidée par Sam.
const IMAGES_MAX: i64 = 120;
/// Tuiles copiées sur le GPU par image, au plus : quatre pèsent moins de 1,5 Mio.
const TUILES_PAR_IMAGE: usize = 4;
/// Au-delà, le programme a été suspendu : la partie ne saute pas d'autant.
const TROU: Duree = Duree::secondes(1);

struct Gpu {
    fenetre: Arc<Window>,
    p: Arc<Peripherique>,
    surface: Surface,
    moteur: Moteur,
    plume: Plume,
    scene: Option<SceneGpu>,
    /// Image dessinée sans être montrée, quand un parcours tourne derrière une autre fenêtre.
    coulisses: Option<wgpu::Texture>,
}

impl Gpu {
    fn en_coulisses(&mut self) -> wgpu::TextureView {
        let (width, height) = self.surface.taille();
        let t = match self.coulisses.take() {
            Some(t) if (t.width(), t.height()) == (width, height) => t,
            _ => self.p.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("coulisses"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.surface.format(),
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }),
        };
        let vue = t.create_view(&wgpu::TextureViewDescriptor::default());
        self.coulisses = Some(t);
        vue
    }
}

struct Pointeur {
    place: PhysicalPosition<f64>,
    bouton: Option<MouseButton>,
    /// Chemin fait depuis l'appui : un clic ne bouge presque pas.
    chemin: f64,
}

struct Application {
    options: Options,
    horloge: Horloge,
    chargeur: Option<Chargeur>,
    partie: Partie,
    gpu: Option<Gpu>,
    mesures: Option<Mesures>,
    cliche: Option<Cliche>,
    /// Derrière une autre fenêtre : le système ne demande plus d'image.
    cachee: bool,
    /// Images dessinées sans être montrées. Elles n'entrent dans aucune mesure.
    non_montrees: u64,
    /// Prochaine image sans rapport avec la précédente.
    coupe: bool,
    image: u64,
    avant: Instant<Monotone>,
    pointeur: Pointeur,
    modificateurs: ModifiersState,
    contexte: Contexte,
    message_jusqu_a: Instant<Monotone>,
    rappel_jusqu_a: Instant<Monotone>,
    /// Départ du parcours, à la première image de la scène.
    depart: Option<Instant<Monotone>>,
    etape: usize,
    endurance: Option<Endurance>,
    /// Ce que le test fait, et ce qu'on doit voir.
    explication: (String, String),
    /// Fichier à écrire, avec ou sans les textes.
    photo: Option<(String, bool)>,
    erreur: Option<String>,
}

pub fn executer(options: Options) -> Result<(), String> {
    let horloge = Horloge::demarrer();
    let partie = commencer(&options.contenu, &options.scene)?;
    let chargeur =
        Chargeur::new(options.contenu.clone(), options.finesse, horloge).map_err(|e| format!("{e:?}"))?;
    let boucle = EventLoop::new().map_err(|e| e.to_string())?;
    boucle.set_control_flow(ControlFlow::Poll);
    let zero = horloge.maintenant();
    let mut a = Application {
        horloge,
        chargeur: Some(chargeur),
        partie,
        gpu: None,
        mesures: None,
        cliche: None,
        cachee: false,
        non_montrees: 0,
        coupe: true,
        image: 0,
        avant: zero,
        pointeur: Pointeur {
            place: PhysicalPosition::new(0.0, 0.0),
            bouton: None,
            chemin: 0.0,
        },
        modificateurs: ModifiersState::empty(),
        contexte: Contexte::default(),
        message_jusqu_a: zero,
        rappel_jusqu_a: zero + Duree::secondes(20),
        depart: None,
        etape: 0,
        endurance: None,
        explication: (String::new(), String::new()),
        photo: None,
        erreur: None,
        options,
    };
    boucle.run_app(&mut a).map_err(|e| e.to_string())?;
    a.fermer();
    a.erreur.map_or(Ok(()), Err)
}

fn commencer(contenu: &Path, scene: &str) -> Result<Partie, String> {
    Partie::commencer(scene, IdSession(1), &|f| std::fs::read(contenu.join(f)))
        .map_err(|e| format!("{scene} : {e:?}"))
}

fn dire_refus(r: &RefusPartie) -> String {
    match r {
        RefusPartie::HorsDates { debut, fin } => {
            let jour = |d: &kerr_mesures::temps::DateUtc| d.to_string().chars().take(10).collect::<String>();
            format!("Dates calculées du {} au {}", jour(debut), jour(fin))
        }
        RefusPartie::Session(Refus::Domaine { code, .. }) if *code == "date.avant_1972" => {
            "Dates refusées avant 1972 : le temps universel n'avançait pas encore par secondes entières"
                .into()
        }
        RefusPartie::Session(r) => format!("Refusé : {r:?}"),
        RefusPartie::Vue(e) => format!("Vue impossible : {e:?}"),
        RefusPartie::Valeur => "Valeur refusée".into(),
    }
}

impl Application {
    fn dire(&mut self, texte: impl Into<String>) {
        self.contexte.message = Some(texte.into());
        self.message_jusqu_a = self.horloge.maintenant() + Duree::secondes(4);
    }

    fn commander(&mut self, c: Commande) {
        if let Err(r) = self.partie.commander(c) {
            self.dire(dire_refus(&r));
        }
    }

    // --- Ouverture

    fn ouvrir_fenetre(&mut self, boucle: &ActiveEventLoop) -> Result<(), String> {
        let mut a = Window::default_attributes()
            .with_title("Kerr")
            .with_min_inner_size(LogicalSize::new(480.0, 320.0));
        a = match self.options.taille {
            // Mesure : la taille demandée est celle de l'image, pas celle de l'écran.
            Some((l, h)) => a.with_inner_size(PhysicalSize::new(l, h)),
            None => a.with_inner_size(LogicalSize::new(1440.0, 810.0)),
        };
        let fenetre = Arc::new(boucle.create_window(a).map_err(|e| e.to_string())?);
        self.preparer_gpu(fenetre)
    }

    fn preparer_gpu(&mut self, fenetre: Arc<Window>) -> Result<(), String> {
        let t = fenetre.inner_size();
        let (p, surface) = Surface::ouvrir(Arc::clone(&fenetre), Adaptateur::Materiel, (t.width, t.height))
            .map_err(|e| e.to_string())?;
        println!("{}", p.fiche());
        let p = Arc::new(p);
        let moteur = Moteur::new(&p, surface.format()).map_err(|e| e.to_string())?;
        let police = |n: &str| {
            let f = self.options.contenu.join("polices").join(n);
            std::fs::read(&f).map_err(|e| format!("{} : {e}", f.display()))
        };
        let plume = Plume::new(
            &p,
            surface.format(),
            &police("b612.ttf")?,
            &police("b612-mono.ttf")?,
        )
        .map_err(|e| e.to_string())?;
        if self.options.releve.is_some() {
            self.mesures = Some(Mesures::new(Arc::clone(&p), self.horloge));
        }
        self.gpu = Some(Gpu {
            fenetre,
            p,
            surface,
            moteur,
            plume,
            scene: None,
            coulisses: None,
        });
        self.charger();
        Ok(())
    }

    fn charger(&mut self) {
        let (Some(g), Some(c)) = (&mut self.gpu, &mut self.chargeur) else {
            return;
        };
        // L'ancienne scène part avant la nouvelle : jamais deux en mémoire graphique.
        g.scene = None;
        c.charger(
            Arc::clone(self.partie.scene()),
            Arc::clone(&g.p),
            Arc::clone(g.moteur.atelier()),
        );
        self.contexte.chargement = Some(0.0);
    }

    fn changer_scene(&mut self, nom: &str, forcer: bool) {
        match commencer(&self.options.contenu, nom) {
            Ok(p) => self.remplacer(p, forcer),
            Err(e) => self.dire(e),
        }
        self.options.scene = nom.to_owned();
    }

    fn remplacer(&mut self, partie: Partie, forcer: bool) {
        let (a, b) = (self.partie.scene(), partie.scene());
        // Mêmes corps, mêmes cartes : seuls la date et le point de vue changent, rien à recharger.
        let memes = a.corps == b.corps && a.ciel == b.ciel;
        self.partie = partie;
        self.coupe = true;
        if forcer || !memes {
            self.charger();
        }
    }

    fn scenes(&self) -> Vec<String> {
        let mut noms: Vec<String> = std::fs::read_dir(self.options.contenu.join("scenes"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".toml")?.to_owned()))
            .collect();
        noms.sort();
        noms
    }

    fn scene_suivante(&mut self) {
        let noms = self.scenes();
        let i = noms
            .iter()
            .position(|n| *n == self.options.scene)
            .map_or(0, |i| i + 1);
        if let Some(n) = noms.get(i % noms.len().max(1)).cloned() {
            self.changer_scene(&n, false);
        }
    }

    // --- Fichiers

    fn sauvegarder(&mut self) {
        let octets = self.partie.sauvegarder();
        let r = Dossier::ouvrir(&self.options.sauvegardes).and_then(|mut d| {
            stockage::publier(&mut d, FICHIER, "jeu", &octets, |o| Champ::decoder(o).is_ok())
        });
        match r {
            Ok(()) => self.dire("Partie sauvegardée"),
            Err(e) => self.dire(format!("Sauvegarde impossible : {e}")),
        }
    }

    fn rouvrir(&mut self) {
        let Ok(d) = Dossier::ouvrir(&self.options.sauvegardes) else {
            return self.dire("Dossier des sauvegardes inaccessible");
        };
        let contenu = self.options.contenu.clone();
        let lue = stockage::relire(&d, FICHIER, |o| {
            Partie::rouvrir(o, IdSession(1), &|f| std::fs::read(contenu.join(f))).ok()
        });
        match lue {
            None => self.dire("Aucune sauvegarde lisible"),
            Some((p, source)) => {
                self.remplacer(p, false);
                self.dire(match source {
                    Source::Courante => "Partie rouverte",
                    Source::Precedente => "Dernière sauvegarde illisible : la précédente est rouverte",
                });
            }
        }
    }

    // --- Gestes

    fn recevoir_geste(&mut self) {
        if let Some(m) = &mut self.mesures {
            m.geste(self.horloge.maintenant());
        }
    }

    fn touche(&mut self, boucle: &ActiveEventLoop, e: &KeyEvent) {
        if e.state != ElementState::Pressed {
            return;
        }
        if self.contexte.saisie.is_some() {
            return self.saisir(e);
        }
        let astres = self
            .partie
            .scene()
            .corps
            .iter()
            .map(|c| c.nom.clone())
            .collect::<Vec<_>>();
        let rang = match e.physical_key {
            PhysicalKey::Code(KeyCode::Digit1) => Some(0),
            PhysicalKey::Code(KeyCode::Digit2) => Some(1),
            PhysicalKey::Code(KeyCode::Digit3) => Some(2),
            _ => None,
        };
        if let Some(n) = rang.and_then(|r| astres.get(r)) {
            let n = n.clone();
            return self.commander(if self.modificateurs.alt_key() {
                Commande::Viser(n)
            } else {
                Commande::Aller(n)
            });
        }
        let geste = |g: Geste| Commande::Geste(g);
        let pas = 0.08;
        let orbite = |x: f64, y: f64| {
            geste(Geste {
                orbite: (x, y),
                ..Geste::default()
            })
        };
        let loupe = |l: f64| {
            geste(Geste {
                loupe: l,
                ..Geste::default()
            })
        };
        match e.logical_key.as_ref() {
            Key::Named(NamedKey::ArrowLeft) => return self.commander(orbite(pas, 0.0)),
            Key::Named(NamedKey::ArrowRight) => return self.commander(orbite(-pas, 0.0)),
            Key::Named(NamedKey::ArrowUp) => return self.commander(orbite(0.0, pas)),
            Key::Named(NamedKey::ArrowDown) => return self.commander(orbite(0.0, -pas)),
            Key::Character(c) => match c.to_lowercase().as_str() {
                "x" => return self.commander(loupe(1.0)),
                "w" => return self.commander(loupe(-1.0)),
                "+" | "=" => return self.commander(Commande::Exposer(0.5)),
                "-" | "6" => return self.commander(Commande::Exposer(-0.5)),
                _ => {}
            },
            _ => {}
        }
        // Le reste ne se répète pas quand la touche reste enfoncée.
        if e.repeat {
            return;
        }
        match e.logical_key.as_ref() {
            Key::Named(NamedKey::Space) => self.commander(Commande::BasculerPause),
            Key::Named(NamedKey::F11) => self.plein_ecran(),
            Key::Named(NamedKey::Escape) => {
                if self.contexte.aide {
                    self.contexte.aide = false;
                } else if self
                    .gpu
                    .as_ref()
                    .is_some_and(|g| g.fenetre.fullscreen().is_some())
                {
                    self.plein_ecran();
                }
            }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "q" if self.modificateurs.super_key() => boucle.exit(),
                "c" => self.commander(Commande::Suivant),
                "f" => self.commander(Commande::Solidaire(!self.partie.point().solidaire)),
                "l" => self.commander(Commande::Accelerer(true)),
                "j" => self.commander(Commande::Accelerer(false)),
                "k" => self.commander(Commande::Vitesse(1.0)),
                "d" => {
                    let d = kerr_mesures::temps::DateUtc::depuis_tai(self.partie.date());
                    let texte = d.map(|d| {
                        d.0.to_string()
                            .chars()
                            .take(16)
                            .collect::<String>()
                            .replace('T', " ")
                    });
                    self.contexte.saisie = Some(texte.unwrap_or_default());
                }
                "s" => self.sauvegarder(),
                "o" => self.rouvrir(),
                "g" => self.scene_suivante(),
                "n" => self.commander(Commande::Depart),
                "b" => self.signaler(),
                "p" => self.photo = Some((self.nom_de_photo(), false)),
                "i" => self.contexte.masquee = !self.contexte.masquee,
                "m" => self.basculer_mesures(),
                "h" | "?" => {
                    self.contexte.aide = !self.contexte.aide;
                    self.rappel_jusqu_a = self.horloge.maintenant();
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn saisir(&mut self, e: &KeyEvent) {
        let Some(s) = &mut self.contexte.saisie else {
            return;
        };
        match e.logical_key.as_ref() {
            Key::Named(NamedKey::Escape) => self.contexte.saisie = None,
            Key::Named(NamedKey::Backspace) => {
                s.pop();
            }
            Key::Named(NamedKey::Enter) => match lire_date(s) {
                Some(d) => {
                    self.contexte.saisie = None;
                    self.coupe = true;
                    self.commander(Commande::Date(d));
                }
                None => self.dire("Date attendue : 2026-08-12 17:46"),
            },
            Key::Named(NamedKey::Space) if s.len() < 20 => s.push(' '),
            _ => {
                let Some(t) = &e.text else { return };
                for c in t.chars().filter(|c| c.is_ascii_digit() || "-:".contains(*c)) {
                    if s.len() < 20 {
                        s.push(c);
                    }
                }
            }
        }
    }

    fn nom_de_photo(&self) -> String {
        let date = kerr_mesures::temps::DateUtc::depuis_tai(self.partie.date())
            .map(|d| {
                d.0.to_string()
                    .chars()
                    .take(19)
                    .collect::<String>()
                    .replace(':', "-")
            })
            .unwrap_or_default();
        let dossier = self.options.sauvegardes.join("images");
        let _ = std::fs::create_dir_all(&dossier);
        // Un nom libre : deux images de la même date ne se remplacent pas.
        (1..)
            .map(|n| dossier.join(format!("{}-{date}-{n}.png", self.options.scene)))
            .find(|f| !f.exists())
            .map(|f| f.display().to_string())
            .unwrap_or_default()
    }

    fn plein_ecran(&mut self) {
        if let Some(g) = &self.gpu {
            let actuel = g.fenetre.fullscreen().is_some();
            g.fenetre
                .set_fullscreen((!actuel).then_some(Fullscreen::Borderless(None)));
        }
    }

    fn basculer_mesures(&mut self) {
        match (self.mesures.take(), &self.gpu) {
            (Some(m), _) if self.options.releve.is_none() => m.fermer(),
            (Some(m), _) => self.mesures = Some(m),
            (None, Some(g)) => self.mesures = Some(Mesures::new(Arc::clone(&g.p), self.horloge)),
            (None, None) => {}
        }
        if self.mesures.is_none() {
            self.contexte.mesures = None;
        }
    }

    fn bouger(&mut self, place: PhysicalPosition<f64>) {
        let avant = std::mem::replace(&mut self.pointeur.place, place);
        let (Some(b), Some(g)) = (self.pointeur.bouton, &self.gpu) else {
            return;
        };
        let h = f64::from(g.surface.taille().1).max(1.0);
        let d = ((place.x - avant.x) / h, (place.y - avant.y) / h);
        self.pointeur.chemin += hypot(place.x - avant.x, place.y - avant.y);
        let g = match b {
            MouseButton::Left => Geste {
                orbite: d,
                ..Geste::default()
            },
            // Le ciel suit la main.
            MouseButton::Right | MouseButton::Middle => Geste {
                regard: (-d.0, d.1),
                ..Geste::default()
            },
            _ => return,
        };
        self.commander(Commande::Geste(g));
    }

    fn appuyer(&mut self, bouton: MouseButton, etat: ElementState) {
        if etat == ElementState::Pressed {
            self.pointeur.bouton = Some(bouton);
            self.pointeur.chemin = 0.0;
            return;
        }
        let clic = self.pointeur.bouton.take() == Some(MouseButton::Left) && self.pointeur.chemin < 5.0;
        let (true, Some(g), Some(c)) = (clic, &self.gpu, &self.cliche) else {
            return;
        };
        let t = g.surface.taille();
        let e = g.fenetre.scale_factor() as f32;
        let p = self.pointeur.place;
        let vise = interface::sous(c, (t.0 as f32, t.1 as f32), (p.x as f32, p.y as f32), 14.0 * e);
        let nom: Option<Nom> = vise
            .and_then(|i| self.partie.scene().corps.get(i))
            .map(|c| c.nom.clone());
        if let Some(n) = nom.filter(|n| *n != self.partie.point().ancre) {
            self.commander(Commande::Aller(n));
        }
    }

    // --- Parcours

    fn suivre_parcours(&mut self, boucle: &ActiveEventLoop) {
        if self.endurance.is_some() {
            return self.endurer();
        }
        let Some(depart) = self.depart else { return };
        let ecoule = (self.horloge.maintenant() - depart).en_secondes();
        while let Some((t, etape)) = self.options.parcours.etapes.get(self.etape).cloned() {
            // Une étape attend la scène demandée par la précédente.
            if t > ecoule || self.contexte.chargement.is_some() {
                return;
            }
            self.etape += 1;
            match etape {
                Etape::Jeu(c) => {
                    self.recevoir_geste();
                    self.commander(c);
                }
                Etape::Photo(f) => self.photo = Some((f, false)),
                Etape::Ecran(f) => self.photo = Some((f, true)),
                Etape::Sauver => self.sauvegarder(),
                Etape::Ouvrir => self.rouvrir(),
                Etape::Scene(s) => self.changer_scene(&s, true),
                Etape::Endurance(n) => {
                    self.endurance = Some(Endurance::new(self.scenes(), n));
                    return;
                }
                Etape::Expliquer { fait, voir } => {
                    println!("{} étape : {fait}", chrono(ecoule));
                    self.explication = (fait, voir);
                }
                Etape::Note(n) => println!("{n}"),
                Etape::Bilan(n) => {
                    if let Some(m) = &mut self.mesures {
                        println!("[{n}]\n{}", m.rapport());
                        m.oublier();
                    }
                }
                Etape::Mesurer => {
                    if let Some(m) = &mut self.mesures {
                        m.oublier();
                    }
                }
                Etape::Quitter => {
                    boucle.exit();
                    return;
                }
            }
        }
    }

    /// Temps écoulé du test [s] : celui que montre le bandeau.
    fn instant_du_test(&self) -> f64 {
        self.depart
            .map_or(0.0, |d| (self.horloge.maintenant() - d).en_secondes())
    }

    fn bandeau(&self) -> Option<Bandeau> {
        let p = &self.options.parcours;
        if p.est_vide() {
            return None;
        }
        // Avant la première image, la première explication est déjà là.
        let (fait, voir) = match (&self.explication, p.etapes.first()) {
            ((f, _), Some((_, Etape::Expliquer { fait, voir }))) if f.is_empty() => {
                (fait.clone(), voir.clone())
            }
            (e, _) => (*e).clone(),
        };
        let (rang, total) = p.avancee(self.etape);
        Some(Bandeau {
            titre: p.titre.clone(),
            rang: (rang.max(1), total),
            fait,
            voir,
            ecoule: self.instant_du_test(),
            duree: p.duree,
            detail: self.endurance.as_ref().map(|e| {
                let (n, sur) = e.avancee();
                format!("changement {n} sur {sur}")
            }),
        })
    }

    /// La personne qui regarde a vu quelque chose d'anormal : l'instant, l'étape et l'écran sont gardés.
    fn signaler(&mut self) {
        let Some(b) = self.bandeau() else {
            self.dire("Rien à signaler hors d'un test : P enregistre l'image");
            return;
        };
        let t = chrono(b.ecoule);
        println!("SIGNALÉ à {t}, étape {} : {}", b.rang.0, b.fait);
        let f = self
            .options
            .sauvegardes
            .join(format!("signalement-{}.png", t.replace([':', ','], "-")));
        let _ = std::fs::create_dir_all(&self.options.sauvegardes);
        self.photo = Some((f.display().to_string(), true));
        self.dire(format!("Problème noté à {t}"));
    }

    fn endurer(&mut self) {
        let (Some(e), Some(g)) = (&mut self.endurance, &self.gpu) else {
            return;
        };
        let charge = self.contexte.chargement.is_some();
        if e.finie() {
            // Le dernier chargement se termine avant la suite du parcours.
            if !charge {
                let (texte, sain) = e.bilan();
                print!("{texte}");
                if !sain {
                    self.erreur = Some("endurance non conforme, voir le détail".into());
                }
                self.endurance = None;
            }
            return;
        }
        if let Some(nom) = e.avancer(&self.options.scene, charge, || g.p.vivants()) {
            self.changer_scene(&nom, true);
        }
    }

    // --- Images

    fn tour(&mut self, boucle: &ActiveEventLoop) {
        self.suivre_parcours(boucle);
        if let Err(e) = self.image() {
            self.soigner(boucle, e);
        }
    }

    fn image(&mut self) -> Result<(), ErreurGpu> {
        self.patienter();
        let debut = self.horloge.maintenant();
        let dt = debut - self.avant;
        self.avant = debut;
        self.recevoir_chargement();
        let dt = if dt > TROU { Duree::ZERO } else { dt };
        // Le temps du jeu attend la scène.
        if self.contexte.chargement.is_none() {
            self.partie.avancer(dt);
        }
        let cliche = match self.partie.cliche(dt) {
            Ok(c) => c,
            Err(e) => {
                self.dire(format!("Vue impossible : {e:?}"));
                return Ok(());
            }
        };
        if self.contexte.message.is_some() && debut > self.message_jusqu_a {
            self.contexte.message = None;
        }
        self.contexte.rappel = debut < self.rappel_jusqu_a;
        self.contexte.test = self.bandeau();
        self.contexte.mesures = self.mesures.as_ref().map(Mesures::lignes);
        let Some(g) = &mut self.gpu else { return Ok(()) };
        self.image += 1;
        if let Some(m) = &mut self.mesures {
            m.engager(self.image, debut);
        }
        let attente = self.horloge.maintenant();
        let montree = if self.cachee {
            None
        } else {
            let prise = match g.surface.prendre(&g.p)? {
                Prise::Refaire => g.surface.prendre(&g.p)?,
                p => p,
            };
            let Prise::Image(i) = prise else {
                std::thread::sleep(Duration::from_millis(50));
                return Ok(());
            };
            Some(i)
        };
        let vue = match &montree {
            Some(i) => i.vue.clone(),
            None => g.en_coulisses(),
        };
        let pris = self.horloge.maintenant();
        let taille = g.surface.taille();
        let e = g.fenetre.scale_factor() as f32;
        let mut page = Page::default();
        if self.contexte.chargement.is_none() || !self.contexte.masquee || self.contexte.test.is_some() {
            let t = self.partie.tableau(&cliche);
            let noms: Vec<String> = self
                .partie
                .scene()
                .corps
                .iter()
                .map(|c| c.titre.clone())
                .collect();
            page = interface::composer(
                &g.plume,
                &t,
                &cliche,
                &noms,
                &self.contexte,
                (taille.0 as f32, taille.1 as f32),
                e,
            );
        }
        let demande = Demande {
            cliche: &cliche,
            vers: &vue,
            taille,
            dt: Duration::from_secs_f64(dt.en_secondes().max(0.0)),
            coupe: self.coupe,
        };
        match &mut g.scene {
            Some(s) => {
                if let Some(c) = &mut self.chargeur {
                    for t in c.tuiles(TUILES_PAR_IMAGE) {
                        s.poser(&g.p, t.carte, t.cle, t.tuile.as_ref());
                    }
                    for d in s.demander(&cliche, taille) {
                        let (carte, cle) = (d.carte, d.cle);
                        if !c.demander(d) {
                            s.abandonner(carte, cle);
                        }
                    }
                }
                g.moteur.dessiner(&g.p, s, &demande)?;
                self.coupe = false;
            }
            None => g.moteur.vider(&g.p, &vue)?,
        }
        if let (Some((f, textes)), Some(s)) = (self.photo.take(), &mut g.scene) {
            let textes = textes.then_some((&mut g.plume, &page));
            let r = photographier(&g.p, &mut g.moteur, s, &demande, g.surface.format(), textes, &f);
            self.contexte.message = Some(r.map_or_else(
                |e| format!("Image non enregistrée : {e}"),
                |()| format!("Image : {f}"),
            ));
            self.message_jusqu_a = debut + Duree::secondes(4);
        }
        g.plume.poser(&g.p, &page, &vue, taille)?;
        let index = g.p.queue.submit([]);
        if let Some(i) = montree {
            g.fenetre.pre_present_notify();
            i.presenter(&g.p);
        } else {
            self.non_montrees += 1;
        }
        let _ = g.p.device.poll(wgpu::PollType::Poll);
        let fin = self.horloge.maintenant();
        if let (Some(m), None, false) = (&mut self.mesures, self.contexte.chargement, self.cachee) {
            m.presentee(
                self.image,
                index,
                Image {
                    periode: dt,
                    processeur: (fin - debut) - (pris - attente),
                    gpu: g.moteur.durees(),
                },
            );
        }
        if self.depart.is_none() && g.scene.is_some() {
            self.depart = Some(fin);
        }
        self.cliche = Some(cliche);
        Ok(())
    }

    /// Un écran plus rapide que la cadence voulue ne fait pas travailler la machine pour rien.
    fn patienter(&self) {
        let periode = Duree::fraction(1, IMAGES_MAX).unwrap_or(Duree::ZERO);
        // Un écran de 120 Hz bat un peu plus vite ou plus lentement : on laisse un vingtième.
        let reste = (self.avant - self.horloge.maintenant()).en_secondes() + periode.en_secondes() * 0.95;
        if reste > 0.0 {
            std::thread::sleep(Duration::from_secs_f64(reste));
        }
    }

    fn recevoir_chargement(&mut self) {
        let (Some(c), Some(g)) = (&mut self.chargeur, &mut self.gpu) else {
            return;
        };
        match c.avancer() {
            Avancement::Repos => {}
            Avancement::EnCours(x) => self.contexte.chargement = Some(x),
            Avancement::Fini(s) => {
                g.scene = Some(*s);
                self.contexte.chargement = None;
                self.coupe = true;
            }
            Avancement::Echec(e) => {
                self.contexte.chargement = None;
                self.dire(format!("Scène non chargée. {e}"));
            }
        }
    }

    fn fermer(&mut self) {
        if self.non_montrees > 0 {
            println!(
                "{} images dessinées fenêtre cachée, hors mesures",
                self.non_montrees
            );
        }
        if let Some(m) = self.mesures.take() {
            print!("{}", m.rapport());
            if let Some(f) = &self.options.releve
                && let Err(e) = std::fs::write(f, m.tsv())
            {
                eprintln!("✗ {} : {e}", f.display());
            }
            m.fermer();
        }
        if let Some(c) = self.chargeur.take() {
            let b = c.fermer();
            println!(
                "fermeture : {} fils rendus, {} tâches abandonnées",
                b.fils, b.abandonnees
            );
        }
        self.gpu = None;
    }

    /// Un périphérique perdu se rouvre et recharge sa scène. Toute autre erreur arrête le programme.
    fn soigner(&mut self, boucle: &ActiveEventLoop, e: ErreurGpu) {
        let fenetre = self.gpu.take().map(|g| Arc::clone(&g.fenetre));
        self.mesures = None;
        let suite = match (e, fenetre) {
            (ErreurGpu::Perdu(d), Some(f)) => {
                eprintln!("périphérique perdu ({d}), reprise");
                self.preparer_gpu(f)
            }
            (e, _) => Err(e.to_string()),
        };
        if let Err(e) = suite {
            self.erreur = Some(e);
            boucle.exit();
        }
    }
}

fn photographier(
    p: &Peripherique,
    moteur: &mut Moteur,
    scene: &mut SceneGpu,
    d: &Demande<'_>,
    format: wgpu::TextureFormat,
    textes: Option<(&mut Plume, &Page)>,
    fichier: &str,
) -> Result<(), String> {
    let t = p.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("photo"),
        size: wgpu::Extent3d {
            width: d.taille.0,
            height: d.taille.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let vue = t.create_view(&wgpu::TextureViewDescriptor::default());
    let demande = Demande {
        vers: &vue,
        dt: Duration::ZERO,
        ..*d
    };
    moteur.dessiner(p, scene, &demande).map_err(|e| e.to_string())?;
    if let Some((plume, page)) = textes {
        plume.poser(p, page, &vue, d.taille).map_err(|e| e.to_string())?;
    }
    let mut o = p.lire_image(&t).map_err(|e| e.to_string())?;
    if format == wgpu::TextureFormat::Bgra8Unorm {
        for x in o.as_chunks_mut::<4>().0 {
            x.swap(0, 2);
        }
    }
    let f = std::fs::File::create(fichier).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), d.taille.0, d.taille.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    e.write_header()
        .and_then(|mut w| w.write_image_data(&o))
        .map_err(|e| e.to_string())
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, boucle: &ActiveEventLoop) {
        if self.gpu.is_none()
            && let Err(e) = self.ouvrir_fenetre(boucle)
        {
            self.erreur = Some(e);
            boucle.exit();
        }
    }

    fn window_event(&mut self, boucle: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => boucle.exit(),
            WindowEvent::Resized(t) => {
                if let Some(g) = &mut self.gpu
                    && let Err(e) = g.surface.redimensionner(&g.p, (t.width, t.height))
                {
                    self.soigner(boucle, e);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.modificateurs = m.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                self.recevoir_geste();
                self.touche(boucle, &event);
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.pointeur.bouton.is_some() {
                    self.recevoir_geste();
                }
                self.bouger(position);
            }
            WindowEvent::MouseInput { state, button, .. } => self.appuyer(button, state),
            WindowEvent::MouseWheel { delta, .. } => {
                self.recevoir_geste();
                let crans = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(p) => p.y / 40.0,
                };
                self.commander(Commande::Geste(Geste {
                    approche: crans,
                    ..Geste::default()
                }));
            }
            WindowEvent::PinchGesture { delta, .. } => {
                self.recevoir_geste();
                self.commander(Commande::Geste(Geste {
                    approche: delta * 8.0,
                    ..Geste::default()
                }));
            }
            WindowEvent::Occluded(cachee) => self.cachee = cachee,
            WindowEvent::RedrawRequested if !self.cachee => {
                self.tour(boucle);
                if let Some(g) = &self.gpu {
                    g.fenetre.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, boucle: &ActiveEventLoop) {
        if !self.cachee {
            boucle.set_control_flow(ControlFlow::Poll);
            if let Some(g) = &self.gpu {
                g.fenetre.request_redraw();
            }
        } else if self.options.parcours.est_vide() {
            // Rien à montrer : la scène finit d'arriver, le reste dort.
            self.recevoir_chargement();
            boucle.set_control_flow(ControlFlow::wait_duration(Duration::from_millis(100)));
        } else {
            self.tour(boucle);
        }
    }
}
