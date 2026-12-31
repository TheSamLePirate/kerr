//! Sol sans air, lissé dans le temps.
//!
//! Un point d'image couvre des bords d'ombre et des cailloux plus petits que lui : une seule prise en fait un escalier qui scintille.
//! Chaque image en prend une autre, un peu à côté, et la réunit aux précédentes ramenées à leur nouvelle place. Le sol ne bouge pas :
//! sa distance suffit à dire si l'ancienne valeur est encore la sienne.

use kerr_mesures::repere::Vec3;

use crate::geometrie::Reprojection;
use crate::moteur::{LUMIERE, Lien, disposition, groupe, image};
use crate::peripherique::Peripherique;
use crate::tables::octets;

/// Images réunies au plus : une demi-seconde à 60 par seconde. Plus long, une tuile qui paraît traînerait.
const MEMOIRE: u32 = 32;
/// Ce qui compte d'un pas du Soleil dans le ciel, face à cette part de renouvellement : ses ombres bougent, l'ancienne image les retient.
/// Le même, pour l'ombre d'une éclipse : elle divise la lumière par mille en un dixième de degré.
const PAS_DE_L_OMBRE: f64 = 2e4;
/// Images gardées quand une tuile vient de changer : l'ancien sol s'efface en quelques images, au lieu d'une demi-seconde.
const APRES_UNE_TUILE: u32 = 3;
const PAS_DU_SOLEIL: f64 = 200.0;

/// Corps lissé dans une image, tel que la suivante doit le retrouver.
#[derive(Clone, Copy)]
pub(crate) struct Sujet {
    pub numero: u64,
    pub reprojection: Reprojection,
    /// Dans les axes du corps.
    pub soleil: Vec3,
    /// Écart entre le corps qui cache le Soleil et lui. Nul : aucune éclipse.
    pub ombre: Vec3,
    /// Change quand une de ses tuiles paraît, se fond ou s'en va.
    pub tuiles: u64,
}

struct Images {
    taille: (u32, u32),
    /// Luminance [cd/m²], puis racine de la distance à la caméra [m].
    vues: [wgpu::TextureView; 2],
    /// Celui de rang `i` lit l'image `i`.
    groupes: [wgpu::BindGroup; 2],
}

pub(crate) struct Lissage {
    pub d: wgpu::BindGroupLayout,
    reglage: wgpu::Buffer,
    images: Option<Images>,
    /// Image que ce tour écrit.
    neuve: usize,
    /// Le sujet de l'image d'avant, les images réunies, et le rang de la prise.
    avant: Option<(Sujet, u32, u32)>,
    actif: bool,
}

impl Lissage {
    pub fn new(p: &Peripherique) -> Self {
        Self {
            d: disposition(
                p,
                "lissage",
                wgpu::ShaderStages::FRAGMENT,
                &[Lien::Image, Lien::Filtre, Lien::Uniforme],
            ),
            reglage: p.tampon(&[0; 96], wgpu::BufferUsages::UNIFORM),
            images: None,
            neuve: 0,
            avant: None,
            actif: false,
        }
    }

    /// Règle cette image. Sans sujet, rien n'est lissé et la mémoire est rendue.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        lisse: &wgpu::Sampler,
        taille: (u32, u32),
        sujet: Option<Sujet>,
        coupe: bool,
    ) {
        self.actif = sujet.is_some();
        let Some(s) = sujet else {
            self.avant = None;
            self.images = None;
            return;
        };
        if self.images.as_ref().is_none_or(|i| i.taille != taille) {
            self.avant = None;
            self.images = Some(self.creer(p, lisse, taille));
        }
        self.neuve = 1 - self.neuve;
        let (avant, faites, prise) = self
            .avant
            .filter(|(a, ..)| !coupe && a.numero == s.numero)
            .unwrap_or((s, 0, 0));
        let gardees = faites.min(if avant.tuiles == s.tuiles {
            MEMOIRE
        } else {
            APRES_UNE_TUILE
        });
        let r = avant.reprojection;
        let lumiere = (s.soleil - avant.soleil).norme() * PAS_DU_SOLEIL
            + (s.ombre - avant.ombre).norme() * PAS_DE_L_OMBRE;
        // Une suite qui couvre le point d'image sans motif. La première prise est au centre.
        let tremble = |k: f64| (f64::from(prise) * k + 0.5).fract() - 0.5;
        let v = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        let chemin = s.reprojection.o - r.o;
        let reglage = [
            v(r.lignes[0], 0.0),
            v(r.lignes[1], 0.0),
            v(r.lignes[2], 0.0),
            v(chemin, f64::from(gardees)),
            [
                r.reference.0,
                r.reference.1,
                tremble(0.754_877_666),
                tremble(0.569_840_291),
            ],
            [lumiere.min(1.0), 0.0, 0.0, 0.0],
        ];
        p.queue
            .write_buffer(&self.reglage, 0, &octets(reglage.as_flattened()));
        self.avant = Some((s, gardees + 1, prise.wrapping_add(1)));
    }

    fn creer(&self, p: &Peripherique, lisse: &wgpu::Sampler, taille: (u32, u32)) -> Images {
        let vues = [(); 2].map(|()| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("sol lissé"),
                    size: wgpu::Extent3d {
                        width: taille.0,
                        height: taille.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: LUMIERE,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let groupes = vues.each_ref().map(|v| {
            groupe(
                p,
                &self.d,
                &[
                    image(v),
                    wgpu::BindingResource::Sampler(lisse),
                    self.reglage.as_entire_binding(),
                ],
            )
        });
        Images {
            taille,
            vues,
            groupes,
        }
    }

    /// Où écrire cette image, et de quoi lire la précédente.
    pub fn ecrire(&self) -> Option<(&wgpu::TextureView, &wgpu::BindGroup)> {
        let i = self.images.as_ref().filter(|_| self.actif)?;
        Some((&i.vues[self.neuve], &i.groupes[1 - self.neuve]))
    }

    /// De quoi lire cette image, si ce corps est le sien.
    pub fn lire(&self, numero: u64) -> Option<&wgpu::BindGroup> {
        self.avant.filter(|(s, ..)| self.actif && s.numero == numero)?;
        self.images.as_ref().map(|i| &i.groupes[self.neuve])
    }

    pub fn octets(&self) -> u64 {
        self.images
            .as_ref()
            .map_or(0, |i| 2 * 8 * u64::from(i.taille.0) * u64::from(i.taille.1))
    }
}
