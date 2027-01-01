//! Filmer le jeu pendant qu'on joue. La carte graphique dépose chaque image, un fil à part la donne à l'encodeur du système. Le fil du jeu ne
//! copie rien et n'attend personne : quand la suite ne suit pas, c'est une image du film qui manque, et le message de fin le dit.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use kerr_film::{Ecrivain, Format, POSSIBLE, Pose, SONS, place_libre};
use kerr_langue::{Langue, Texte, textes};
use kerr_rendu::film::{Camera, ImageDeFilm, taille};
use kerr_rendu::peripherique::Peripherique;

use kerr_son::{Consignes, Etat, Table};

use crate::mots::Panne;

const HAUTEUR: u32 = 1080;
const CADENCE: u32 = 60;
/// Bits par point et par image : au-delà, la différence ne se voit plus.
const FINESSE: f64 = 0.2;
/// Place à laisser sur le disque : pour commencer, puis pour continuer. Un Mac sans place ne s'arrête pas qu'au film.
const PLACE: u64 = 2 << 30;
const GARDE: u64 = 1 << 30;
/// Temps laissé à l'encodeur pour reprendre son souffle avant de sauter une image.
const PATIENCE: u32 = 200;

pub struct Tournage {
    /// Ce qu'on peut filmer avec la place libre [s], si elle est connue.
    pub possible: Option<f64>,
    camera: Camera,
    fil: JoinHandle<Result<String, Panne>>,
    derniere: Option<Duration>,
    /// L'encodeur est ouvert. Le premier d'une séance demande un dixième de seconde : le film commence après, sans trou.
    pret: Arc<AtomicBool>,
    manquees: Arc<AtomicU32>,
    /// Ce que l'oreille entend, image après image : le fil du film en refait le son.
    oreille: Sender<(Duration, Etat)>,
}

impl Tournage {
    /// `legende` : ce qu'un film doit dire de lui-même, écrit à côté.
    pub fn commencer(
        p: &Peripherique,
        ecran: &wgpu::Texture,
        dossier: &Path,
        legende: String,
        l: Langue,
    ) -> Result<Self, Panne> {
        let refus = |cause: Texte| Panne::avec_cause(textes::FILM_IMPOSSIBLE, cause);
        if !POSSIBLE {
            return Err(refus(textes::FILM_SYSTEME));
        }
        std::fs::create_dir_all(dossier).map_err(|e| Panne::fichier(textes::FILM_IMPOSSIBLE, &e))?;
        let libre = place_libre(dossier);
        if !assez(libre, PLACE) {
            return Err(refus(textes::FILM_PLACE));
        }
        let fichier = (1..)
            .map(|n| dossier.join(format!("film-{n:03}.mp4")))
            .find(|f| !f.exists())
            .ok_or_else(|| Panne::new(textes::FILM_IMPOSSIBLE, "aucun nom libre"))?;
        let taille = taille((ecran.width(), ecran.height()), HAUTEUR);
        let (vers, recu) = channel();
        let camera = Camera::new(p, ecran, taille, vers).map_err(|e| Panne {
            detail: e,
            ..refus(textes::FILM_FENETRE)
        })?;
        let points = f64::from(taille.0) * f64::from(taille.1);
        let format = Format {
            taille,
            cadence: CADENCE,
            debit: (points * f64::from(CADENCE) * FINESSE) as u32,
        };
        let manquees = Arc::new(AtomicU32::new(0));
        let compte = Arc::clone(&manquees);
        let (oreille, entendu) = channel();
        let pret = Arc::new(AtomicBool::new(false));
        let ouvert = Arc::clone(&pret);
        let fil = std::thread::Builder::new()
            .name("film".into())
            .spawn(move || {
                ecrire(
                    &fichier,
                    format,
                    (&recu, entendu),
                    (&ouvert, &compte),
                    &legende,
                    l,
                )
            })
            .map_err(|e| Panne::new(textes::FILM_IMPOSSIBLE, e))?;
        let par_seconde = f64::from(format.debit) / 8.0;
        Ok(Self {
            possible: libre.map(|n| n.saturating_sub(GARDE) as f64 / par_seconde),
            camera,
            fil,
            derniere: None,
            pret,
            manquees,
            oreille,
        })
    }

    /// Faux : la fenêtre a changé de taille, ou l'encodeur s'est arrêté. Le film s'arrête là.
    pub fn peut_continuer(&self, ecran: &wgpu::Texture) -> bool {
        self.camera.convient(ecran) && !self.fil.is_finished()
    }

    /// Faux : l'encodeur s'ouvre encore, aucune image n'est perdue.
    pub fn pret(&self) -> bool {
        self.pret.load(Ordering::Acquire)
    }

