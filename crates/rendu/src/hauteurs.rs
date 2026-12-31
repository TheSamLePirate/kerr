//! Hauteurs des sommets du sol, gardées d'une image à l'autre.
//!
//! Le sol ne bouge pas : chercher la tuile d'un sommet, la lire sur neuf points et y ajouter douze tailles de cratères ne se fait
//! qu'une fois. Une parcelle est refaite quand ce qu'elle lit change : une tuile qui arrive, se fond ou s'en va.

use std::collections::HashMap;

use kerr_contenu::tuiles::Cle;

use crate::moteur::{Lien, calcul_regle, disposition, groupe, module};
use crate::peripherique::Peripherique;
use crate::tables::octets;
use crate::terrain::{MAILLES, PARCELLES_MAX, Parcelle, cote_en_lieux, reste};
use crate::tuiles::{Fines, melanger};

/// Niveau, face, ligne et colonne.
type Numero = (u8, u8, u32, u32);

/// Sommets gardés par parcelle : tous à sa finesse, puis un sur deux au niveau plus large.
const SOMMETS: u32 = (MAILLES + 1) * (MAILLES + 1) + (MAILLES / 2 + 1) * (MAILLES / 2 + 1);
/// Parcelles gardées au départ. Une vue du sol en montre de cinq cents à trois mille : faire un tour sur soi-même retrouve les siennes.
const PLACES: u32 = 4096;
/// Et au plus, 86 Mio. WebGPU ne promet pas de tampon lu au-delà de 128 Mio : dépasser refuserait l'image.
const PLACES_MAX: u32 = 16_384;
const _: () =
    assert!(PLACES_MAX as u64 * SOMMETS as u64 * 4 <= 128 << 20 && PARCELLES_MAX as u32 <= PLACES_MAX);
/// Côté d'un groupe de calcul, dans `hauteurs.wgsl`.
const GROUPE: u32 = 64;
const TRAVAIL: usize = 12;

struct Place {
    rang: u32,
    /// Ce que ses hauteurs ont lu, et la révision de l'index où c'était encore vrai.
    lu: u64,
    revision: u64,
    vue: u64,
}

pub(crate) struct Hauteurs {
    programme: wgpu::ComputePipeline,
    d_travaux: wgpu::BindGroupLayout,
    travaux: wgpu::Buffer,
    pub tampon: wgpu::Buffer,
    groupe: wgpu::BindGroup,
    capacite: u32,
    places: HashMap<Numero, Place>,
    libres: Vec<u32>,
    /// Le corps dont ce sont les hauteurs, et s'il montre un sol inventé.
    sujet: Option<(u64, bool)>,
    image: u64,
    /// Parcelles à calculer dans cette image.
    a_faire: u32,
}

fn tampons(p: &Peripherique, places: u32) -> [wgpu::Buffer; 2] {
    let stockage = |octets: usize| p.tampon(&vec![0; octets], wgpu::BufferUsages::STORAGE);
    [
        stockage(places as usize * TRAVAIL * 4),
        stockage((places * SOMMETS) as usize * 4),
    ]
}

/// Tout ce que lisent les sommets d'une parcelle, en un nombre. Un sommet du bord lit la tuile voisine : elle compte aussi.
fn lecture(fines: &Fines, (niveau, face, ligne, colonne): Numero) -> u64 {
    let (premier, dernier) = fines.niveaux();
    let mut lu = 0;
    let mut avant = None;
    // Une tuile a seize fois plus de points par côté qu'une parcelle n'a de mailles : quatre niveaux d'écart, cinq pour le niveau large.
    for ecart in [4.0, 5.0] {
        let v = (f64::from(niveau) - ecart).clamp(premier, dernier) as u8;
        if avant.replace(v) == Some(v) {
            continue;
        }
        let tuiles = |rang: u32| {
            let place = |x: u32| ((u64::from(x) << v) >> niveau).min((1 << v) - 1) as u16;
            place(rang)..=place(rang + 1)
        };
        for l in tuiles(ligne) {
            for c in tuiles(colonne) {
                let cle = Cle {
                    niveau: v,
                    face,
                    ligne: l,
                    colonne: c,
                };
                lu = melanger(lu, fines.lecture(cle));
            }
        }
    }
    lu
}

impl Hauteurs {
    pub fn new(p: &Peripherique, d_corps: &wgpu::BindGroupLayout, commun: &[&str]) -> Self {
        let d_travaux = disposition(
            p,
            "hauteurs",
            wgpu::ShaderStages::COMPUTE,
            &[Lien::Stockage, Lien::Calcule],
        );
        let sources: Vec<&str> = commun
            .iter()
            .copied()
            .chain([include_str!("shaders/hauteurs.wgsl")])
            .collect();
        let m = module(p, "hauteurs", &sources);
        let [travaux, tampon] = tampons(p, PLACES);
        Self {
            programme: calcul_regle(p, &m, "calculer", &[Some(&d_travaux), Some(d_corps)], &[]),
            groupe: groupe(
                p,
                &d_travaux,
                &[travaux.as_entire_binding(), tampon.as_entire_binding()],
            ),
            d_travaux,
            travaux,
            tampon,
            capacite: PLACES,
            places: HashMap::new(),
            libres: (0..PLACES).rev().collect(),
            sujet: None,
            image: 0,
            a_faire: 0,
        }
    }

