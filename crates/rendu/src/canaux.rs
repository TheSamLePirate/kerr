//! Canaux d'analyse : ce que chaque point de l'image montre, relu en grandeurs, à la même image et au même point que la couleur.
//!
//! Rien n'existe tant que l'analyse n'est pas demandée : ni programme, ni image, ni passe. Plan, C06, V-07 à V-09.

use crate::moteur::{Dessin, LUMIERE, module, programme};
use crate::peripherique::{ErreurGpu, Peripherique};
use crate::programmes::{Executer, creer_tous};

/// Pleine précision : à mille kilomètres, un demi-flottant se tromperait de cinq cents mètres.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

const ETOILE: &str = "
@fragment
fn noter_etoile(v: Couvre) -> Canaux {
    let r = rayon(v.place.xy);
    let part = clamp(0.5 + (1.0 - sqrt(r.b2)) / max(point_a(r, 0.0), 1e-9), 0.0, 1.0);
    return ranger_canaux(v, r, -sqrt(max(1.0 - r.b2, 0.0)) - r.camera, part, 0.0, vec4f(0.0));
}";
const ROCHE: &str = "
@fragment
fn noter_roche(v: Couvre) -> Canaux {
    let r = rayon(v.place.xy);
    let c = surface_vue(r, v.place.xy);
    if c.part <= 0.0 {
        discard;
    }
    return ranger_canaux(v, r, c.t, c.part, 0.0, detail_du_sol(r, c.t));
}";
const TERRE: &str = "
@fragment
fn noter_terre(v: Couvre) -> Canaux {
    let r = rayon(v.place.xy);
    let c = sol_ici(r, v.place.xy);
    if c.sol <= 0.0 {
        discard;
    }
    return ranger_canaux(v, r, c.t, c.sol, 1.0 - volume_de(r, c.fin, v.place.xy).a, detail_du_sol(r, c.t));
}";

/// Programmes d'un genre de corps : ses sources, puis ses dispositions.
pub(crate) type Genre<'a> = (&'a [&'a str], &'a [&'a wgpu::BindGroupLayout]);

pub(crate) struct Canaux {
    /// Étoile, roche, Terre.
    pub programmes: [wgpu::RenderPipeline; 3],
    pub images: Option<[wgpu::TextureView; 2]>,
}

/// Une image du moteur, relue.
pub struct Releve {
    /// Points calculés, avant tout agrandissement.
    pub taille: (u32, u32),
    /// Facteur d'exposition : la lumière rangée est la luminance [cd/m²] multipliée par lui.
    pub exposition: f32,
    /// Rouge, vert, bleu, part du ciel visible. Demi-flottants, tels que le moteur les a.
    pub lumiere: Vec<u8>,
    /// Distance [m], corps, part couverte, part cachée par les nuages. Zéro : aucune surface.
    pub place: Vec<[f32; 4]>,
    /// Niveau montré en couleur, en relief, niveau possible, côté d'un point au sol [m].
    pub detail: Vec<[f32; 4]>,
}

impl Canaux {
    pub fn new(p: &Peripherique, executer: Executer<'_>, genres: [Genre<'_>; 3]) -> Result<Self, ErreurGpu> {
        let commun = include_str!("shaders/canaux.wgsl");
        let sol = include_str!("shaders/canaux_sol.wgsl");
        let fins = [
            ("noter_etoile", ETOILE, ""),
            ("noter_roche", ROCHE, sol),
            ("noter_terre", TERRE, sol),
        ];
        let modules: Vec<_> = p.surveiller(|| {
            genres
                .iter()
                .zip(fins)
                .map(|(g, (nom, fin, sol))| module(p, nom, &[g.0, &[commun, sol, fin]].concat()))
                .collect()
        })?;
        let demandes: Vec<_> = genres
            .iter()
            .zip(&modules)
            .zip(fins)
            .map(|((g, module), (points, ..))| Dessin {
                module,
                sommets: "couvrir_corps",
                points,
                dispositions: g.1.to_vec(),
                format: FORMAT,
                // Du plus lointain au plus proche : le dernier écrit est le plus près.
                melange: None,
                bande: false,
                cibles: 2,
                masque: wgpu::ColorWrites::ALL,
                constantes: &[],
            })
            .collect();
        let mut faits = creer_tous(p, executer, &demandes, |d| programme(p, d))?.into_iter();
        let mut un = || faits.next().expect("un programme par demande");
        Ok(Self {
            programmes: [un(), un(), un()],
            images: None,
        })
    }

    pub fn preparer(&mut self, p: &Peripherique, taille: (u32, u32)) {
        if let Some([a, _]) = &self.images
            && (a.texture().width(), a.texture().height()) == taille
        {
            return;
        }
        self.images = Some([(); 2].map(|()| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("canaux"),
                    size: wgpu::Extent3d {
                        width: taille.0,
                        height: taille.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: FORMAT,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        }));
    }

    /// Relit les deux images. `lumiere` : celle du moteur, à la même taille.
    pub fn relire(
        &self,
        p: &Peripherique,
        lumiere: &wgpu::Texture,
        exposition: f32,
    ) -> Result<Option<Releve>, ErreurGpu> {
        debug_assert_eq!(lumiere.format(), LUMIERE);
        let Some([place, detail]) = &self.images else {
            return Ok(None);
        };
        let quatre = |v: &wgpu::TextureView| -> Result<Vec<[f32; 4]>, ErreurGpu> {
            let o = p.lire_image(v.texture())?;
            Ok(o.as_chunks::<16>()
                .0
                .iter()
                .map(|c| {
                    let f = |i: usize| f32::from_le_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
                    [f(0), f(4), f(8), f(12)]
                })
                .collect())
        };
        Ok(Some(Releve {
            taille: (lumiere.width(), lumiere.height()),
            exposition,
            lumiere: p.lire_image(lumiere)?,
            place: quatre(place)?,
            detail: quatre(detail)?,
        }))
    }
}
