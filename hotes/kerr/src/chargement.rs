//! Chargement d'une scène en arrière-plan : lire, décoder, puis copier sur le GPU, sans jamais bloquer la fenêtre.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use kerr_contenu::scene::Scene;
use kerr_contenu::tuiles::{Cle, Tuile};
use kerr_hote::contenus;
use kerr_hote::equipe::{Equipe, ErreurEquipe, Jeton, Resultat};
use kerr_hote::horloge::Horloge;
use kerr_mesures::identite::Generation;
use kerr_mesures::temps::Duree;
use kerr_rendu::cartes::{Finesse, Pret, taches};
use kerr_rendu::moteur::{Archives, Atelier, SceneGpu};
use kerr_rendu::peripherique::Peripherique;
use kerr_rendu::tuiles::DemandeTuile;
use kerr_services::travaux::{Classe, Reglages};

enum Rendu {
    Pret(String, Result<Pret, String>),
    Scene(Result<SceneGpu, String>),
    Tuile(TuileLue),
}

/// Tuile prête à ranger, ou refusée par son décodeur.
pub struct TuileLue {
    pub carte: usize,
    pub cle: Cle,
    pub tuile: Option<Tuile>,
}

/// Une scène en route.
struct Demande {
    scene: Arc<Scene>,
    gpu: Arc<Peripherique>,
    atelier: Arc<Atelier>,
    attendus: usize,
    prets: HashMap<String, Arc<Pret>>,
}

pub struct Chargeur {
    equipe: Equipe<Rendu>,
    horloge: Horloge,
    contenu: PathBuf,
    finesse: Finesse,
    generation: Generation,
    demande: Option<Demande>,
    tuiles: VecDeque<TuileLue>,
    /// Tuiles gardées en mémoire graphique par archive.
    pile: u32,
}

pub enum Avancement {
    Repos,
    /// Part faite, de 0 à 1.
    EnCours(f32),
    Fini(Box<SceneGpu>),
    Echec(String),
}

impl Chargeur {
    pub fn new(contenu: PathBuf, finesse: Finesse, horloge: Horloge) -> Result<Self, ErreurEquipe> {
        // Deux cœurs restent à la fenêtre et au système.
        let coeurs = std::thread::available_parallelism().map_or(2, usize::from);
        let ouvriers = coeurs.saturating_sub(2).clamp(2, 8);
        let reglages = Reglages {
            ouvriers,
            en_cours_max: [1, ouvriers, ouvriers],
            attente_max: [4, 64, 64],
            vieillissement: Duree::secondes(10),
        };
        Ok(Self {
            equipe: Equipe::new(reglages, 128, horloge, None)?,
            horloge,
            contenu,
            finesse,
            generation: Generation::default(),
            demande: None,
            tuiles: VecDeque::new(),
            pile: match finesse {
                Finesse::Haute => 256,
                Finesse::Moyenne => 128,
                Finesse::Basse => 32,
            },
        })
    }

    /// Remplace tout chargement en cours : les résultats de l'ancien seront jetés.
    pub fn charger(&mut self, scene: Arc<Scene>, gpu: Arc<Peripherique>, atelier: Arc<Atelier>) {
        self.generation = self.generation.suivante();
        self.equipe.annuler_avant(self.generation);
        self.tuiles.clear();
        let liste = taches(&scene);
        self.demande = Some(Demande {
            scene,
            gpu,
            atelier,
            attendus: liste.len(),
            prets: HashMap::new(),
        });
        for t in liste {
            let chemin = self.contenu.join(&t.fichier);
            let finesse = self.finesse;
            self.proposer(move |jeton| {
                // La fermeture ou une autre scène n'attendent pas une carte que personne ne verra.
                if jeton.est_annule() {
                    return Rendu::Pret(t.fichier, Err("annulé".into()));
                }
                let lus = if t.sans_fichier() {
                    Ok(Vec::new())
                } else {
                    std::fs::read(chemin)
                };
                let r = lus
                    .map_err(|e| format!("{} : {e}", t.fichier))
                    .and_then(|o| t.preparer(&o, finesse).map_err(|e| e.to_string()));
                Rendu::Pret(t.fichier, r)
            });
        }
    }