    fn oublier(&mut self) {
        self.places.clear();
        self.libres = (0..self.capacite).rev().collect();
    }

    /// Donne une place à chaque parcelle, et envoie la liste de celles à calculer. Vrai si le tampon a changé.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        parcelles: &[Parcelle],
        fines: Option<&Fines>,
        sujet: (u64, bool),
        rangs: &mut Vec<u32>,
    ) -> bool {
        self.image += 1;
        rangs.clear();
        let voulue = parcelles.len() as u32;
        // De la marge : à ras bord, chaque pas chasserait ce qui resservira au suivant.
        let agrandir = voulue > self.capacite / 2 && self.capacite < PLACES_MAX;
        if agrandir {
            self.capacite = (voulue * 2).next_power_of_two().min(PLACES_MAX);
            let [travaux, tampon] = tampons(p, self.capacite);
            self.groupe = groupe(
                p,
                &self.d_travaux,
                &[travaux.as_entire_binding(), tampon.as_entire_binding()],
            );
            (self.travaux, self.tampon) = (travaux, tampon);
        }
        if self.sujet != Some(sujet) || agrandir {
            self.sujet = Some(sujet);
            self.oublier();
        }
        let revision = fines.map_or(0, |f| f.revision);
        for q in parcelles {
            if let Some(place) = self.places.get_mut(&q.numero()) {
                place.vue = self.image;
            }
        }
        let mut travaux = Vec::new();
        for q in parcelles {
            let numero = q.numero();
            let connue = self.places.get(&numero).map(|q| (q.rang, q.lu, q.revision));
            if let Some((rang, _, r)) = connue
                && r == revision
            {
                rangs.push(rang);
                continue;
            }
            let lu = fines.map_or(0, |f| lecture(f, numero));
            let rang = match connue {
                Some((rang, _, _)) => rang,
                None => self.place_libre(),
            };
            rangs.push(rang);
            if connue.is_none_or(|(_, avant, _)| avant != lu) {
                travaux.extend(q.travail(rang));
            }
            let vue = self.image;
            self.places.insert(
                numero,
                Place {
                    rang,
                    lu,
                    revision,
                    vue,
                },
            );
        }
        self.a_faire = (travaux.len() / TRAVAIL) as u32;
        if self.a_faire > 0 {
            p.queue.write_buffer(&self.travaux, 0, &octets(&travaux));
        }
        agrandir
    }

    /// Une place vide, ou celles des parcelles perdues de vue depuis le plus longtemps. Il y en a toujours : une image a moins de parcelles que
    /// la mémoire n'a de places.
    fn place_libre(&mut self) -> u32 {
        if self.libres.is_empty() {
            let mut vieilles: Vec<(u64, Numero)> = self
                .places
                .iter()
                .filter(|(_, q)| q.vue < self.image)
                .map(|(n, q)| (q.vue, *n))
                .collect();
            vieilles.sort_unstable();
            vieilles.truncate((self.capacite / 8) as usize);
            for (_, n) in vieilles {
                if let Some(q) = self.places.remove(&n) {
                    self.libres.push(q.rang);
                }
            }
        }
        self.libres.pop().unwrap_or(0)
    }

    pub fn octets(&self) -> u64 {
        self.travaux.size() + self.tampon.size()
    }

    pub fn a_faire(&self) -> bool {
        self.a_faire > 0
    }

    pub fn calculer(
        &self,
        e: &mut wgpu::CommandEncoder,
        corps: &wgpu::BindGroup,
        marque: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let mut r = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("hauteurs du sol"),
            timestamp_writes: marque,
        });
        r.set_pipeline(&self.programme);
        r.set_bind_group(0, &self.groupe, &[]);
        r.set_bind_group(1, corps, &[]);
        r.dispatch_workgroups(SOMMETS.div_ceil(GROUPE), self.a_faire, 1);
    }
}

impl Parcelle {
    fn numero(&self) -> Numero {
        (self.niveau, self.face, self.ligne, self.colonne)
    }

    /// Ce que `hauteurs.wgsl` doit en savoir.
    fn travail(&self, rang: u32) -> [f64; TRAVAIL] {
        let pas = 2.0 / f64::from(1u32 << self.niveau);
        let coin = |x: u32| (u64::from(x) << 16 >> self.niveau) as f64;
        [
            self.face.into(),
            rang.into(),
            core::f64::consts::FRAC_PI_2 / f64::from(MAILLES << self.niveau),
            cote_en_lieux(self.niveau),
            coin(self.colonne),
            coin(self.ligne),
            reste(self.colonne, self.niveau),
            reste(self.ligne, self.niveau),
            f64::from(self.colonne) * pas - 1.0,
            f64::from(self.ligne) * pas - 1.0,
            pas,
            0.0,
        ]
    }
}
