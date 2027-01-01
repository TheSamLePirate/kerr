//! Ombre des nuages et des montagnes dans l'air : une carte vue depuis l'astre, en trois étendues autour de la caméra. `shaders/ombrage.wgsl`.
//!
//! Même démarche que les cartes d'ombre des jeux récents (Hillaire, « Beer shadow map »), relue par le volume d'air. Elle se calcule par
//! bandes dans un double, puis remplace la précédente. Après une coupe, d'un seul coup.

use kerr_mesures::math::cos;
use kerr_mesures::repere::Vec3;

use crate::moteur::{
    Lien, Vue, calcul_lie, disposition, disposition_depuis, groupe, groupe_depuis, image, module,
};
use crate::peripherique::Peripherique;
use crate::pres::Etendue;
use crate::tables::octets;

const COTE: u32 = 512;
const NIVEAUX: u32 = 6;
/// Demi-côtés [m] : cases de 62, 180 et 780 mètres.
const DEMIS: [f64; ETENDUES] = [16.0e3, 46.0e3, 200.0e3];
const ETENDUES: usize = 3;
/// Nombres de la boîte.
const NOMBRES: usize = 24;
/// Celui qui suit l'altitude d'image en image, sans attendre la carte suivante.
const PART_DU_RELIEF: usize = 21;
/// Images que prend chaque étendue.
const BANDES: u32 = 16;

/// Altitudes [m] entre lesquelles l'ombre des montagnes dans l'air s'efface. Coupée net à 60 km, elle y pesait encore un septième de la lumière
/// des ombres.
const RELIEF_VISIBLE: [f64; 2] = [60.0e3, 200.0e3];
/// Altitude [m] où la carte commence à la calculer : elle est prête avant de se voir, même en tombant vite.
const RELIEF_CALCULE: f64 = 300.0e3;
/// Sans nuage alentour, un plan à mi-hauteur des montagnes.
const CIEL_VIDE: Etendue = Etendue {
    bas: 1_500.0,
    sommet: 0.0,
    version: 0,
};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Repere {
    haut: Vec3,
    astre: Vec3,
    rayon: f64,
    nuages: Etendue,
    /// Les nuages, puis le relief, font de l'ombre dans l'air.
    ciel: bool,
    relief: bool,
}
impl Repere {
    fn vaut(&self, autre: &Self) -> bool {
        (self.haut - autre.haut).norme() * self.rayon < 0.06 * DEMIS[0]
            && self.astre.scalaire(autre.astre) > cos(0.002)
            && self.nuages == autre.nuages
            && (self.ciel, self.relief) == (autre.ciel, autre.relief)
    }

    fn nombres(&self, pret: bool, rangee: u32, etendue: usize) -> [f64; NOMBRES] {
        let h = self.haut;
        let est = Vec3::new(-h.y, h.x, 0.0)
            .unitaire()
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let nord = h.vectoriel(est);
        let s = self.astre;
        [
            est.x,
            est.y,
            est.z,
            DEMIS[0] / self.rayon,
            nord.x,
            nord.y,
            nord.z,
            DEMIS[1] / self.rayon,
            h.x,
            h.y,
            h.z,
            self.nuages.bas,
            s.x,
            s.y,
            s.z,
            f64::from(u8::from(pret)),
            self.nuages.sommet,
            f64::from(rangee),
            etendue as f64,
            f64::from(u8::from(self.relief) + 2 * u8::from(self.ciel)),
            DEMIS[2] / self.rayon,
            0.0,
            0.0,
            0.0,
        ]
    }
}

/// Part de l'ombre des montagnes dans l'air à cette altitude [m].
fn part_du_relief(altitude: f64) -> f64 {
    let [bas, haut] = RELIEF_VISIBLE;
    ((haut - altitude) / (haut - bas)).clamp(0.0, 1.0)
}

/// Travail de cette image : exemplaire à écrire, étendue, rangées, et vrai si l'étendue s'achève.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Travail {
    double: usize,
    etendue: usize,
    premiere: u32,
    rangees: u32,
    finit: bool,
    relief: bool,
}

