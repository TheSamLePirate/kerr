//! Mesures d'image : intervalle entre présentations, travail du processeur et du GPU, délai entre le geste et l'image.

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use kerr_hote::horloge::Horloge;
use kerr_langue::{Langue, Texte, textes};
use kerr_mesures::temps::{Duree, Instant, Monotone};
use kerr_rendu::moteur::{Durees, ETAPES};
use kerr_rendu::peripherique::Peripherique;
use kerr_services::trace::Traces;

/// Les étapes du moteur, telles que l'écran les nomme. Les relevés gardent leurs noms d'origine.
const ETAPES_DITES: [Texte; ETAPES.len()] = [
    textes::ETAPE_CORPS,
    textes::ETAPE_CIEL,
    textes::ETAPE_HALO,
    textes::ETAPE_SORTIE,
];

/// Images gardées au plus : dix minutes à 120 par seconde.
const MAX: usize = 72_000;

#[derive(Clone, Copy, Debug)]
pub struct Image {
    /// D'une présentation à la suivante.
    pub periode: Duree,
    /// Attente d'une image libre de l'écran.
    pub attente: Duree,
    /// Travail du processeur, hors attente de l'écran et de la carte.
    pub processeur: Duree,
    /// Dans ce travail, préparer les commandes de la carte.
    pub dessin: Duree,
    /// Après lui, remettre l'image. Une carte en retard s'attend ici.
    pub envoi: Duree,
    pub gpu: Option<Durees>,
}

pub struct Mesures {
    images: Vec<Image>,
    /// Première image du bilan en cours.
    debut: usize,
    /// Noms des phases closes et leur dernière image.
    phases: Vec<(String, usize)>,
    traces: Traces<u64>,
    geste: u64,
    envoi: Sender<(wgpu::SubmissionIndex, u64)>,
    finies: Receiver<(u64, Instant<Monotone>)>,
    guetteur: Option<std::thread::JoinHandle<()>>,
}

