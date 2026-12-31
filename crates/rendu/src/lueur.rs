//! Cache de lumière des nuages : un volume autour de la caméra, où chaque case sait combien de Soleil, de ciel et de
//! lumière voisine l'atteint. Tous les points de l'image le relisent, au lieu de refaire chacun ce long trajet.
//!
//! Il se calcule en quelques images dans un second volume, puis les deux s'échangent. Après une coupe, d'un seul coup.

use kerr_mesures::math::{acos, cos, sin};
use kerr_mesures::repere::Vec3;

use crate::moteur::{Lien, disposition, disposition_depuis, groupe, groupe_depuis, image, module};
use crate::peripherique::Peripherique;
use crate::tables::octets;

const COTE: u32 = 320;
const TRANCHES: u32 = 16;
const NIVEAUX: u32 = 3;
/// Tranches calculées par image.
const PAR_IMAGE: u32 = 4;
/// Resserrement des cases vers le centre.
const RESSERREMENT: f64 = 0.25;
/// Débord au-delà de l'horizon, pour les sommets qui le dépassent [rad].
const DEBORD: f64 = 0.09;

/// Morceau de ciel couvert et Soleil pour lequel il est calculé.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Repere {
    haut: Vec3,
    soleil: Vec3,
    demi: f64,
}

impl Repere {
    /// `o` : caméra en espace unité.
    fn new((o, soleil): (Vec3, Vec3)) -> Option<Self> {
        let r = o.norme().max(1.0 + 1e-6);
        let angle = (acos(1.0 / r) + DEBORD).min(core::f64::consts::FRAC_PI_2);
        Some(Self {
            haut: o.unitaire()?,
            soleil,
            demi: sin(angle),
        })
    }

    /// Encore juste pour cette vue : le centre, l'étendue et le Soleil ont à peine bougé.
    fn vaut(&self, autre: &Self) -> bool {
        (self.haut - autre.haut).norme() < 0.02 * self.demi
            && (self.demi / autre.demi - 1.0).abs() < 0.03
            && self.soleil.scalaire(autre.soleil) > cos(0.002)
    }

    fn octets(&self, tranche: u32) -> Vec<u8> {
        let h = self.haut;
        let est = Vec3::new(-h.y, h.x, 0.0)
            .unitaire()
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let nord = Vec3::new(
            h.y * est.z - h.z * est.y,
            h.z * est.x - h.x * est.z,
            h.x * est.y - h.y * est.x,
        );
        let s = self.soleil;
        octets(&[
            est.x,
            est.y,
            est.z,
            self.demi,
            nord.x,
            nord.y,
            nord.z,
            RESSERREMENT,
            h.x,
            h.y,
            h.z,
            1.0,
            s.x,
            s.y,
            s.z,
            f64::from(tranche),
        ])
    }
}

/// Travail à encoder pour cette image.
pub(crate) struct Cuisson {
    volume: usize,
    tranches: u32,
    /// Dernières tranches : les niveaux réduits suivent.
    finit: bool,
}

pub(crate) struct Lueur {
    pub d_lire: wgpu::BindGroupLayout,
    vues: [wgpu::TextureView; 2],
    boites: [wgpu::Buffer; 2],
    g_lire: [wgpu::BindGroup; 2],
    /// Pendant l'écriture d'un volume : sa boîte, et l'autre volume.
    g_boite: [wgpu::BindGroup; 2],
    /// Écriture de chaque niveau : le plus fin, puis les réduits.
    g_ecrire: [Vec<wgpu::BindGroup>; 2],
    cuire: wgpu::ComputePipeline,
    reduire: wgpu::ComputePipeline,
    avant: usize,
    fait: Option<Repere>,
    /// Repère en cours et prochaine tranche.
    en_cours: Option<(Repere, u32)>,
}

