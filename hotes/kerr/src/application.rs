//! La fenêtre : événements, images, fichiers. Les décisions du jeu sont dans `kerr-jeu`.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use kerr_contenu::scene::Scene;
use kerr_hote::disque::Dossier;
use kerr_hote::horloge::Horloge;
use kerr_jeu::accueil::{self, Accueil, Choix, Depart};
use kerr_jeu::commande::{Commande, lire_date};
use kerr_jeu::moment::Memoire;
use kerr_jeu::parcours::Etape;
use kerr_jeu::partie::{Partie, RefusPartie};
use kerr_jeu::vol::Allure;
use kerr_jeu::vue::Vue;
use kerr_langue::{Langue, Texte, Titre, textes};
use kerr_mesures::identite::Nom;
use kerr_mesures::math::hypot;
use kerr_mesures::temps::{Duree, Instant, Monotone};
use kerr_rendu::fenetre::{Prise, Surface};
use kerr_rendu::moteur::{Demande, Effets, Moteur, SceneGpu};
use kerr_rendu::peripherique::{Adaptateur, ErreurGpu, Peripherique};
use kerr_rendu::reglages::{self, Reglages};
use kerr_rendu::texte::{Page, Plume};
use kerr_services::stockage::{self, Source};
use kerr_session::{Champ, IdSession, Refus};
use kerr_son::Signal;
use kerr_tars::{Incompris, Ordre, Question};
use kerr_vue::cliche::Cliche;
use kerr_vue::elan::Elan;
use kerr_vue::pilote::Geste;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId, WindowLevel};

use crate::cadence::Cadence;
use crate::chargement::{Avancement, Chargeur};
use crate::endurance::Endurance;
use crate::film::Tournage;
use crate::interface::{self, Bandeau, Contexte, Saisie, chrono};
use crate::lancement::Options;
use crate::mains::Mains;
use crate::mesures::{Image, Mesures};
use crate::mots::{self, Panne};
use crate::ordres::Ordres;
use crate::pertes::Pertes;
use crate::preferences::{self, Preferences};
use crate::son::Son;
use crate::souplesse::Souplesse;

const FICHIER: &str = "partie.kerr";
/// Cadence la plus haute, décidée par Sam.
const IMAGES_MAX: f64 = 120.0;
/// Tuiles copiées sur le GPU par image, au plus : une milliseconde de processeur sur Mac mini M1. À quatre, la couleur du sol
/// restait trois fois trop floue pendant un tour sur soi-même.
const TUILES_PAR_IMAGE: usize = 8;
/// Au-delà, le programme a été suspendu : la partie ne saute pas d'autant.
const TROU: Duree = Duree::secondes(1);
/// Essais pour retrouver la carte graphique après une perte, et pause entre deux.
const ATTENTES_CARTE: u32 = 8;
/// Secondes gardées en mémoire, écrites avec chaque vue notée. Moins de deux mégaoctets.
const SOUVENIR: i64 = 30;
const PAUSE_CARTE: Duration = Duration::from_millis(750);

struct Gpu {
    fenetre: Arc<Window>,
    p: Arc<Peripherique>,
    surface: Surface,
    moteur: Moteur,
    plume: Plume,
    scene: Option<SceneGpu>,
    /// Image dessinée sans être montrée, quand un parcours tourne derrière une autre fenêtre.
    coulisses: Option<(wgpu::Texture, wgpu::TextureView)>,
}

impl Gpu {
    fn en_coulisses(&mut self) -> wgpu::TextureView {
        let (width, height) = self.surface.taille();
        if let Some((t, vue)) = &self.coulisses
            && (t.width(), t.height()) == (width, height)
        {
            return vue.clone();
        }
        let t = self.p.device.create_texture(&wgpu::TextureDescriptor {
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
        });
        let vue = t.create_view(&wgpu::TextureViewDescriptor::default());
        self.coulisses = Some((t, vue.clone()));
        vue
    }
}

/// Hauteur [m] sous laquelle glisser la souris tourne la tête : en haut, on tient le corps ; en bas, on est dedans.
const PRES_DU_SOL: f64 = 5_000.0;

struct Pointeur {
    place: PhysicalPosition<f64>,
    bouton: Option<MouseButton>,
    /// Chemin fait depuis l'appui : un clic ne bouge presque pas.
    chemin: f64,
    /// Le geste en cours tourne la tête au lieu de tirer le corps.
    regarde: bool,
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
    /// Dernière image montrée : la période va d'une présentation à la suivante, attentes et blocages compris.
    montree: Option<Instant<Monotone>>,
    cadence: Cadence,
    souplesse: Souplesse,
    reglages: Reglages,
    reglages_ouverts: bool,
    /// Images dessinées sans être montrées. Elles n'entrent dans aucune mesure.
    non_montrees: u64,
    /// Prochaine image sans rapport avec la précédente.
    coupe: bool,
    image: u64,
    avant: Instant<Monotone>,
    pointeur: Pointeur,
    modificateurs: ModifiersState,
    mains: Mains,
    /// Souris prise : elle tourne le regard sans qu'on appuie.
    souris_prise: bool,
    /// Dernier élan transmis à la partie.
    elan: Elan,
    contexte: Contexte,
    preferences: Preferences,
    son: Son,
    allure: Allure,
    ordres: Ordres,
    /// La fenêtre a le clavier : sinon le jeu se tait.
    devant: bool,
    accueil: Option<Accueil>,
    /// Le joueur a quitté l'accueil au moins une fois : il a une partie à lui.
    commencee: bool,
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
    /// Vue à noter dès que l'image est arrivée.
    vue_a_noter: bool,
    /// Images en cours d'écriture, chacune sur son fil. Chacun rend ce qu'il faut dire.
    photos: Vec<std::thread::JoinHandle<Result<String, Panne>>>,
    /// On a demandé à filmer.
    filme: bool,
    /// Le film en cours, et l'heure de sa première image : elle attend que l'encodeur soit ouvert.
    tournage: Option<(Tournage, Option<Instant<Monotone>>)>,
    erreur: Option<String>,
    /// Dernière partie écrite pendant cette séance.
    sauvee: Option<Vec<u8>>,
    /// Reprises après une perte du GPU, et leur nombre au moment où le test en a provoqué une.
    reprises: u32,
    /// Dernières pertes du GPU.
    pertes: Pertes,
    /// Une vraie carte graphique a déjà servi.
    materiel: bool,
    perte_attendue: Option<u32>,
    memoire: Memoire,
    /// Les réglages du moment, partagés par les images de la mémoire.
    reglages_notes: Arc<kerr_jeu::moment::Reglages>,
}