impl Mesures {
    /// Un fil attend la fin de chaque image sur le GPU : la demander depuis la fenêtre la daterait trop tard.
    pub fn new(p: Arc<Peripherique>, horloge: Horloge) -> Self {
        let (envoi, demandes) = channel::<(wgpu::SubmissionIndex, u64)>();
        let (rendu, finies) = channel();
        let guetteur = std::thread::Builder::new()
            .name("kerr-guetteur".into())
            .spawn(move || {
                for (index, image) in demandes {
                    let attente = wgpu::PollType::Wait {
                        submission_index: Some(index),
                        timeout: Some(Duration::from_secs(2)),
                    };
                    if p.device.poll(attente).is_ok() && rendu.send((image, horloge.maintenant())).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Self {
            images: Vec::new(),
            debut: 0,
            phases: Vec::new(),
            traces: Traces::new(4096),
            geste: 0,
            envoi,
            finies,
            guetteur,
        }
    }

    /// Un geste vient d'arriver.
    pub fn geste(&mut self, t: Instant<Monotone>) {
        self.geste += 1;
        self.traces.recevoir(self.geste, t);
    }

    /// L'image `n` contient tous les gestes reçus.
    pub fn engager(&mut self, n: u64, t: Instant<Monotone>) {
        if self.geste > 0 {
            self.traces.engager(&self.geste, n, t);
        }
    }

    pub fn presentee(&mut self, n: u64, index: Option<wgpu::SubmissionIndex>, image: Image) {
        if let Some(i) = index {
            let _ = self.envoi.send((i, n));
        }
        for (n, t) in self.finies.try_iter() {
            self.traces.presenter(n, t);
        }
        if self.images.len() < MAX {
            self.images.push(image);
        }
    }

    /// Clôt une phase : son compte rendu, puis un nouveau départ. Le relevé garde ses images.
    pub fn clore(&mut self, nom: &str) -> String {
        let t = format!("[{nom}]\n{}", self.rapport());
        self.phases.push((nom.to_owned(), self.images.len()));
        self.debut = self.images.len();
        self.traces = Traces::new(4096);
        t
    }

    pub fn oublier(&mut self) {
        self.images.truncate(self.debut);
        self.traces = Traces::new(4096);
    }

    /// Lignes affichées à l'écran, sur les deux dernières secondes environ.
    pub fn lignes(&self, l: Langue) -> Vec<String> {
        let r = Resume::de(&self.images[self.images.len().saturating_sub(120)..]);
        let n = |v: f64, d: usize| kerr_langue::nombre(l, v, d);
        let mut t = vec![
            textes::IMAGES_PAR_SECONDE.avec(l, [&n(r.cadence(), 0)]),
            textes::PERIODE.avec(l, [&n(ms(r.mediane), 1), &n(ms(r.pire), 1)]),
            textes::PROCESSEUR.avec(l, [&n(ms(r.processeur), 1)]),
        ];
        if let Some(g) = r.gpu {
            let somme = g.iter().map(Duration::as_secs_f64).sum::<f64>();
            t.push(textes::GPU.avec(l, [&n(somme * 1000.0, 1)]));
            for (e, d) in ETAPES_DITES.iter().zip(g) {
                t.push(format!("{} {}", e.dire(l), n(d.as_secs_f64() * 1000.0, 2)));
            }
        }
        if let Some(x) = self.traces.latences() {
            t.push(textes::GESTE_A_IMAGE.avec(l, [&n(ms(x.mediane), 0)]));
        }
        t
    }

    pub fn rapport(&self) -> String {
        let r = Resume::de(&self.images[self.debut..]);
        if r.nombre == 0 {
            return "aucune image montrée\n".into();
        }
        let mut t = format!(
            "{} images, {:.1} par seconde\npériode : médiane {:.2} ms, p95 {:.2}, p99 {:.2}, pire {:.2}\n",
            r.nombre,
            r.cadence(),
            ms(r.mediane),
            ms(r.p95),
            ms(r.p99),
            ms(r.pire)
        );
        let _ = writeln!(
            t,
            "images manquées à 60 par seconde : {} ({:.2} %)",
            r.manquees,
            r.part_manquee()
        );
        let _ = writeln!(
            t,
            "processeur, médiane : {:.2} ms, attente de l'écran, médiane : {:.2} ms",
            ms(r.processeur),
            ms(r.attente)
        );
        if let Some(g) = r.gpu {
            let _ = writeln!(
                t,
                "GPU, somme des médianes : {:.2} ms",
                g.iter().sum::<Duration>().as_secs_f64() * 1000.0
            );
            for (n, d) in ETAPES.iter().zip(g) {
                let _ = writeln!(t, "GPU {n}, médiane : {:.2} ms", d.as_secs_f64() * 1000.0);
            }
        }
        if let Some(x) = self.traces.latences() {
            let _ = writeln!(
                t,
                "geste à fin de l'image sur le GPU : médiane {:.1} ms, p95 {:.1}, {} gestes",
                ms(x.mediane),
                ms(x.p95),
                x.nombre
            );
        }
        t
    }

    pub fn tsv(&self) -> String {
        let mut t = format!(
            "phase\tperiode_ms\tattente_ms\tprocesseur_ms\t{}\tdessin_ms\tenvoi_ms\n",
            ETAPES.map(|e| format!("{e}_ms")).join("\t")
        );
        for (n, i) in self.images.iter().enumerate() {
            let phase = self.phases.iter().find(|p| n < p.1).map_or("", |p| &p.0);
            let _ = write!(
                t,
                "{phase}\t{:.3}\t{:.3}\t{:.3}",
                ms(i.periode),
                ms(i.attente),
                ms(i.processeur)
            );
            for k in 0..ETAPES.len() {
                match i.gpu {
                    Some(g) => {
                        let _ = write!(t, "\t{:.3}", g[k].as_secs_f64() * 1000.0);
                    }
                    None => t.push('\t'),
                }
            }
            let _ = writeln!(t, "\t{:.3}\t{:.3}", ms(i.dessin), ms(i.envoi));
        }
        t
    }

    pub fn fermer(self) {
        drop(self.envoi);
        if let Some(g) = self.guetteur {
            let _ = g.join();
        }
    }
}

fn ms(d: Duree) -> f64 {
    d.en_secondes() * 1000.0
}

struct Resume {
    nombre: usize,
    total: Duree,
    mediane: Duree,
    p95: Duree,
    p99: Duree,
    pire: Duree,
    processeur: Duree,
    attente: Duree,
    gpu: Option<Durees>,
    manquees: usize,
}

impl Resume {
    fn de(images: &[Image]) -> Self {
        let trie = |f: fn(&Image) -> Duree| {
            let mut v: Vec<Duree> = images.iter().map(f).collect();
            v.sort();
            v
        };
        let rang = |v: &[Duree], q: f64| {
            let i = ((v.len() as f64 * q) as usize).min(v.len().saturating_sub(1));
            v.get(i).copied().unwrap_or(Duree::ZERO)
        };
        let (periodes, cpu) = (trie(|i| i.periode), trie(|i| i.processeur));
        let mut etapes: Vec<Durees> = images.iter().filter_map(|i| i.gpu).collect();
        let milieu = etapes.len() / 2;
        let gpu = (!etapes.is_empty()).then(|| {
            std::array::from_fn(|k| {
                etapes.sort_by_key(|e| e[k]);
                etapes[milieu][k]
            })
        });
        // Une image est manquée quand l'intervalle dépasse d'un quart ce qu'il faudrait à 60 par seconde.
        let seuil = Duree::fraction(125, 6000).unwrap_or(Duree::ZERO);
        Self {
            nombre: images.len(),
            total: periodes.iter().fold(Duree::ZERO, |s, d| s + *d),
            mediane: rang(&periodes, 0.5),
            p95: rang(&periodes, 0.95),
            p99: rang(&periodes, 0.99),
            pire: rang(&periodes, 1.0),
            processeur: rang(&cpu, 0.5),
            attente: rang(&trie(|i| i.attente), 0.5),
            gpu,
            manquees: periodes.iter().filter(|p| **p > seuil).count(),
        }
    }
    fn cadence(&self) -> f64 {
        let t = self.total.en_secondes();
        if t > 0.0 { self.nombre as f64 / t } else { 0.0 }
    }
    fn part_manquee(&self) -> f64 {
        100.0 * self.manquees as f64 / self.nombre.max(1) as f64
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn resume_des_images() {
        let image = |ms: i64| Image {
            periode: Duree::fraction(ms, 1000).unwrap(),
            attente: Duree::ZERO,
            processeur: Duree::fraction(2, 1000).unwrap(),
            dessin: Duree::ZERO,
            envoi: Duree::ZERO,
            gpu: Some([Duration::from_millis(ms as u64); 4]),
        };
        let mut v = vec![image(16); 98];
        v.extend([image(33), image(50)]);
        let r = Resume::de(&v);
        assert_eq!((r.nombre, r.manquees), (100, 2));
        assert!((ms(r.mediane) - 16.0).abs() < 1e-3 && (ms(r.pire) - 50.0).abs() < 1e-3);
        assert!((r.cadence() - 100.0 / 1.651).abs() < 1e-3);
        assert_eq!(r.gpu.unwrap()[0], Duration::from_millis(16));
        // Sans image, aucun nombre inventé.
        let vide = Resume::de(&[]);
        assert_eq!((vide.cadence(), vide.manquees, vide.gpu), (0.0, 0, None));
    }
}