/// Où en est la carte : le double qui se lit, son repère, puis celui qui se calcule et sa prochaine bande.
#[derive(Clone, Copy, Debug, Default)]
struct Suivi {
    avant: usize,
    fait: Option<Repere>,
    en_cours: Option<(Repere, u32)>,
}
impl Suivi {
    /// Bandes de cette image, avec le repère qu'elles suivent. La dernière met la carte neuve en place : elle se calcule avant d'être lue.
    fn prevoir(&mut self, voulu: Option<Repere>, coupe: bool) -> Vec<(Travail, Repere)> {
        let Some(v) = voulu else {
            (self.fait, self.en_cours) = (None, None);
            return Vec::new();
        };
        if coupe || self.fait.is_none() {
            (self.fait, self.en_cours) = (Some(v), None);
            return (0..DEMIS.len())
                .map(|etendue| {
                    let t = Travail {
                        double: self.avant,
                        etendue,
                        premiere: 0,
                        rangees: COTE,
                        finit: true,
                        relief: v.relief,
                    };
                    (t, v)
                })
                .collect();
        }
        if self.en_cours.is_none() && !self.fait.is_some_and(|f| f.vaut(&v)) {
            self.en_cours = Some((v, 0));
        }
        let Some((r, bande)) = self.en_cours else {
            return Vec::new();
        };
        let (etendue, rang) = ((bande / BANDES) as usize, bande % BANDES);
        let travail = Travail {
            double: 1 - self.avant,
            etendue,
            premiere: rang * COTE / BANDES,
            rangees: COTE / BANDES,
            finit: rang + 1 == BANDES,
            relief: r.relief,
        };
        self.en_cours = Some((r, bande + 1));
        if bande + 1 == BANDES * DEMIS.len() as u32 {
            (self.avant, self.fait, self.en_cours) = (1 - self.avant, Some(r), None);
        }
        vec![(travail, r)]
    }
}

struct Carte {
    vues: [wgpu::TextureView; ETENDUES],
    ecrire: [wgpu::BindGroup; ETENDUES],
    reduire: [Vec<wgpu::BindGroup>; ETENDUES],
}

pub(crate) struct Ombrage {
    doubles: [Carte; 2],
    /// Boîte lue par l'image, puis celle du calcul, une par étendue : après une coupe, toutes partent ensemble.
    pub boite: wgpu::Buffer,
    calcul: [wgpu::Buffer; ETENDUES],
    /// Des volumes proches, puis de la forme calculée sur place.
    cuire: wgpu::ComputePipeline,
    au_large: wgpu::ComputePipeline,
    cretes: wgpu::ComputePipeline,
    reduire: wgpu::ComputePipeline,
    suivi: Suivi,
}

impl Ombrage {
    pub fn new(
        p: &Peripherique,
        terre: &str,
        d_terre: &wgpu::BindGroupLayout,
        [d_lueur, d_pres]: [&wgpu::BindGroupLayout; 2],
    ) -> Self {
        let etapes = wgpu::ShaderStages::COMPUTE;
        let d_ecrire = disposition_depuis(p, "ombrage", etapes, 8, &[Lien::EcritureFine, Lien::Uniforme]);
        let d_reduire = disposition(p, "ombrage reduit", etapes, &[Lien::EcritureFine, Lien::Volume]);
        let calcul = [(); ETENDUES].map(|()| p.tampon(&[0; 4 * NOMBRES], wgpu::BufferUsages::UNIFORM));
        let doubles = [(); 2].map(|()| {
            let textures = [(); ETENDUES].map(|()| {
                p.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("ombrage"),
                    size: wgpu::Extent3d {
                        width: COTE,
                        height: COTE,
                        // Les nuages, puis le relief.
                        depth_or_array_layers: 2,
                    },
                    mip_level_count: NIVEAUX,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            });
            let niveaux = textures.each_ref().map(|t| {
                (0..NIVEAUX)
                    .map(|n| {
                        t.create_view(&wgpu::TextureViewDescriptor {
                            base_mip_level: n,
                            mip_level_count: Some(1),
                            ..Default::default()
                        })
                    })
                    .collect::<Vec<_>>()
            });
            Carte {
                vues: textures
                    .each_ref()
                    .map(|t| t.create_view(&wgpu::TextureViewDescriptor::default())),
                ecrire: std::array::from_fn(|i| {
                    let liens = [image(&niveaux[i][0]), calcul[i].as_entire_binding()];
                    groupe_depuis(p, &d_ecrire, 8, &liens)
                }),
                reduire: niveaux.each_ref().map(|v| {
                    v.windows(2)
                        .map(|v| groupe(p, &d_reduire, &[image(&v[1]), image(&v[0])]))
                        .collect()
                }),
            }
        });
        let m = module(p, "ombrage", &[terre, include_str!("shaders/ombrage.wgsl")]);
        let r = module(p, "ombrage reduit", &[include_str!("shaders/reduire_carte.wgsl")]);
        let liens = [Some(&d_ecrire), Some(d_terre), Some(d_lueur), Some(d_pres)];
        Self {
            cuire: calcul_lie(p, &m, "cuire_ombrage", &liens),
            au_large: calcul_lie(p, &m, "cuire_au_large", &liens),
            cretes: calcul_lie(p, &m, "cuire_cretes", &liens),
            reduire: calcul_lie(p, &r, "reduire", &[Some(&d_reduire)]),
            boite: p.tampon(&[0; 4 * NOMBRES], wgpu::BufferUsages::UNIFORM),
            calcul,
            doubles,
            suivi: Suivi::default(),
        }
    }

    /// Mémoire graphique [octets].
    pub fn octets() -> u64 {
        let cartes = 2 * ETENDUES as u64;
        let relief = cartes * 8 * u64::from(COTE).pow(2);
        relief + cartes * (0..NIVEAUX).map(|n| 8 * u64::from(COTE >> n).pow(2)).sum::<u64>()
    }