impl Lueur {
    pub fn new(p: &Peripherique, terre: &str, d_terre: &wgpu::BindGroupLayout) -> Self {
        let etapes = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let d_lire = disposition_depuis(p, "lueur", etapes, 3, &[Lien::Volume, Lien::Uniforme]);
        let calcul = wgpu::ShaderStages::COMPUTE;
        let d_ecrire = disposition(p, "cuisson", calcul, &[Lien::Ecriture]);
        let d_reduire = disposition(p, "reduction", calcul, &[Lien::Ecriture, Lien::Volume]);
        let m = module(p, "lueur", &[terre, include_str!("shaders/lueur.wgsl")]);
        let r = module(p, "lueur reduite", &[include_str!("shaders/reduire.wgsl")]);
        let programme = |m: &wgpu::ShaderModule, entree: &str, d: &[Option<&wgpu::BindGroupLayout>]| {
            let layout = p.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: d,
                immediate_size: 0,
            });
            p.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entree),
                    layout: Some(&layout),
                    module: m,
                    entry_point: Some(entree),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                })
        };
        let textures = [(); 2].map(|()| {
            p.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("lueur"),
                size: wgpu::Extent3d {
                    width: COTE,
                    height: COTE,
                    depth_or_array_layers: TRANCHES,
                },
                mip_level_count: NIVEAUX,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        });
        let vues = textures
            .each_ref()
            .map(|t| t.create_view(&wgpu::TextureViewDescriptor::default()));
        // Zéros : cache pas prêt, chacun refait son trajet.
        let boites = [(); 2].map(|()| p.tampon(&[0; 64], wgpu::BufferUsages::UNIFORM));
        let lier = |vue: usize, boite: usize| {
            groupe_depuis(
                p,
                &d_lire,
                3,
                &[image(&vues[vue]), boites[boite].as_entire_binding()],
            )
        };
        let g_lire = [0, 1].map(|i| lier(i, i));
        let g_boite = [0, 1].map(|i| lier(1 - i, i));
        let g_ecrire = textures.each_ref().map(|t| {
            let niveau = |n: u32| {
                t.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: n,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            };
            let vues: Vec<_> = (0..NIVEAUX).map(niveau).collect();
            let mut g = vec![groupe(p, &d_ecrire, &[image(&vues[0])])];
            g.extend(
                vues.windows(2)
                    .map(|v| groupe(p, &d_reduire, &[image(&v[1]), image(&v[0])])),
            );
            g
        });
        Self {
            cuire: programme(
                &m,
                "cuire",
                &[None, Some(d_terre), Some(&d_lire), Some(&d_ecrire)],
            ),
            reduire: programme(&r, "reduire", &[Some(&d_reduire)]),
            d_lire,
            vues,
            boites,
            g_lire,
            g_boite,
            g_ecrire,
            avant: 0,
            fait: None,
            en_cours: None,
        }
    }

    /// Volume lu par cette image.
    pub fn avant(&self) -> usize {
        self.avant
    }
    pub fn lire(&self) -> &wgpu::BindGroup {
        &self.g_lire[self.avant]
    }
    pub fn caches(&self) -> [(&wgpu::TextureView, &wgpu::Buffer); 2] {
        [0, 1].map(|i| (&self.vues[i], &self.boites[i]))
    }

    /// Ce qu'il faut calculer pour cette vue, s'il y a lieu. `coupe` : tout, tout de suite.
    pub fn preparer(&mut self, p: &Peripherique, vue: (Vec3, Vec3), coupe: bool) -> Option<Cuisson> {
        let voulu = Repere::new(vue)?;
        if coupe || self.fait.is_none() {
            self.fait = Some(voulu);
            self.en_cours = None;
            p.queue
                .write_buffer(&self.boites[self.avant], 0, &voulu.octets(0));
            return Some(Cuisson {
                volume: self.avant,
                tranches: TRANCHES,
                finit: true,
            });
        }
        // Le volume fini à l'image d'avant passe devant.
        if let Some((r, TRANCHES)) = self.en_cours {
            self.avant = 1 - self.avant;
            self.fait = Some(r);
            self.en_cours = None;
        }
        if self.en_cours.is_none() && self.fait.is_some_and(|f| f.vaut(&voulu)) {
            return None;
        }
        let (r, tranche) = self.en_cours.unwrap_or((voulu, 0));
        let volume = 1 - self.avant;
        p.queue.write_buffer(&self.boites[volume], 0, &r.octets(tranche));
        self.en_cours = Some((r, tranche + PAR_IMAGE));
        Some(Cuisson {
            volume,
            tranches: PAR_IMAGE,
            finit: tranche + PAR_IMAGE == TRANCHES,
        })
    }

    pub fn cuire(
        &self,
        e: &mut wgpu::CommandEncoder,
        terre: &wgpu::BindGroup,
        k: Cuisson,
        marques: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let g = &self.g_ecrire[k.volume];
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("lueur"),
            timestamp_writes: marques,
        });
        q.set_pipeline(&self.cuire);
        q.set_bind_group(1, terre, &[]);
        // Le cache écrit ne se lit pas : la liaison montre l'autre volume, avec la boîte de celui-ci.
        q.set_bind_group(2, &self.g_boite[k.volume], &[]);
        q.set_bind_group(3, &g[0], &[]);
        q.dispatch_workgroups(COTE / 8, COTE / 8, k.tranches);
        if k.finit {
            q.set_pipeline(&self.reduire);
            for (n, g) in g.iter().enumerate().skip(1) {
                q.set_bind_group(0, g, &[]);
                q.dispatch_workgroups((COTE >> n).div_ceil(8), (COTE >> n).div_ceil(8), TRANCHES >> n);
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_cache_suit_la_camera_et_le_soleil() {
        let soleil = Vec3::new(1.0, 0.0, 0.0);
        let r = |o: Vec3, s: Vec3| Repere::new((o, s)).unwrap();
        let ici = r(Vec3::new(0.0, 1.06, 0.0), soleil);
        assert!(ici.vaut(&r(Vec3::new(0.001, 1.06, 0.0), soleil)));
        // Déplacée, montée, ou une minute de Soleil plus tard... chacune refait le cache.
        assert!(!ici.vaut(&r(Vec3::new(0.05, 1.06, 0.0), soleil)));
        assert!(!ici.vaut(&r(Vec3::new(0.0, 1.12, 0.0), soleil)));
        assert!(!ici.vaut(&r(
            Vec3::new(0.0, 1.06, 0.0),
            Vec3::new(cos(0.004), sin(0.004), 0.0)
        )));
        // De très loin, un hémisphère entier et pas plus.
        assert!((r(Vec3::new(0.0, 60.0, 0.0), soleil).demi - 1.0).abs() < 1e-12);
        assert!(Repere::new((Vec3::NUL, soleil)).is_none());
    }
}