pub fn executer(options: Options) -> Result<(), String> {
    let horloge = Horloge::demarrer();
    let partie = match &options.vue {
        Some(v) => rouvrir_vue(&options.contenu, v)?,
        None => commencer(&options.contenu, &options.scene)?,
    };
    let chargeur =
        Chargeur::new(options.contenu.clone(), options.finesse, horloge).map_err(|e| format!("{e:?}"))?;
    let boucle = EventLoop::new().map_err(|e| e.to_string())?;
    boucle.set_control_flow(ControlFlow::Poll);
    let zero = horloge.maintenant();
    // Un test part toujours des mêmes réglages : ses images et ses mesures se comparent.
    let reglages = Dossier::ouvrir(&options.sauvegardes)
        .ok()
        .filter(|_| options.parcours.est_vide())
        .and_then(|d| stockage::relire(&d, reglages::FICHIER, |o| String::from_utf8(o.to_vec()).ok()))
        .map_or_else(Reglages::default, |(t, _)| Reglages::lire(&t));
    // Un test parle français, sauf demande, et montre le cadran : ses images se comparent.
    let preferences = Dossier::ouvrir(&options.sauvegardes)
        .ok()
        .filter(|_| options.parcours.est_vide())
        .and_then(|d| stockage::relire(&d, preferences::FICHIER, |o| String::from_utf8(o.to_vec()).ok()))
        .map_or_else(Preferences::default, |(t, _)| Preferences::lire(&t));
    let langue = options.langue.or(preferences.langue).unwrap_or_else(|| {
        if options.parcours.est_vide() {
            mots::du_systeme()
        } else {
            Langue::default()
        }
    });
    // Il se tait aussi : il tourne la nuit.
    let muet = !options.parcours.est_vide() && options.son.is_none();
    let son = Son::new(options.son.unwrap_or(preferences.son), muet);
    // Une vue notée vient avec les siens.
    let mut reglages = options.vue.as_ref().map_or(reglages, reglages_de);
    // Une définition qui change toute seule fausserait les mesures d'un test. Il peut la demander.
    reglages.effets.tenir_30 &= options.parcours.est_vide();
    let mut a = Application {
        horloge,
        chargeur: Some(chargeur),
        partie,
        gpu: None,
        mesures: None,
        cliche: None,
        cachee: false,
        montree: None,
        cadence: Cadence::new(60.0, IMAGES_MAX),
        souplesse: Souplesse::new(),
        reglages_ouverts: false,
        non_montrees: 0,
        coupe: true,
        image: 0,
        avant: zero,
        pointeur: Pointeur {
            place: PhysicalPosition::new(0.0, 0.0),
            bouton: None,
            chemin: 0.0,
            regarde: false,
        },
        modificateurs: ModifiersState::empty(),
        mains: Mains::default(),
        souris_prise: false,
        elan: Elan::default(),
        contexte: Contexte {
            langue,
            ..Contexte::default()
        },
        preferences,
        son,
        allure: Allure::default(),
        ordres: Ordres::default(),
        devant: true,
        accueil: None,
        commencee: !options.accueil,
        message_jusqu_a: zero,
        rappel_jusqu_a: zero + Duree::secondes(20),
        depart: None,
        etape: 0,
        endurance: None,
        explication: (String::new(), String::new()),
        photo: None,
        vue_a_noter: false,
        photos: Vec::new(),
        filme: false,
        tournage: None,
        erreur: None,
        sauvee: None,
        reprises: 0,
        pertes: Pertes::default(),
        materiel: false,
        perte_attendue: None,
        reglages_notes: Arc::new(notes_de(&reglages)),
        reglages,
        memoire: Memoire::new(Duree::secondes(SOUVENIR), SOUVENIR as usize * 240),
        options,
    };
    if a.options.accueil {
        a.ouvrir_accueil();
    }
    boucle.run_app(&mut a).map_err(|e| e.to_string())?;
    a.fermer();
    a.erreur.map_or(Ok(()), Err)
}

fn rouvrir_vue(contenu: &Path, v: &Vue) -> Result<Partie, String> {
    Partie::depuis_vue(v, IdSession(1), &|f| std::fs::read(contenu.join(f)))
}
/// Réglages de l'image, par clé, comme un fichier de vue les écrit.
fn notes_de(r: &Reglages) -> kerr_jeu::moment::Reglages {
    r.ecrire()
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(c, v)| (c.to_owned(), v.to_owned()))
        .collect()
}
fn reglages_de(v: &Vue) -> Reglages {
    let mut r = Reglages::default();
    for (c, valeur) in &v.reglages {
        r.poser(c, valeur);
    }
    r
}

fn commencer(contenu: &Path, scene: &str) -> Result<Partie, String> {
    Partie::commencer(scene, IdSession(1), &|f| std::fs::read(contenu.join(f)))
        .map_err(|e| format!("{scene} : {e:?}"))
}

fn dire_refus(l: Langue, r: &RefusPartie) -> String {
    let quoi = match r {
        RefusPartie::HorsDates { debut, fin } => {
            let jour = |d: &kerr_mesures::temps::DateUtc| d.to_string().chars().take(10).collect::<String>();
            return textes::DATES_CALCULEES.avec(l, [&jour(debut), &jour(fin)]);
        }
        RefusPartie::Session(Refus::Domaine { code, .. }) if *code == "date.avant_1972" => textes::AVANT_1972,
        RefusPartie::Session(_) => textes::REFUSE,
        RefusPartie::Vue(_) => textes::VUE_IMPOSSIBLE,
        RefusPartie::Valeur => textes::VALEUR_REFUSEE,
    };
    quoi.dire(l).into()
}

impl Application {
    fn dire(&mut self, texte: impl Into<String>) {
        self.contexte.message = Some(texte.into());
        self.message_jusqu_a = self.horloge.maintenant() + Duree::secondes(4);
    }

    fn langue(&self) -> Langue {
        self.contexte.langue
    }

    fn annoncer(&mut self, t: Texte) {
        self.dire(t.dire(self.langue()));
    }

    /// Quelque chose n'a pas marché : la personne le lit, et un test s'arrête en échec au lieu de continuer.
    fn echouer(&mut self, p: &Panne) {
        self.echouer_en_disant(p.dire(self.langue()), &p.detail);
    }

    fn echouer_en_disant(&mut self, texte: String, detail: &str) {
        let complet = format!("{texte} ({detail})");
        self.son.signaler(Signal::Prevenir);
        eprintln!("{complet}");
        if !self.options.parcours.est_vide() && self.erreur.is_none() {
            self.erreur = Some(format!("à {} : {complet}", chrono(self.instant_du_test())));
        }
        self.dire(texte);
    }

    fn manquer(&mut self, quoi: Texte, detail: impl std::fmt::Display) {
        self.echouer(&Panne::new(quoi, detail));
    }

    fn commander(&mut self, c: Commande) {
        if let Err(r) = self.partie.commander(c) {
            self.echouer_en_disant(dire_refus(self.langue(), &r), &format!("{r:?}"));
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
            // Pour jouer : tout l'écran disponible.
            None => a
                .with_inner_size(LogicalSize::new(1440.0, 810.0))
                .with_maximized(true),
        };
        if self.options.devant {
            a = a.with_window_level(WindowLevel::AlwaysOnTop);
        }
        let fenetre = Arc::new(boucle.create_window(a).map_err(|e| e.to_string())?);
        if self.options.devant {
            fenetre.focus_window();
        }
        self.preparer_gpu(fenetre)
    }