    /// Les étendues de chaque double, pour qui les lit.
    pub fn vues(&self) -> [[&wgpu::TextureView; ETENDUES]; 2] {
        self.doubles.each_ref().map(|d| d.vues.each_ref())
    }
    /// Double qui se lit.
    pub fn avant(&self) -> usize {
        self.suivi.avant
    }

    /// Ce qu'il faut calculer pour cette vue. `ciel` : les nuages font de l'ombre, et leurs volumes proches sont là. `relief` : lui aussi.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        vue: Option<(Vue, f64)>,
        (ciel, nuages): (bool, Option<Etendue>),
        relief: bool,
        coupe: bool,
    ) -> Vec<Travail> {
        let voulu = vue.and_then(|(v, rayon)| {
            let relief = relief && (v.o.norme() - 1.0) * rayon < RELIEF_CALCULE;
            Some(Repere {
                haut: v.o.unitaire()?,
                astre: v.astre(),
                rayon,
                nuages: nuages.filter(|_| ciel).or(relief.then_some(CIEL_VIDE))?,
                ciel,
                relief,
            })
        });
        let travaux = self.suivi.prevoir(voulu, coupe);
        for (t, r) in &travaux {
            let nombres = r.nombres(true, t.premiere, t.etendue);
            p.queue
                .write_buffer(&self.calcul[t.etendue], 0, &octets(&nombres));
        }
        let mut lu = self.suivi.fait.map_or([0.0; NOMBRES], |r| r.nombres(true, 0, 0));
        lu[PART_DU_RELIEF] = vue.map_or(0.0, |(v, rayon)| part_du_relief((v.o.norme() - 1.0) * rayon));
        p.queue.write_buffer(&self.boite, 0, &octets(&lu));
        travaux.into_iter().map(|t| t.0).collect()
    }

    pub fn cuire(
        &self,
        e: &mut wgpu::CommandEncoder,
        terre: &wgpu::BindGroup,
        [lueur, pres]: [&wgpu::BindGroup; 2],
        travaux: &[Travail],
        mut marques: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        for t in travaux {
            let carte = &self.doubles[t.double];
            let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("ombrage"),
                timestamp_writes: marques.take(),
            });
            q.set_pipeline(if t.etendue == 2 {
                &self.au_large
            } else {
                &self.cuire
            });
            q.set_bind_group(0, &carte.ecrire[t.etendue], &[]);
            q.set_bind_group(1, terre, &[]);
            q.set_bind_group(2, lueur, &[]);
            q.set_bind_group(3, pres, &[]);
            q.dispatch_workgroups(COTE / 8, t.rangees / 8, 1);
            if t.relief {
                q.set_pipeline(&self.cretes);
                q.dispatch_workgroups(COTE / 16, t.rangees / 16, 1);
            }
            if t.finit {
                q.set_pipeline(&self.reduire);
                for (n, g) in carte.reduire[t.etendue].iter().enumerate() {
                    let c = (COTE >> (n + 1)).div_ceil(8);
                    q.set_bind_group(0, g, &[]);
                    q.dispatch_workgroups(c, c, 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    fn repere(x: f64) -> Repere {
        Repere {
            haut: Vec3::new(1.0, x, 0.0).unitaire().unwrap(),
            astre: Vec3::new(0.0, 0.6, 0.8),
            rayon: 6.378e6,
            nuages: Etendue {
                bas: 500.0,
                sommet: 9000.0,
                version: 0,
            },
            ciel: true,
            relief: true,
        }
    }

    /// La carte lue est toujours entière, et toujours celle de son repère, même si la caméra ne s'arrête jamais.
    #[test]
    fn la_carte_lue_est_entiere() {
        let mut s = Suivi::default();
        // Ce que contient chaque rangée de chaque double.
        let mut contenu = vec![vec![None; ETENDUES * COTE as usize]; 2];
        let mut neuves = 0;
        for image in 0..400 {
            let avant = s.fait;
            for (t, r) in s.prevoir(Some(repere(f64::from(image) * 4.0e-5)), image == 200) {
                let debut = t.etendue * COTE as usize + t.premiere as usize;
                contenu[t.double][debut..][..t.rangees as usize].fill(Some(r));
            }
            assert!(contenu[s.avant].iter().all(|c| *c == s.fait), "image {image}");
            neuves += i32::from(s.fait != avant);
        }
        assert!(neuves > 5, "{neuves} cartes");
        // Arrêtée, plus rien à faire. Sans nuage, plus de carte.
        let fin = repere(399.0 * 4.0e-5);
        for _ in 0..110 {
            s.prevoir(Some(fin), false);
        }
        assert!(s.prevoir(Some(fin), false).is_empty() && s.fait.is_some_and(|f| f.vaut(&fin)));
        assert!(s.prevoir(None, false).is_empty() && s.fait.is_none());
    }
}
