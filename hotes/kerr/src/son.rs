//! La sortie audio. Un fil ouvre la carte son et la rouvre quand elle change ; le jeu n'attend jamais. Sans carte son, il est muet, et c'est tout.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};
use kerr_jeu::partie::Oreille;
use kerr_mesures::repere::Vec3;
use kerr_son::{Consignes, Etat, Signal, Table};

/// Fichier du volume choisi, à côté des sauvegardes.
pub const FICHIER: &str = "son.txt";
/// Volumes proposés, en centièmes, dans l'ordre où l'accueil les fait défiler.
pub const VOLUMES: [u8; 4] = [60, 100, 0, 30];
/// Entre deux essais, quand aucune carte son ne répond.
const PATIENCE: Duration = Duration::from_secs(3);
/// Cadres calculés d'un coup. Une carte qui en demande plus les reçoit en plusieurs fois.
const CADRES: usize = 512;

pub struct Son {
    /// Centièmes.
    pub volume: u8,
    consignes: Arc<Consignes>,
    /// Le fil du son s'arrête quand ce bout disparaît. Rien : un test, muet.
    fil: Option<Sender<()>>,
    place: Option<Vec3>,
}

impl Son {
    /// `muet` : aucune carte son ne s'ouvre, quoi qu'il arrive.
    pub fn new(volume: u8, muet: bool) -> Self {
        let consignes = Arc::new(Consignes::default());
        let fil = (!muet).then(|| {
            let (vers, recu) = channel();
            let c = Arc::clone(&consignes);
            // Sans fil, le jeu reste muet : ce n'est pas une raison de ne pas jouer.
            let _ = std::thread::Builder::new()
                .name("son".into())
                .spawn(move || tenir_la_carte(&c, &recu));
            vers
        });
        Self {
            volume: volume.min(100),
            consignes,
            fil,
            place: None,
        }
    }

    pub fn changer_de_volume(&mut self) {
        let i = VOLUMES.iter().position(|v| *v == self.volume);
        self.volume = VOLUMES[i.map_or(0, |i| (i + 1) % VOLUMES.len())];
    }

    pub fn signaler(&self, s: Signal) {
        self.consignes.signaler(s);
    }

    /// Ce que l'oreille a autour d'elle à cette image, tel qu'un film l'écoute : à plein volume, et même si le jeu est muet. `ecoute` : la fenêtre est devant. `saut` : la caméra vient d'être posée ailleurs.
    pub fn suivre(&mut self, o: &Oreille, dt: f64, ecoute: bool, saut: bool) -> Etat {
        let avant = self.place.replace(o.place);
        let vitesse = match avant {
            Some(a) if !saut && dt > 1e-4 => (o.place - a).norme() / dt,
            _ => 0.0,
        };
        // L'oreille compte en rapports : à mi-course, la moitié de la force perçue, pas de la pression.
        let v = f32::from(self.volume) / 100.0;
        let volume = if ecoute { v * v } else { 0.0 };
        let etat = Etat {
            air: o.air as f32,
            vitesse: vitesse as f32,
            hauteur: o.hauteur as f32,
            volume,
            interface: volume,
        };
        if !self.muet() {
            self.consignes.donner(&etat);
        }
        Etat {
            volume: 1.0,
            interface: 0.0,
            ..etat
        }
    }

    /// La fenêtre passe derrière : plus d'image, donc plus de consigne, mais le son doit se taire.
    pub fn taire(&mut self) {
        self.place = None;
        self.consignes.donner(&Etat::default());
    }

    pub fn lire(texte: &str) -> Option<u8> {
        texte.trim().parse().ok().filter(|v| *v <= 100)
    }

    fn muet(&self) -> bool {
        self.fil.is_none()
    }
}

/// Garde une carte son ouverte jusqu'à la fin du jeu.
fn tenir_la_carte(c: &Arc<Consignes>, fin: &Receiver<()>) {
    loop {
        let rompu = Arc::new(AtomicBool::new(false));
        let flux = ouvrir(c, &rompu);
        if let Err(e) = &flux {
            eprintln!("son : {e}");
        }
        let ouverte = flux.is_ok();
        loop {
            match fin.recv_timeout(PATIENCE) {
                Err(RecvTimeoutError::Timeout) if ouverte && !rompu.load(Ordering::Acquire) => {}
                Err(RecvTimeoutError::Timeout) => break,
                _ => return,
            }
        }
    }
}

fn ouvrir(c: &Arc<Consignes>, rompu: &Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let carte = cpal::default_host()
        .default_output_device()
        .ok_or("aucune sortie audio")?;
    let r = carte.default_output_config().map_err(|e| e.to_string())?;
    let flux = match r.sample_format() {
        SampleFormat::F32 => construire::<f32>(&carte, r.into(), c, rompu),
        SampleFormat::I16 => construire::<i16>(&carte, r.into(), c, rompu),
        SampleFormat::I32 => construire::<i32>(&carte, r.into(), c, rompu),
        autre => return Err(format!("format d'échantillons non prévu : {autre}")),
    }
    .map_err(|e| e.to_string())?;
    flux.play().map_err(|e| e.to_string())?;
    println!(
        "son          {} Hz, {} voix, {}",
        r.sample_rate(),
        r.channels(),
        r.sample_format()
    );
    Ok(flux)
}

fn construire<T: SizedSample + FromSample<f32>>(
    carte: &cpal::Device,
    r: cpal::StreamConfig,
    c: &Arc<Consignes>,
    rompu: &Arc<AtomicBool>,
) -> Result<cpal::Stream, cpal::Error> {
    let voix = usize::from(r.channels).max(1);
    let mut table = Table::new(Arc::clone(c), r.sample_rate as f32);
    // Réservé ici : le rappel de la carte ne demande jamais de mémoire.
    let mut bloc = vec![0.0_f32; CADRES * voix];
    let rompu = Arc::clone(rompu);
    carte.build_output_stream(
        r,
        move |sortie: &mut [T], _: &cpal::OutputCallbackInfo| {
            for s in sortie.chunks_mut(CADRES * voix) {
                let b = &mut bloc[..s.len()];
                table.remplir(b, voix);
                for (vers, x) in s.iter_mut().zip(b) {
                    *vers = T::from_sample(*x);
                }
            }
        },
        move |e: cpal::Error| {
            // Un casque branché ou un trou d'un instant ne demandent rien. Le reste : rouvrir.
            if !matches!(
                e.kind(),
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
            ) {
                rompu.store(true, Ordering::Release);
            }
        },
        None,
    )
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_test_n_ouvre_pas_la_carte_son() {
        assert!(Son::new(60, true).muet());
    }

    #[test]
    fn les_volumes_defilent_et_se_relisent() {
        let mut s = Son::new(60, true);
        let mut vus = Vec::new();
        for _ in VOLUMES {
            assert_eq!(Son::lire(&format!("{}\n", s.volume)), Some(s.volume));
            vus.push(s.volume);
            s.changer_de_volume();
        }
        assert_eq!((vus.as_slice(), s.volume), (VOLUMES.as_slice(), 60));
        // Un volume écrit à la main reprend la suite au début.
        s.volume = 42;
        s.changer_de_volume();
        assert_eq!(s.volume, 60);
        for t in ["", "x", "101", "-1", "6e1"] {
            assert_eq!(Son::lire(t), None, "{t}");
        }
    }
}