    fn preparer_gpu(&mut self, fenetre: Arc<Window>) -> Result<(), String> {
        let t = fenetre.inner_size();
        let ouvrir = || {
            Surface::ouvrir(
                Arc::clone(&fenetre),
                Adaptateur::Materiel,
                (t.width, t.height),
                self.options.avance,
            )
            .map_err(|e| e.to_string())
        };
        let mut ouvert = ouvrir()?;
        // Une carte que Windows redémarre manque quelques secondes : le rendu logiciel prendrait sa place pour de bon.
        for _ in 0..ATTENTES_CARTE {
            if !self.materiel || !ouvert.0.fiche().logiciel {
                break;
            }
            drop(ouvert);
            std::thread::sleep(PAUSE_CARTE);
            ouvert = ouvrir()?;
        }
        let (p, surface) = ouvert;
        println!("{}", p.fiche());
        if self.materiel && p.fiche().logiciel {
            println!("carte graphique absente : rendu par le processeur, bien plus lent");
        }
        self.materiel |= !p.fiche().logiciel;
        let hz = fenetre
            .current_monitor()
            .and_then(|m| m.refresh_rate_millihertz());
        self.cadence = Cadence::new(hz.map_or(60.0, |h| f64::from(h) / 1000.0), IMAGES_MAX);
        println!(
            "écran        {}, image {} × {}",
            hz.map_or("rafraîchissement inconnu".into(), |h| format!(
                "{:.2} Hz",
                f64::from(h) / 1000.0
            )),
            t.width,
            t.height
        );
        let p = Arc::new(p);
        let mut moteur =
            Moteur::new(&p, surface.format(), &kerr_hote::equipe::ensemble).map_err(|e| e.to_string())?;
        moteur.effets = self.effets();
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
        // Dès le départ d'un test : la fenêtre passerait derrière une autre au milieu d'un compte d'objets.
        if let (Some(g), false) = (&mut self.gpu, self.options.parcours.est_vide()) {
            g.en_coulisses();
        }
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
            Err(e) => self.manquer(textes::SCENE_NON_CHARGEE, e),
        }
    }

    fn remplacer(&mut self, partie: Partie, forcer: bool) {
        let (a, b) = (self.partie.scene(), partie.scene());
        // Mêmes corps, mêmes cartes : seuls la date et le point de vue changent, rien à recharger.
        let memes = a.corps == b.corps && a.ciel == b.ciel;
        partie.nom().clone_into(&mut self.options.scene);
        self.partie = partie;
        self.coupe = true;
        self.memoire.vider();
        // La nouvelle partie ne sait rien des touches déjà enfoncées.
        self.elan = Elan::default();
        self.transmettre();
        // Après un chargement raté, il n'y a plus de scène : la même se redemande.
        let absente =
            self.contexte.chargement.is_none() && self.gpu.as_ref().is_some_and(|g| g.scene.is_none());
        if forcer || !memes || absente {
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
            Ok(()) => {
                self.sauvee = Some(octets);
                self.annoncer(textes::PARTIE_SAUVEGARDEE);
            }
            Err(e) => self.echouer(&Panne::fichier(textes::SAUVEGARDE_IMPOSSIBLE, &e)),
        }
    }

    fn rouvrir(&mut self) {
        let d = match Dossier::ouvrir(&self.options.sauvegardes) {
            Ok(d) => d,
            Err(e) => return self.echouer(&Panne::fichier(textes::DOSSIER_INACCESSIBLE, &e)),
        };
        let contenu = self.options.contenu.clone();
        let lue = stockage::relire(&d, FICHIER, |o| {
            Partie::rouvrir(o, IdSession(1), &|f| std::fs::read(contenu.join(f))).ok()
        });
        match lue {
            None => self.manquer(textes::AUCUNE_SAUVEGARDE, FICHIER),
            Some((p, source)) => {
                // Dans un test, ce qui revient est ce qui est parti, à l'octet près.
                if self.sauvee.as_ref().is_some_and(|s| *s != p.sauvegarder())
                    && !self.options.parcours.est_vide()
                {
                    return self.manquer(textes::PARTIE_DIFFERENTE, FICHIER);
                }
                self.remplacer(p, false);
                self.annoncer(match source {
                    Source::Courante => textes::PARTIE_ROUVERTE,
                    Source::Precedente => textes::PRECEDENTE_ROUVERTE,
                });
            }
        }
    }

    // --- Accueil

    /// Endroits d'où partir : les vues choisies, puis les scènes. Les scènes de validation servent aux essais.
    fn departs(&self) -> Vec<(Titre, Depart)> {
        let contenu = &self.options.contenu;
        let mut vues: Vec<_> = std::fs::read_dir(contenu.join("departs"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .collect();
        vues.sort();
        let scenes = self.scenes();
        let vues = vues.iter().filter_map(|f| {
            let v = Vue::lire(&std::fs::read_to_string(f).ok()?).ok()?;
            let titre = v.note("titre").filter(|_| scenes.contains(&v.scene))?;
            let autre = v.note("titre-en").unwrap_or(titre);
            Some((Titre::nouveau(titre, autre), Depart::Vue(f.display().to_string())))
        });
        let scenes = scenes
            .iter()
            .filter(|n| !n.starts_with("validation"))
            .filter_map(|n| {
                let s = Scene::ouvrir(n, &|f| std::fs::read(contenu.join(f))).ok()?;
                Some((s.titre, Depart::Scene(n.clone())))
            });
        vues.chain(scenes).collect()
    }

    fn ouvrir_accueil(&mut self) {
        self.lacher();
        self.prendre_souris(false);
        self.pointeur.bouton = None;
        self.accueil = Some(Accueil::new(accueil::Etat {
            commencee: self.commencee,
            sauvegarde: self.options.sauvegardes.join(FICHIER).is_file(),
            son: self.son.volume,
            departs: self.departs(),
        }));
    }

    fn fermer_accueil(&mut self) {
        self.accueil = None;
        if !self.commencee {
            self.commencee = true;
            self.rappel_jusqu_a = self.horloge.maintenant() + Duree::secondes(20);
        }
    }

    /// L'aide et les réglages s'ouvrent par-dessus, et le rendent en se fermant.
    fn accueil_devant(&self) -> bool {
        self.accueil.is_some() && !self.reglages_ouverts && !self.contexte.aide
    }

    fn geste_d_accueil(&mut self, boucle: &ActiveEventLoop, g: accueil::Geste) {
        self.son.signaler(match g {
            accueil::Geste::Monter | accueil::Geste::Descendre => Signal::Passer,
            accueil::Geste::Valider | accueil::Geste::Retour => Signal::Valider,
        });
        let Some(c) = self.accueil.as_mut().and_then(|a| a.geste(g)) else {
            return;
        };
        match c {
            Choix::Continuer => self.fermer_accueil(),
            Choix::Rouvrir => {
                self.fermer_accueil();
                self.rouvrir();
            }
            Choix::Partir(d) => {
                self.fermer_accueil();
                match d {
                    Depart::Scene(n) => self.changer_scene(&n, false),
                    Depart::Vue(f) => self.partir_d_une_vue(Path::new(&f)),
                }
            }
            Choix::Sauvegarder => {
                self.sauvegarder();
                if let (Some(a), Some(_)) = (&mut self.accueil, &self.sauvee) {
                    a.sauvee();
                }
            }
            Choix::Reglages => self.basculer_reglages(),
            Choix::Aide => self.contexte.aide = true,
            Choix::PleinEcran => self.plein_ecran(),
            Choix::Langue => self.changer_langue(),
            Choix::Son => self.changer_de_volume(),
            Choix::Quitter => boucle.exit(),
        }
    }

    fn changer_langue(&mut self) {
        let l = self.langue().autre();
        self.contexte.langue = l;
        self.contexte.message = None;
        self.appliquer_reglages();
        self.preferences.langue = Some(l);
        self.garder_les_preferences();
    }

    fn changer_de_volume(&mut self) {
        self.son.changer_de_volume();
        let v = self.son.volume;
        if let Some(a) = &mut self.accueil {
            a.regler_le_son(v);
        }
        self.preferences.son = v;
        self.garder_les_preferences();
    }

    fn garder_les_preferences(&mut self) {
        let texte = self.preferences.ecrire();
        let r = Dossier::ouvrir(&self.options.sauvegardes).and_then(|mut d| {
            stockage::publier(&mut d, preferences::FICHIER, "jeu", texte.as_bytes(), |_| true)
        });
        if let Err(e) = r {
            self.echouer(&Panne::fichier(textes::REGLAGES_NON_GARDES, &e));
        }
    }

    fn touche_d_accueil(&mut self, boucle: &ActiveEventLoop, e: &KeyEvent) {
        let g = match e.logical_key.as_ref() {
            Key::Named(NamedKey::ArrowUp) => accueil::Geste::Monter,
            Key::Named(NamedKey::ArrowDown) => accueil::Geste::Descendre,
            _ if e.repeat => return,
            Key::Named(NamedKey::Enter) => accueil::Geste::Valider,
            Key::Named(NamedKey::Escape) => accueil::Geste::Retour,
            Key::Named(NamedKey::F11) => return self.plein_ecran(),
            Key::Character("q") if self.modificateurs.super_key() => return boucle.exit(),
            // Un test se signale de partout.
            Key::Character("b") => return self.signaler(),
            _ => return,
        };
        self.geste_d_accueil(boucle, g);
    }

    fn ligne_visee(&self) -> Option<usize> {
        let (g, a) = (self.gpu.as_ref()?, self.accueil.as_ref()?);
        let (t, p) = (g.surface.taille(), self.pointeur.place);
        let e = g.fenetre.scale_factor() as f32;
        let n = a.montrer(self.langue()).0.len();
        interface::ligne_de_l_accueil(n, (t.0 as f32, t.1 as f32), e, (p.x as f32, p.y as f32))
    }

    /// L'endroit et l'heure d'une vue, avec les réglages du joueur.
    fn partir_d_une_vue(&mut self, f: &Path) {
        let lue = std::fs::read_to_string(f)
            .map_err(|e| e.to_string())
            .and_then(|t| Vue::lire(&t))
            .and_then(|v| rouvrir_vue(&self.options.contenu, &v));
        match lue {
            Ok(p) => self.remplacer(p, false),
            Err(e) => self.manquer(textes::VUE_IMPOSSIBLE, format_args!("{} : {e}", f.display())),
        }
    }

    fn ouvrir_vue(&mut self, f: &Path) {
        let lue = std::fs::read_to_string(f)
            .map_err(|e| e.to_string())
            .and_then(|t| Vue::lire(&t))
            .and_then(|v| Ok((rouvrir_vue(&self.options.contenu, &v)?, reglages_de(&v))));
        match lue {
            Ok((p, r)) => {
                // Alléger l'image appartient à la machine, pas à la vue.
                self.reglages.effets = Effets {
                    tenir_30: self.reglages.effets.tenir_30,
                    ..r.effets
                };
                self.appliquer_reglages();
                self.remplacer(p, false);
                self.annoncer(textes::VUE_ROUVERTE);
            }
            Err(e) => self.manquer(textes::VUE_IMPOSSIBLE, format_args!("{} : {e}", f.display())),
        }
    }

    // --- Gestes

    fn recevoir_geste(&mut self) {
        if let Some(m) = &mut self.mesures {
            m.geste(self.horloge.maintenant());
        }
    }

    /// Touches de déplacement et de regard. Vrai : la touche a servi.
    fn tenir(&mut self, e: &KeyEvent) -> bool {
        let PhysicalKey::Code(c) = e.physical_key else {
            return false;
        };
        let enfoncee = e.state == ElementState::Pressed;
        let fleche = matches!(
            c,
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight
        );
        // Une touche qui se relâche se relâche toujours. Enfoncée, elle peut servir à autre chose.
        let ailleurs = self.contexte.saisie.is_some()
            || self.commande()
            || self.accueil.is_some()
            || (fleche && self.reglages_ouverts);
        if enfoncee && ailleurs {
            return false;
        }
        self.mains.noter(c, enfoncee) && {
            self.transmettre();
            true
        }
    }

    /// Cmd sur Mac, Ctrl ailleurs.
    fn commande(&self) -> bool {
        self.modificateurs.super_key() || self.modificateurs.control_key()
    }

    /// Donne à la partie ce que les mains tiennent, si cela a changé.
    fn transmettre(&mut self) {
        let e = self.mains.elan();
        if e != self.elan {
            self.elan = e;
            self.commander(Commande::Tenir(e));
        }
    }

    fn lacher(&mut self) {
        self.mains.lacher();
        self.transmettre();
    }

    /// Prend ou rend la souris. Prise, elle disparaît et tourne le regard.
    fn prendre_souris(&mut self, prise: bool) {
        let Some(g) = &self.gpu else { return };
        if prise == self.souris_prise {
            return;
        }
        if prise {
            let f = &g.fenetre;
            let r = f
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| f.set_cursor_grab(CursorGrabMode::Confined));
            if let Err(e) = r {
                eprintln!("souris non prise : {e}");
                return self.annoncer(textes::SOURIS_NON_PRISE);
            }
        } else {
            let _ = g.fenetre.set_cursor_grab(CursorGrabMode::None);
        }
        g.fenetre.set_cursor_visible(!prise);
        self.souris_prise = prise;
        self.pointeur.bouton = None;
        if prise {
            self.annoncer(textes::SOURIS_PRISE);
        }
    }

    fn touche(&mut self, boucle: &ActiveEventLoop, e: &KeyEvent) {
        if let (PhysicalKey::Code(p), Key::Character(c)) = (e.physical_key, e.logical_key.as_ref())
            && !self.modificateurs.alt_key()
        {
            self.contexte.lettres.apprendre(p, c);
        }
        // Une majuscule seule ne dirige rien.
        let seule = matches!(
            e.logical_key,
            Key::Named(NamedKey::Shift | NamedKey::Control | NamedKey::Alt | NamedKey::Super)
        );
        if e.state == ElementState::Pressed && !seule {
            self.reprendre_la_main();
        }
        if self.tenir(e) || e.state != ElementState::Pressed {
            return;
        }
        if self.accueil_devant() {
            return self.touche_d_accueil(boucle, e);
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
        if self.reglages_ouverts {
            match e.logical_key.as_ref() {
                Key::Named(NamedKey::ArrowUp) => self.reglages.monter(-1),
                Key::Named(NamedKey::ArrowDown) => self.reglages.monter(1),
                Key::Named(NamedKey::ArrowLeft) => self.reglages.changer(false),
                Key::Named(NamedKey::ArrowRight) => self.reglages.changer(true),
                Key::Named(NamedKey::Escape) => return self.basculer_reglages(),
                _ => return self.touche_ordinaire(boucle, e),
            }
            self.son.signaler(Signal::Passer);
            return self.appliquer_reglages();
        }
        self.touche_ordinaire(boucle, e);
    }

    fn touche_ordinaire(&mut self, boucle: &ActiveEventLoop, e: &KeyEvent) {
        let loupe = |l: f64| {
            Commande::Geste(Geste {
                loupe: l,
                ..Geste::default()
            })
        };
        match e.physical_key {
            PhysicalKey::Code(KeyCode::KeyX) => return self.commander(loupe(1.0)),
            PhysicalKey::Code(KeyCode::KeyZ) => return self.commander(loupe(-1.0)),
            _ => {}
        }
        if let Key::Character(c) = e.logical_key.as_ref() {
            match c {
                "+" | "=" => return self.commander(Commande::Exposer(0.5)),
                "-" | "6" => return self.commander(Commande::Exposer(-0.5)),
                _ => {}
            }
        }
        // Le reste ne se répète pas quand la touche reste enfoncée.
        if e.repeat {
            return;
        }
        match e.logical_key.as_ref() {
            Key::Named(NamedKey::Space) => self.commander(Commande::BasculerPause),
            Key::Named(NamedKey::F11) => self.plein_ecran(),
            Key::Named(NamedKey::Enter) => {
                self.lacher();
                self.contexte.saisie = Some(Saisie::Tars(String::new()));
            }
            Key::Named(NamedKey::Tab) => self.prendre_souris(!self.souris_prise),
            Key::Named(NamedKey::Escape) => {
                if self.souris_prise {
                    self.prendre_souris(false);
                } else if self.contexte.aide {
                    self.contexte.aide = false;
                } else {
                    self.ouvrir_accueil();
                }
            }
            Key::Character(c) => match c.to_lowercase().as_str() {
                "q" if self.modificateurs.super_key() => boucle.exit(),
                "c" => self.commander(Commande::Suivant),
                "f" => self.commander(Commande::Solidaire(!self.partie.point().solidaire)),
                "l" => self.commander(Commande::Accelerer(true)),
                "j" => self.commander(Commande::Accelerer(false)),
                "k" => self.commander(Commande::Vitesse(1.0)),
                "t" => {
                    self.lacher();
                    let d = kerr_mesures::temps::DateUtc::depuis_tai(self.partie.date());
                    let texte = d.map(|d| {
                        d.0.to_string()
                            .chars()
                            .take(16)
                            .collect::<String>()
                            .replace('T', " ")
                    });
                    self.contexte.saisie = Some(Saisie::Date(texte.unwrap_or_default()));
                }
                "r" => {
                    self.lacher();
                    self.basculer_reglages();
                }
                "s" if self.commande() => self.sauvegarder(),
                "o" => self.rouvrir(),
                "g" => self.scene_suivante(),
                "n" => self.commander(Commande::Depart),
                "b" => self.signaler(),
                "y" => self.filmer(!self.filme),
                "u" => {
                    self.preferences.cadran ^= true;
                    self.garder_les_preferences();
                }
                "v" => self.vue_a_noter = true,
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
        let (s, date) = match &mut self.contexte.saisie {
            Some(Saisie::Date(s)) => (s, true),
            Some(Saisie::Tars(s)) => (s, false),
            None => return,
        };
        let place = if date { 20 } else { 160 };
        match e.logical_key.as_ref() {
            Key::Named(NamedKey::Escape) => self.contexte.saisie = None,
            Key::Named(NamedKey::Backspace) => {
                s.pop();
            }
            // La phrase d'avant, à corriger plutôt qu'à réécrire.
            Key::Named(NamedKey::ArrowUp) if !date => s.clone_from(&self.ordres.derniere),
            Key::Named(NamedKey::Enter) if !date => {
                let s = std::mem::take(s);
                self.contexte.saisie = None;
                if !s.trim().is_empty() {
                    self.demander_a_tars(&s);
                }
            }
            Key::Named(NamedKey::Enter) => match lire_date(s) {
                Some(d) => {
                    self.contexte.saisie = None;
                    self.coupe = true;
                    self.commander(Commande::Date(d));
                }
                None => self.annoncer(textes::DATE_ATTENDUE),
            },
            _ => {
                let Some(t) = &e.text else { return };
                let convient =
                    |c: &char| !c.is_control() && (!date || c.is_ascii_digit() || "-: ".contains(*c));
                for c in t.chars().filter(convient) {
                    if s.chars().count() < place {
                        s.push(c);
                    }
                }
            }
        }
    }

    // --- TARS

    fn demander_a_tars(&mut self, phrase: &str) {
        phrase.clone_into(&mut self.ordres.derniere);
        let l = self.langue();
        let altitude = self.contexte.cadran_altitude;
        let compris = kerr_tars::comprendre(phrase, &self.departs(), altitude);
        println!("TARS : « {phrase} » : {compris:?}");
        match compris {
            Ok(ordres) => {
                let dit = kerr_tars::annoncer(&ordres, l);
                let partie = &self.partie;
                self.ordres.recevoir(ordres, || partie.sauvegarder());
                if !dit.is_empty() {
                    self.dire(textes::T_REPONSE.avec(l, [&dit]));
                }
            }
            Err(e) => {
                self.son.signaler(Signal::Prevenir);
                match e {
                    Incompris::Mot(m) => self.dire(textes::T_INCOMPRIS.avec(l, [&m])),
                    Incompris::Rien => self.annoncer(textes::T_RIEN),
                    Incompris::TropLong => self.annoncer(textes::T_TROP_LONG),
                }
            }
        }
    }

    /// Un ordre de plus, une fois arrivé là où menait le précédent.
    fn suivre_tars(&mut self) {
        let pret = !self.partie.en_passage() && self.contexte.chargement.is_none();
        let Some(o) = self.ordres.suivant(pret) else {
            return;
        };
        let maintenant = kerr_mesures::temps::DateUtc::depuis_tai(self.partie.date()).map(|d| d.0.champs().0);
        let date = |j: i32, m: i32, h: [i32; 3]| {
            let [a, ..] = maintenant.ok()?;
            let u = |v: i32| u8::try_from(v).ok();
            kerr_mesures::temps::DateUtc::new(a, u(m)?, u(j)?, u(h[0])?, u(h[1])?, u(h[2])?).ok()
        };
        let commande = match o {
            Ordre::Jeu(c, _) => Some(c),
            Ordre::Heure(s) => maintenant
                .ok()
                .and_then(|[_, m, j, ..]| date(j, m, [s / 3600, s / 60 % 60, 0].map(|v| v as i32)))
                .map(Commande::Date),
            // Un 29 février demandé une année ordinaire se refuse, comme toute date qui n'existe pas.
            Ordre::Jour(j, m) => match maintenant.ok().map(|[_, _, _, h, min, s]| [h, min, s]) {
                Some(h) => match date(i32::from(j), i32::from(m), h) {
                    Some(d) => Some(Commande::Date(d)),
                    None => return self.refuser_a_tars(textes::T_DATE_ABSENTE.dire(self.langue())),
                },
                None => None,
            },
            o => return self.faire_hors_de_la_partie(o),
        };
        let Some(c) = commande else {
            return self.refuser_a_tars(textes::VALEUR_REFUSEE.dire(self.langue()));
        };
        self.coupe |= matches!(c, Commande::Date(_) | Commande::Decaler(_));
        if let Err(r) = self.partie.commander(c) {
            let dit = dire_refus(self.langue(), &r);
            self.refuser_a_tars(&dit);
        }
    }

    /// Le jeu refuse un des ordres : toute la phrase se défait.
    fn refuser_a_tars(&mut self, raison: &str) {
        if let Some(o) = self.ordres.annuler() {
            self.remettre(&o);
        }
        self.son.signaler(Signal::Prevenir);
        self.dire(textes::T_REFUSE.avec(self.langue(), [&raison]));
    }

    fn remettre(&mut self, octets: &[u8]) {
        let contenu = self.options.contenu.clone();
        match Partie::rouvrir(octets, IdSession(1), &|f| std::fs::read(contenu.join(f))) {
            Ok(p) => self.remplacer(p, false),
            Err(e) => self.manquer(textes::AUCUNE_SAUVEGARDE, format_args!("{e:?}")),
        }
    }

    fn faire_hors_de_la_partie(&mut self, o: Ordre) {
        match o {
            Ordre::Jeu(..) | Ordre::Heure(_) | Ordre::Jour(..) => {}
            Ordre::Partir(_, Depart::Scene(n)) => self.changer_scene(&n, false),
            Ordre::Partir(_, Depart::Vue(f)) => self.partir_d_une_vue(Path::new(&f)),
            Ordre::Filmer(oui) => self.filmer(oui),
            Ordre::Photo => self.photo = Some((self.nom_de_photo(), false)),
            Ordre::Cadran(oui) => {
                self.preferences.cadran = oui;
                self.garder_les_preferences();
            }
            Ordre::Son(v) => {
                self.son.volume = v;
                self.preferences.son = v;
                self.garder_les_preferences();
            }
            Ordre::Langue(l) => {
                if l != self.langue() {
                    self.changer_langue();
                }
            }
            Ordre::Effet(cle, oui) => {
                self.reglages.poser(cle, if oui { "oui" } else { "non" });
                self.appliquer_reglages();
                self.garder_les_reglages();
            }
            Ordre::PleinEcran => self.plein_ecran(),
            Ordre::Sauver => self.sauvegarder(),
            Ordre::Rouvrir => self.rouvrir(),
            Ordre::Noter => self.vue_a_noter = true,
            Ordre::Annuler => match self.ordres.annuler() {
                Some(o) => self.remettre(&o),
                None => self.annoncer(textes::T_RIEN_A_ANNULER),
            },
            Ordre::Repondre(q) => self.repondre(q),
        }
    }

    fn repondre(&mut self, q: Question) {
        let l = self.langue();
        let vol = self.cliche.as_ref().and_then(|c| self.partie.vol(c));
        let dit = match (q, vol) {
            (Question::Aide, _) => textes::T_EXEMPLES.dire(l).to_owned(),
            (Question::Heure, _) => match kerr_mesures::temps::DateUtc::depuis_tai(self.partie.date()) {
                Ok((d, _)) => {
                    let ([a, m, j, h, min, _], _) = d.champs();
                    let jour = kerr_langue::jour(l, i64::from(a), m as usize, j as u32);
                    textes::R_HEURE.avec(l, [&jour, &format_args!("{h:02}:{min:02}")])
                }
                Err(_) => textes::VALEUR_REFUSEE.dire(l).to_owned(),
            },
            (_, None) => textes::VUE_IMPOSSIBLE.dire(l).to_owned(),
            (Question::Vitesse, Some(_)) => interface::mouvement(l, self.allure.lue),
            (Question::Hauteur, Some(v)) => match v.hauteur {
                Some(h) => textes::DU_SOL.avec(l, [&interface::longueur(l, h)]),
                None => textes::ALTITUDE.avec(l, [&interface::longueur(l, v.altitude)]),
            },
            (Question::Place, Some(v)) => {
                let corps = &self.partie.scene().corps[v.corps];
                let terre = corps.nom.to_string() == "kerr:terre";
                let connu = kerr_tars::proche(v.longitude, v.latitude).filter(|_| terre);
                let nom = connu.as_ref().unwrap_or(&corps.titre).dire(l);
                let nom = kerr_langue::avec_article(l, nom);
                let haut = interface::longueur(l, v.hauteur.unwrap_or(v.altitude));
                if v.altitude < 200e3 {
                    textes::R_PLACE.avec(l, [&nom, &interface::lieu(l, v.latitude, v.longitude), &haut])
                } else {
                    textes::R_LOIN.avec(l, [&nom, &haut])
                }
            }
        };
        self.dire(dit);
        self.message_jusqu_a =
            self.horloge.maintenant() + Duree::secondes(if q == Question::Aide { 15 } else { 7 });
    }

    /// La personne touche aux commandes : TARS lui laisse la place, tout de suite.
    fn reprendre_la_main(&mut self) {
        if self.ordres.interrompre() {
            self.annoncer(textes::T_INTERROMPU);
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

    /// Le film commence à la prochaine image montrée, et s'arrête tout de suite.
    fn filmer(&mut self, oui: bool) {
        self.filme = oui;
        if !oui && let Some((t, _)) = self.tournage.take() {
            self.photos.push(t.finir());
        }
    }

    /// Ce qu'un film dit de lui : ni chemin, ni nom de personne.
    fn legende(&self) -> String {
        format!(
            "kerr-film 1\nscene {}\nprogramme {}\nsources contenu/ORIGINES.tsv et contenu/FINES.tsv de cette version\n",
            self.options.scene,
            kerr_hote::REVISION
        )
    }

    fn plein_ecran(&mut self) {
        if let Some(g) = &self.gpu {
            let actuel = g.fenetre.fullscreen().is_some();
            g.fenetre
                .set_fullscreen((!actuel).then_some(Fullscreen::Borderless(None)));
        }
    }

    /// Donne les réglages au moteur, et au panneau s'il est ouvert.
    /// Réglages du joueur, avec la définition que la machine tient en ce moment.
    fn effets(&mut self) -> Effets {
        let mut e = self.reglages.effets;
        self.souplesse.regler(e.definition);
        if e.tenir_30 {
            e.definition = self.souplesse.definition();
        }
        e
    }

    /// La machine ne tient plus trente images par seconde, ou les tient de nouveau.
    fn assouplir(&mut self, gpu: f64, periode: f64) {
        if !self.reglages.effets.tenir_30 || !self.souplesse.noter(gpu, periode) {
            return;
        }
        self.appliquer_reglages();
        let quoi = if self.souplesse.allegee() {
            textes::IMAGE_ALLEGEE
        } else {
            textes::IMAGE_REVENUE
        };
        let l = self.langue();
        self.dire(quoi.avec(l, [&pour_cent(l, self.souplesse.definition())]));
    }

    fn appliquer_reglages(&mut self) {
        self.reglages_notes = Arc::new(notes_de(&self.reglages));
        let effets = self.effets();
        if let Some(g) = &mut self.gpu {
            g.moteur.effets = effets;
        }
        self.contexte.reglages = self
            .reglages_ouverts
            .then(|| (self.reglages.lignes(self.langue()), self.reglages.choisie));
    }

    /// Ouvre ou ferme le panneau. En le fermant, les choix sont gardés pour la prochaine fois.
    fn basculer_reglages(&mut self) {
        self.reglages_ouverts = !self.reglages_ouverts;
        self.appliquer_reglages();
        if self.reglages_ouverts {
            return;
        }
        self.garder_les_reglages();
    }

    fn garder_les_reglages(&mut self) {
        let texte = self.reglages.ecrire();
        let r = Dossier::ouvrir(&self.options.sauvegardes).and_then(|mut d| {
            stockage::publier(&mut d, reglages::FICHIER, "jeu", texte.as_bytes(), |_| true)
        });
        if let Err(e) = r {
            self.echouer(&Panne::fichier(textes::REGLAGES_NON_GARDES, &e));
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
        if self.accueil.is_some() {
            let ligne = self.ligne_visee().filter(|_| self.accueil_devant());
            if let (Some(a), Some(i)) = (&mut self.accueil, ligne)
                && a.viser(i)
            {
                self.son.signaler(Signal::Passer);
            }
            return;
        }
        let (Some(b), Some(g)) = (self.pointeur.bouton, &self.gpu) else {
            return;
        };
        let h = f64::from(g.surface.taille().1).max(1.0);
        let d = ((place.x - avant.x) / h, (place.y - avant.y) / h);
        self.pointeur.chemin += hypot(place.x - avant.x, place.y - avant.y);
        let g = match b {
            MouseButton::Left if !self.pointeur.regarde => Geste {
                orbite: d,
                ..Geste::default()
            },
            // Le ciel suit la main.
            MouseButton::Left | MouseButton::Right => Geste {
                regard: (-d.0, d.1),
                ..Geste::default()
            },
            MouseButton::Middle => Geste {
                orbite: d,
                ..Geste::default()
            },
            _ => return,
        };
        self.commander(Commande::Geste(g));
    }

    fn appuyer(&mut self, boucle: &ActiveEventLoop, bouton: MouseButton, etat: ElementState) {
        if self.accueil.is_some() {
            let ligne = self.ligne_visee().filter(|_| self.accueil_devant());
            if (bouton, etat) == (MouseButton::Left, ElementState::Pressed)
                && let (Some(a), Some(i)) = (&mut self.accueil, ligne)
            {
                a.viser(i);
                self.geste_d_accueil(boucle, accueil::Geste::Valider);
            }
            return;
        }
        if etat == ElementState::Pressed {
            self.pointeur.bouton = Some(bouton);
            self.pointeur.chemin = 0.0;
            // Un geste commencé garde son sens jusqu'au bout.
            self.pointeur.regarde = self.partie.hauteur().is_some_and(|h| h < PRES_DU_SOL);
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
        if self.erreur.is_some() {
            return boucle.exit();
        }
        if self.endurance.is_some() {
            return self.endurer();
        }
        let Some(depart) = self.depart else { return };
        let ecoule = (self.horloge.maintenant() - depart).en_secondes();
        while let Some((t, etape)) = self.options.parcours.etapes.get(self.etape).cloned() {
            // Une perte provoquée doit avoir été vue et réparée avant la suite.
            if let Some(n) = self.perte_attendue {
                if self.reprises == n {
                    return;
                }
                if self.contexte.chargement.is_none() {
                    self.perte_attendue = None;
                    println!("reprise après perte du GPU : scène revenue");
                }
            }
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
                Etape::Noter => self.vue_a_noter = true,
                Etape::Vue(f) => self.ouvrir_vue(Path::new(&f)),
                Etape::Filmer(oui) => self.filmer(oui),
                Etape::Tars(t) => match t.strip_suffix('_') {
                    Some(t) => self.contexte.saisie = Some(Saisie::Tars(t.to_owned())),
                    None => {
                        self.contexte.saisie = None;
                        self.demander_a_tars(&t);
                    }
                },
                Etape::Accueil(None) => self.ouvrir_accueil(),
                Etape::Accueil(Some(g)) => self.geste_d_accueil(boucle, g),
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
                Etape::Perdre => {
                    if let Some(g) = &self.gpu {
                        g.p.provoquer_perte();
                    }
                    self.perte_attendue = Some(self.reprises);
                }
                Etape::Note(n) => println!("{n}"),
                Etape::Effet(cle, valeur) => {
                    self.reglages.poser(&cle, &valeur);
                    self.appliquer_reglages();
                }
                Etape::Bilan(n) => {
                    if let Some(m) = &mut self.mesures {
                        println!("{}", m.clore(&n));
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
            titre: match self.options.taille {
                Some((l, h)) => textes::FENETRE_REDUITE.avec(self.langue(), [&p.titre, &l, &h]),
                None => p.titre.clone(),
            },
            rang: (rang.max(1), total),
            fait,
            voir,
            ecoule: self.instant_du_test(),
            duree: p.duree,
            detail: self.endurance.as_ref().map(|e| {
                let (n, sur) = e.avancee();
                textes::CHANGEMENT.avec(self.langue(), [&n, &sur])
            }),
        })
    }

    /// La personne qui regarde a vu quelque chose d'anormal : l'instant, l'étape et l'écran sont gardés.
    fn signaler(&mut self) {
        let Some(b) = self.bandeau() else {
            self.annoncer(textes::RIEN_A_SIGNALER);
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
        self.dire(textes::PROBLEME_NOTE.avec(self.langue(), [&t]));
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
        if let Some(nom) = e.avancer(&self.options.scene, self.contexte.chargement, || g.p.vivants()) {
            self.changer_scene(&nom, true);
        }
    }

    // --- Images

    fn tour(&mut self, boucle: &ActiveEventLoop) {
        self.suivre_parcours(boucle);
        self.suivre_tars();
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
                eprintln!("vue impossible : {e:?}");
                self.annoncer(textes::VUE_IMPOSSIBLE);
                return Ok(());
            }
        };
        let saut = self.coupe || self.contexte.chargement.is_some();
        let vol = self.partie.vol(&cliche);
        self.allure.suivre(vol.as_ref(), dt.en_secondes(), saut);
        let vitesse = self.allure.vitesse.norme();
        let entendu = self.son.suivre(vol.as_ref(), vitesse, self.devant);
        self.contexte.cadran_altitude = vol.map_or(f64::INFINITY, |v| v.altitude);
        self.contexte.cadran = vol
            .filter(|_| self.preferences.cadran)
            .map(|v| (v, self.allure.lue));
        if self.contexte.message.is_some() && debut > self.message_jusqu_a {
            self.contexte.message = None;
        }
        self.contexte.rappel = debut < self.rappel_jusqu_a;
        self.contexte.test = self.bandeau();
        let l = self.langue();
        self.contexte.accueil = self
            .accueil
            .as_ref()
            .filter(|_| self.accueil_devant())
            .map(|a| a.montrer(l));
        self.contexte.mesures = self.mesures.as_ref().map(|m| m.lignes(l));
        let langue = l;
        if let (Some(l), Some(g)) = (&mut self.contexte.mesures, &self.gpu) {
            let part = pour_cent(langue, g.moteur.effets.definition);
            l.push(textes::MESURE_DEFINITION.avec(langue, [&part]));
        }
        self.contexte.film = self
            .tournage
            .as_ref()
            .map(|(_, depart)| depart.map_or(0.0, |d| (debut - d).en_secondes()));
        let legende = (self.filme && self.tournage.is_none()).then(|| self.legende());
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
        if self.contexte.chargement.is_none()
            || !self.contexte.masquee
            || self.contexte.test.is_some()
            || self.contexte.accueil.is_some()
        {
            let t = self.partie.tableau(&cliche);
            let noms: Vec<String> = self
                .partie
                .scene()
                .corps
                .iter()
                .map(|c| c.titre.dire(langue).to_owned())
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
                    for d in s.demander(&cliche, g.moteur.effets.taille(taille)) {
                        let (carte, cle) = (d.carte, d.cle);
                        if !c.demander(d) {
                            s.abandonner(carte, cle);
                        }
                    }
                }
                g.moteur.dessiner(&g.p, s, &demande)?;
                if let Some(p) = self
                    .partie
                    .prise(dt, self.coupe, Arc::clone(&self.reglages_notes))
                {
                    self.memoire.noter(p);
                }
                self.coupe = false;
                // Le sol de cette image arrête la caméra de la suivante.
                let ancre = self.partie.rang_ancre();
                if let Some(h) = s.survol(&cliche, ancre) {
                    self.partie.survoler(h);
                }
            }
            None => g.moteur.vider(&g.p, &vue)?,
        }
        let (mut faute, mut annonce) = (None, None);
        // Avant les textes : le film montre le monde, pas l'interface.
        if let (true, Some(i)) = (self.filme, &montree) {
            let ecran = i.texture();
            if self.tournage.as_ref().is_some_and(|t| !t.0.peut_continuer(ecran)) {
                self.filme = false;
                self.photos.extend(self.tournage.take().map(|t| t.0.finir()));
            } else if let Some(legende) = legende {
                let dossier = self.options.sauvegardes.join("films");
                match Tournage::commencer(&g.p, ecran, &dossier, legende, langue) {
                    Ok(t) => {
                        annonce = t
                            .possible
                            .map(|s| textes::ON_FILME.avec(langue, [&interface::duree_ronde(langue, s)]));
                        self.tournage = Some((t, None));
                    }
                    Err(e) => {
                        self.filme = false;
                        faute = Some(e);
                    }
                }
            }
            if let Some((t, depart)) = self.tournage.as_mut().filter(|t| t.0.pret()) {
                let instant = (debut - *depart.get_or_insert(debut)).en_secondes().max(0.0);
                t.prendre(&g.p, ecran, Duration::from_secs_f64(instant), entendu);
            }
        }
        if let (Some((f, textes)), Some(s)) = (self.photo.take(), &mut g.scene) {
            let textes = textes.then_some((&mut g.plume, &page));
            let r = photographier(&g.p, &mut g.moteur, s, &demande, g.surface.format(), textes);
            match r {
                Ok(o) => self.photos.push(std::thread::spawn(move || {
                    // Le nom suffit à l'écran : un chemin entier en déborde.
                    let court = Path::new(&f)
                        .file_name()
                        .map_or(f.clone(), |n| n.to_string_lossy().into_owned());
                    enregistrer(&o, taille, &f).map(|()| textes::IMAGE_ENREGISTREE.avec(langue, [&court]))
                })),
                Err(e) => faute = Some(Panne::new(textes::IMAGE_NON_ENREGISTREE, e)),
            }
        }
        // La vue de quelqu'un est une image arrêtée quelque part : en plein passage, on attend l'arrivée.
        if self.vue_a_noter
            && self.contexte.chargement.is_none()
            && !self.partie.en_passage()
            && let Some(s) = &mut g.scene
        {
            self.vue_a_noter = false;
            let mut v = self.partie.noter_vue();
            v.reglages = notes_de(&self.reglages);
            let mut noter = |c: &str, t: String| v.notes.push((c.to_owned(), t));
            noter("taille", format!("{}x{}", taille.0, taille.1));
            if let Ok((facteur, _)) = g.moteur.exposition(&g.p) {
                noter("exposition", facteur.to_string());
            }
            noter("finesse", format!("{:?}", self.options.finesse).to_lowercase());
            noter("programme", kerr_hote::REVISION.into());
            noter("machine", g.p.fiche().nom.clone());
            noter("systeme", std::env::consts::OS.into());
            // L'image seule pour la comparer, puis l'écran tel qu'il est : le défaut peut être dans un texte.
            let mut prendre =
                |textes| photographier(&g.p, &mut g.moteur, s, &demande, g.surface.format(), textes);
            let images = prendre(None).and_then(|a| Ok((a, prendre(Some((&mut g.plume, &page)))?)));
            match images {
                Ok(i) => {
                    let dossier = self.options.sauvegardes.join("vues");
                    let moment = self.memoire.garder(v);
                    self.photos.push(std::thread::spawn(move || {
                        crate::vues::garder(&dossier, &moment, taille, &i, langue)
                    }));
                }
                Err(e) => faute = Some(Panne::new(textes::VUE_NON_NOTEE, e)),
            }
        }
        let dessinee = self.horloge.maintenant();
        g.plume.poser(&g.p, &page, &vue, taille)?;
        let index = g.p.queue.submit([]);
        if let Some(i) = montree {
            g.fenetre.pre_present_notify();
            i.presenter(&g.p);
        } else {
            self.non_montrees += 1;
        }
        let presentee = self.horloge.maintenant();
        // Une suite interrompue par un chargement ou une fenêtre cachée ne fait pas une période.
        let suivie = !self.cachee && self.contexte.chargement.is_none();
        let periode = self.montree.filter(|_| suivie).map(|m| presentee - m);
        self.montree = suivie.then_some(presentee);
        let _ = g.p.device.poll(wgpu::PollType::Poll);
        let fin = self.horloge.maintenant();
        let travail = (dessinee - debut) - (pris - attente);
        let mut juger = None;
        if self.contexte.chargement.is_none() {
            let gpu: Duration = g.moteur.durees().map_or(Duration::ZERO, |d| d.iter().sum());
            // Une image d'avance de plus laisse le processeur et le GPU travailler ensemble.
            // L'envoi n'est pas du travail : il attend une carte en retard, et compterait son temps deux fois.
            let processeur = travail.en_secondes();
            let cout = if self.options.avance > 1 {
                processeur.max(gpu.as_secs_f64())
            } else {
                processeur + gpu.as_secs_f64()
            };
            if let Some(periode) = periode {
                self.cadence.noter(cout, periode.en_secondes());
                // Sans chronomètre, le GPU est supposé travailler tout le temps.
                let gpu = g
                    .moteur
                    .durees()
                    .map_or(periode.en_secondes(), |_| gpu.as_secs_f64());
                juger = Some((gpu, periode.en_secondes()));
            }
        }
        if let (Some(m), Some(periode)) = (&mut self.mesures, periode) {
            m.presentee(
                self.image,
                index,
                Image {
                    periode,
                    attente: pris - attente,
                    processeur: travail,
                    dessin: dessinee - pris,
                    envoi: fin - dessinee,
                    gpu: g.moteur.durees(),
                },
            );
        }
        if self.depart.is_none() && g.scene.is_some() {
            self.depart = Some(fin);
        }
        self.cliche = Some(cliche);
        match juger {
            Some((gpu, periode)) => self.assouplir(gpu, periode),
            None => self.souplesse.oublier(),
        }
        if let Some(e) = faute {
            self.echouer(&e);
        }
        if let Some(a) = annonce {
            self.dire(a);
        }
        self.recevoir_photos(false);
        Ok(())
    }

    /// Annonce les images écrites. `toutes` : attend aussi celles qui ne le sont pas encore.
    fn recevoir_photos(&mut self, toutes: bool) {
        let (finies, reste) = self
            .photos
            .drain(..)
            .partition(|f: &std::thread::JoinHandle<_>| toutes || f.is_finished());
        self.photos = reste;
        for f in finies {
            match f.join() {
                Ok(Ok(fait)) => self.dire(fait),
                Ok(Err(e)) => self.echouer(&e),
                Err(_) => self.manquer(textes::IMAGE_NON_ENREGISTREE, "l'écriture s'est arrêtée"),
            }
        }
    }

    /// Attend le moment de l'image suivante : un rythme régulier, jamais plus rapide que voulu.
    fn patienter(&mut self) {
        let zero = Instant::new(Duree::ZERO);
        let heure = self.cadence.suivante((self.avant - zero).en_secondes());
        if let Some(h) = Duree::depuis_secondes(heure) {
            self.horloge.attendre(zero + h);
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
                self.manquer(textes::SCENE_NON_CHARGEE, e);
            }
        }
    }

    fn fermer(&mut self) {
        // Un film en cours se termine, avec les images encore sur la carte.
        self.filmer(false);
        if let Some(g) = &self.gpu {
            let _ = g.p.device.poll(wgpu::PollType::wait_indefinitely());
        }
        // Une image demandée juste avant de quitter finit de s'écrire.
        self.recevoir_photos(true);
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
        // Le film garde ce qui était écrit.
        self.filmer(false);
        let fenetre = self.gpu.take().map(|g| Arc::clone(&g.fenetre));
        self.mesures = None;
        let suite = match (e, fenetre) {
            (ErreurGpu::Perdu(d), Some(f)) => {
                println!("périphérique perdu ({d}), reprise");
                self.reprises += 1;
                if self.pertes.noter(self.horloge.maintenant()) {
                    self.preparer_gpu(f)
                } else {
                    Err(format!(
                        "la carte graphique s'arrête sans cesse ({d}). Mettre son pilote à jour, ou baisser la qualité \
                         de l'image"
                    ))
                }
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
) -> Result<Vec<u8>, String> {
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
    Ok(o)
}

/// Compresse et écrit une image déjà lue : plusieurs centaines de millisecondes, donc jamais sur le fil qui dessine.
/// « 66 % » ou « 66% ».
fn pour_cent(l: Langue, part: f32) -> String {
    textes::POUR_CENT.avec(l, [&format_args!("{:.0}", 100.0 * part)])
}

pub fn enregistrer(o: &[u8], taille: (u32, u32), fichier: &str) -> Result<(), Panne> {
    let mut png = Vec::new();
    let mut e = png::Encoder::new(&mut png, taille.0, taille.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    e.write_header()
        .and_then(|mut w| {
            w.write_image_data(o)?;
            w.finish()
        })
        .map_err(|e| Panne::new(textes::IMAGE_NON_ENREGISTREE, e))?;
    // D'un bloc : un disque plein se voit ici, pas à la fermeture silencieuse d'un tampon.
    std::fs::write(fichier, png).map_err(|e| Panne::fichier(textes::IMAGE_NON_ENREGISTREE, &e))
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
            WindowEvent::ModifiersChanged(m) => {
                self.modificateurs = m.state();
                // macOS ne dit pas qu'une touche se relâche pendant que Cmd est enfoncée.
                if self.commande() {
                    self.mains.lacher();
                }
                self.mains.accelerer(self.modificateurs.shift_key());
                self.transmettre();
            }
            WindowEvent::Focused(true) => self.devant = true,
            WindowEvent::Focused(false) => {
                self.devant = false;
                self.son.taire();
                self.lacher();
                self.prendre_souris(false);
                self.pointeur.bouton = None;
            }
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
            WindowEvent::MouseInput { state, button, .. } => {
                self.reprendre_la_main();
                self.appuyer(boucle, button, state);
            }
            WindowEvent::MouseWheel { .. } | WindowEvent::PinchGesture { .. } if self.accueil.is_some() => {}
            WindowEvent::MouseWheel { delta, .. } => {
                self.reprendre_la_main();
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
                self.reprendre_la_main();
                self.recevoir_geste();
                self.commander(Commande::Geste(Geste {
                    approche: delta * 8.0,
                    ..Geste::default()
                }));
            }
            WindowEvent::Occluded(cachee) => {
                self.cachee = cachee;
                if cachee {
                    self.son.taire();
                }
                // Le temps passé cachée n'est pas une période.
                self.montree = None;
            }
            WindowEvent::RedrawRequested if !self.cachee => {
                self.tour(boucle);
                if let Some(g) = &self.gpu {
                    g.fenetre.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, e: DeviceEvent) {
        let (true, DeviceEvent::MouseMotion { delta }, Some(g)) = (self.souris_prise, e, &self.gpu) else {
            return;
        };
        let h = f64::from(g.surface.taille().1).max(1.0);
        self.recevoir_geste();
        // Le regard suit la souris, comme une tête qu'on tourne.
        self.commander(Commande::Geste(Geste {
            regard: (delta.0 / h, -delta.1 / h),
            ..Geste::default()
        }));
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