    fn proposer(&self, tache: impl FnOnce(&Jeton) -> Rendu + Send + 'static) {
        let limite = self.horloge.maintenant() + Duree::secondes(60);
        // La file contient plus de places que la plus grande scène n'a de fichiers.
        let _ = self.equipe.proposer(Classe::Fond, limite, self.generation, tache);
    }

    /// À appeler à chaque image.
    pub fn avancer(&mut self) -> Avancement {
        for (_, r) in self.equipe.recevoir() {
            let rendu = match r {
                Resultat::Fini(r) => r,
                Resultat::Perime => continue,
                Resultat::Echec(e) => return self.echouer(format!("panique d'un chargement : {e}")),
            };
            let rendu = match rendu {
                Rendu::Tuile(t) => {
                    self.tuiles.push_back(t);
                    continue;
                }
                r => r,
            };
            let Some(d) = &mut self.demande else { continue };
            match rendu {
                Rendu::Tuile(_) => {}
                Rendu::Pret(f, Ok(p)) => {
                    d.prets.insert(f, Arc::new(p));
                    if d.prets.len() == d.attendus {
                        let (scene, gpu, atelier) =
                            (Arc::clone(&d.scene), Arc::clone(&d.gpu), Arc::clone(&d.atelier));
                        let prets = std::mem::take(&mut d.prets);
                        d.attendus = usize::MAX;
                        let (contenu, pile) = (self.contenu.clone(), self.pile);
                        self.proposer(move |_| {
                            let (tables, fautes) = contenus::tables(&contenu, &scene);
                            for f in fautes {
                                eprintln!("! {f}");
                            }
                            let archives = Archives { tables, pile };
                            Rendu::Scene(
                                atelier
                                    .charger(&gpu, &scene, &|f| prets.get(f).cloned(), &archives)
                                    .map_err(|e| e.to_string()),
                            )
                        });
                    }
                }
                Rendu::Pret(_, Err(e)) | Rendu::Scene(Err(e)) => return self.echouer(e),
                Rendu::Scene(Ok(s)) => {
                    self.demande = None;
                    return Avancement::Fini(Box::new(s));
                }
            }
        }
        match &self.demande {
            None => Avancement::Repos,
            // La copie finale compte pour un dixième.
            Some(d) if d.attendus == usize::MAX => Avancement::EnCours(0.9),
            Some(d) => Avancement::EnCours(0.9 * d.prets.len() as f32 / d.attendus.max(1) as f32),
        }
    }

    /// Lit et décode une tuile en arrière-plan. `false` : la file est pleine.
    pub fn demander(&self, d: DemandeTuile) -> bool {
        let contenu = self.contenu.clone();
        // Une seconde : au-delà, la caméra est ailleurs et une demande plus fraîche passe devant.
        let limite = self.horloge.maintenant() + Duree::secondes(1);
        let tache = move |_: &Jeton| {
            // Même une panique rend sa place : sinon la tuile resterait en route pour toujours.
            let lire = || contenus::tuile(&contenu, &d.archive, d.place, d.nature);
            let tuile = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(lire)) {
                Ok(Ok(t)) => Some(t),
                Ok(Err(e)) => {
                    eprintln!("! {e}");
                    None
                }
                Err(_) => None,
            };
            Rendu::Tuile(TuileLue {
                carte: d.carte,
                cle: d.cle,
                tuile,
            })
        };
        self.equipe
            .proposer(Classe::Echeance, limite, self.generation, tache)
            .is_some()
    }

    /// Tuiles arrivées, au plus `n` : les copier prend du temps à l'image.
    pub fn tuiles(&mut self, n: usize) -> impl Iterator<Item = TuileLue> + '_ {
        let n = n.min(self.tuiles.len());
        self.tuiles.drain(..n)
    }

    fn echouer(&mut self, e: String) -> Avancement {
        self.demande = None;
        Avancement::Echec(e)
    }

    /// Attend tous les fils. Rend ceux qui tournaient et les tâches jamais commencées.
    pub fn fermer(self) -> kerr_hote::equipe::Bilan {
        self.equipe.fermer()
    }
}