    /// `instant` : depuis la première image du film. `entendu` : ce que l'oreille a autour d'elle.
    pub fn prendre(&mut self, p: &Peripherique, ecran: &wgpu::Texture, instant: Duration, entendu: Etat) {
        // Le fil du film s'est arrêté : `peut_continuer` le dira à l'image suivante.
        let _ = self.oreille.send((instant, entendu));
        if !voulue(self.derniere, instant) {
            return;
        }
        if self.camera.prendre(p, ecran, instant) {
            self.derniere = Some(instant);
        } else {
            self.manquees.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Le fichier se termine sur son fil, avec les images déjà prises. Il rend ce qu'il faut dire.
    pub fn finir(self) -> JoinHandle<Result<String, Panne>> {
        self.fil
    }
}

/// Un système qui ne dit pas sa place n'empêche pas de filmer.
fn assez(libre: Option<u64>, seuil: u64) -> bool {
    libre.is_none_or(|n| n >= seuil)
}

/// Une image sur deux à 120 par seconde, toutes à 60 ou moins. Deux millisecondes de jeu : un écran n'est jamais parfaitement régulier.
fn voulue(derniere: Option<Duration>, instant: Duration) -> bool {
    let ecart = Duration::from_secs(1) / CADENCE - Duration::from_millis(2);
    derniere.is_none_or(|d| instant >= d + ecart)
}

/// La bande son d'un film, refaite par son fil à partir de ce que l'oreille avait autour d'elle. Elle ne dépend ni de la carte son ni du
/// volume du jeu, et ne comprend pas les sons d'interface : le film montre le monde, sans les textes.
struct Bande {
    entendu: Receiver<(Duration, Etat)>,
    consignes: Arc<Consignes>,
    table: Table,
    /// Échantillons par voix calculés depuis le début.
    faits: u64,
    /// Ce que l'encodeur n'a pas encore pris.
    attente: Vec<f32>,
}

/// Échantillons donnés d'un coup à l'encodeur, deux voix comprises.
const PAQUET: usize = 2 * 1024;

impl Bande {
    fn new(entendu: Receiver<(Duration, Etat)>) -> Self {
        let consignes = Arc::new(Consignes::default());
        Self {
            entendu,
            table: Table::new(Arc::clone(&consignes), SONS as f32),
            consignes,
            faits: 0,
            attente: Vec::new(),
        }
    }

    /// Calcule le son jusqu'à la dernière image montrée.
    fn avancer(&mut self) {
        while let Ok((instant, etat)) = self.entendu.try_recv() {
            self.jusqu_a(instant);
            self.consignes.donner(&etat);
        }
    }

    fn jusqu_a(&mut self, instant: Duration) {
        let but = (instant.as_secs_f64() * f64::from(SONS)) as u64;
        let n = but.saturating_sub(self.faits) as usize;
        let debut = self.attente.len();
        self.attente.resize(debut + 2 * n, 0.0);
        self.table.remplir(&mut self.attente[debut..], 2);
        self.faits += n as u64;
    }

    /// Donne à l'encodeur ce qu'il veut bien prendre. Le reste attend : un trou dans le son s'entend, une image manquée se voit à peine.
    fn ecrire(&mut self, e: &mut Ecrivain) -> Result<(), String> {
        let mut pris = 0;
        while self.attente.len() - pris >= PAQUET {
            if e.poser_son(&self.attente[pris..pris + PAQUET])? == Pose::Refusee {
                break;
            }
            pris += PAQUET;
        }
        self.attente.drain(..pris);
        Ok(())
    }

    fn finir(&mut self, e: &mut Ecrivain, duree: Duration) -> Result<(), String> {
        self.jusqu_a(duree);
        let mut essais = 0;
        while !self.attente.is_empty() && essais < 10 * PATIENCE {
            let n = self.attente.len().min(PAQUET);
            if e.poser_son(&self.attente[..n])? == Pose::Ecrite {
                self.attente.drain(..n);
            } else {
                essais += 1;
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        Ok(())
    }
}

fn ecrire(
    fichier: &Path,
    format: Format,
    (recu, entendu): (&Receiver<ImageDeFilm>, Receiver<(Duration, Etat)>),
    (pret, manquees): (&AtomicBool, &AtomicU32),
    legende: &str,
    l: Langue,
) -> Result<String, Panne> {
    let arret = |e: String| Panne::new(textes::FILM_ARRETE, e);
    let mut e = Ecrivain::ouvrir(fichier, format).map_err(arret)?;
    pret.store(true, Ordering::Release);
    let mut bande = Bande::new(entendu);
    let (mut images, mut fin, mut avant) = (0_u32, Duration::ZERO, Duration::ZERO);
    let (mut verifiee, mut plein) = (Duration::ZERO, false);
    for i in recu {
        if i.instant >= verifiee + Duration::from_secs(2) {
            verifiee = i.instant;
            plein = !assez(place_libre(fichier.parent().unwrap_or(fichier)), GARDE);
            if plein {
                break;
            }
        }
        bande.avancer();
        bande.ecrire(&mut e).map_err(arret)?;
        let pose = i.lire(|o| {
            for _ in 0..PATIENCE {
                match e.poser(o, i.pas, i.instant) {
                    Ok(Pose::Refusee) => {
                        // L'encodeur peut attendre du son avant de reprendre une image.
                        bande.ecrire(&mut e)?;
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    r => return r,
                }
            }
            Ok(Pose::Refusee)
        });
        match pose {
            Some(Ok(Pose::Ecrite)) => {
                images += 1;
                (avant, fin) = (fin, i.instant);
            }
            Some(Err(e)) => return Err(arret(e)),
            _ => {
                manquees.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
    if images == 0 {
        // Arrêté avant la première image : pas de fichier vide derrière soi.
        drop(e);
        let _ = std::fs::remove_file(fichier);
        return Ok(textes::FILM_TROP_COURT.dire(l).into());
    }
    // La dernière image dure autant que celle d'avant.
    let duree = fin + fin.saturating_sub(avant).min(Duration::from_millis(100));
    bande.avancer();
    bande.finir(&mut e, duree).map_err(arret)?;
    e.finir(duree)
        .map_err(|e| Panne::new(textes::FILM_NON_TERMINE, e))?;
    let manquees = manquees.load(Ordering::Relaxed);
    let (large, haut) = format.taille;
    let secondes = duree.as_secs_f64();
    let texte = format!(
        "{legende}images {images}\nmanquees {manquees}\nduree {secondes:.3}\ntaille {large}x{haut}\n"
    );
    std::fs::write(fichier.with_extension("txt"), texte)
        .map_err(|e| Panne::fichier(textes::FILM_NON_TERMINE, &e))?;
    let nom = fichier
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let mut dit = textes::FILM_ECRIT.avec(l, [&nom, &format_args!("{secondes:.0}")]);
    dit += &match manquees {
        0 => String::new(),
        1 => textes::UNE_MANQUEE.dire(l).into(),
        n => textes::DES_MANQUEES.avec(l, [&n]),
    };
    if plein {
        dit += textes::FILM_DISQUE.dire(l);
    }
    Ok(dit)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Le son dure autant que les images, quel que soit leur rythme, et se tait là où il n'y a pas d'air.
    #[test]
    fn la_bande_suit_les_images() {
        let (vers, entendu) = channel();
        let mut b = Bande::new(entendu);
        let air = |air| Etat {
            air,
            vitesse: 80.0,
            hauteur: 10.0,
            volume: 1.0,
            interface: 0.0,
        };
        let mut t = 0.0;
        for i in 0..240 {
            t += [0.008, 0.016, 0.033][i % 3];
            let e = air(if t < 2.0 { 1.0 } else { 0.0 });
            vers.send((Duration::from_secs_f64(t), e)).unwrap();
            if i % 7 == 0 {
                b.avancer();
            }
        }
        b.avancer();
        assert_eq!(b.faits, (t * f64::from(SONS)) as u64);
        assert_eq!(b.attente.len() as u64, 2 * b.faits);
        let force = |de: f64, a: f64| {
            let i = |t: f64| 2 * (t * f64::from(SONS)) as usize;
            b.attente[i(de)..i(a)].iter().fold(0.0_f32, |m, x| m.max(x.abs()))
        };
        assert!(force(1.0, 2.0) > 1e-3, "du vent");
        assert!(force(3.5, 4.0) < 1e-6, "du vide : {}", force(3.5, 4.0));
    }

    #[test]
    fn un_disque_presque_plein_arrete_le_film() {
        assert!(assez(Some(PLACE), PLACE) && !assez(Some(PLACE - 1), PLACE));
        assert!(assez(Some(GARDE), GARDE) && !assez(Some(0), GARDE) && assez(None, GARDE));
        // Ce qui permet de commencer permet toujours de continuer un peu.
        const { assert!(PLACE > GARDE) };
    }

    /// Images gardées par seconde, selon celles que montre l'écran, avec un écran qui tremble d'une milliseconde.
    #[test]
    fn soixante_images_au_plus_et_regulieres() {
        for (ecran, attendues) in [(120.0, 60), (60.0, 60), (40.0, 40), (30.0, 30), (24.0, 24)] {
            let (mut derniere, mut n) = (None, 0);
            for i in 0..(10.0 * ecran) as u32 {
                let tremble = 0.001 * f64::from(i * 7 % 3) - 0.001;
                let t = Duration::from_secs_f64((f64::from(i) / ecran + tremble).max(0.0));
                if voulue(derniere, t) {
                    (derniere, n) = (Some(t), n + 1);
                }
            }
            assert_eq!(n, 10 * attendues, "{ecran} images par seconde");
        }
    }
}
