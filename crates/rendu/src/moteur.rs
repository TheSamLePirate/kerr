//! Moteur des scènes : du cliché à l'image.
//!
//! Ordre d'une image : corps du plus lointain au plus proche, mesure de la lumière, ciel là où rien ne le cache, halo de
//! l'optique, puis courbe de sortie. Chaque genre de corps a son programme : une scène sans planète à air ne paie pas son calcul.
//! Elle paie sa mémoire : les volumes de nuages et d'air se créent avec le moteur. `Moteur::octets`.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use kerr_contenu::scene::{Apparence, Atmosphere, Scene, dossiers_nuages, faces};
use kerr_contenu::texture::Codage;
use kerr_contenu::tuiles::{Cle, NIVEAUX, Nature, Table, Tuile};
use kerr_mesures::math::{asin, exp};
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::{Cliche, CorpsVu};

use crate::aerien::{Aerien, Champ};
use crate::bornes;
use crate::canaux::{Canaux, Releve};
use crate::cartes::{Carte, FORMES, Pret, depuis_demi, envoyer, envoyer_bornes, envoyer_relief};
use crate::cretes::{Cretes, Tri};
use crate::formes::{self, Formes};
use crate::geometrie::{Projection, Rayons, Reprojection};
use crate::lissage::{Lissage, Sujet};
use crate::locale::Locale;
use crate::lueur::Lueur;
use crate::ombrage::{self, Ombrage};
use crate::peripherique::{ErreurGpu, Peripherique};
use crate::photometrie::{self, ALBEDO_TERRE};
use crate::pres::Pres;
use crate::programmes::{Executer, creer_tous};
use crate::regard::{Altitudes, Lieu, SousCamera};
use crate::regolithe::Regolithe;
use crate::tables::{AIR, Tables, lisse, octets};
use crate::terrain::{self, Cuisson, Terrain};
use crate::tuiles::{Archive, DemandeTuile, Fines, index_vide, pile_absente, sans_horizons};

const UNITE_ASTRONOMIQUE: f64 = 149_597_870_700.0;
pub(crate) const LUMIERE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Image développée avant son agrandissement. Dix bits : elle passe encore par un calcul.
const DEVELOPPEE: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// Part de la lumière que l'optique disperse hors du point visé.
const DISPERSION: f64 = 0.03;
const NIVEAUX_HALO: u32 = 7;
/// Poids du niveau plus large à chaque agrandissement du halo.
const LARGEUR_HALO: f64 = 0.65;
/// Essais d'exposition d'une image isolée : la première mesure peut partir d'une image noire ou saturée.
const REPRISES: usize = 4;
/// Ordre où une maille de quatre points se remplit : deux points de suite sont toujours loin l'un de l'autre.
const TRAME_4: [(u8, u8); 16] = [
    (0, 0),
    (2, 2),
    (2, 0),
    (0, 2),
    (1, 1),
    (3, 3),
    (3, 1),
    (1, 3),
    (1, 0),
    (3, 2),
    (3, 0),
    (1, 2),
    (0, 1),
    (2, 3),
    (2, 1),
    (0, 3),
];
/// Point de la maille calculé par l'image `rang`. Chaque point de l'écran a son tour, une fois par cycle.
fn trame(rang: u32, maille: u32) -> (u32, u32) {
    let r = rang % (maille * maille);
    if maille == 4 {
        let (x, y) = TRAME_4[r as usize];
        return (x.into(), y.into());
    }
    (r % maille, (r + r / maille) % maille)
}
/// Rang donné aux programmes, qui en tirent le hasard de chaque point. Autant de tirages différents que de tours : avec quatre seulement,
/// une trame restait à jamais dans les nuages arrêtés.
fn rang_tire(rang: u32, maille: u32) -> u32 {
    rang % (64 * maille * maille)
}
/// Part d'un nouveau point dans les nuages réunis : en mouvement, puis au plus bas quand rien ne bouge.
const SUITE: f64 = 0.14;
const SUITE_ARRETEE: f64 = 0.03;
/// Mouvement [points] sous lequel la vue est arrêtée.
const IMMOBILE: f64 = 0.02;
/// Retard permis à la lumière des nuages [rad].
const RETARD_LUMIERE: f64 = 4.4e-3;
/// Altitudes [m] entre lesquelles l'exposition locale s'efface.
const OUVERTURE: [f64; 2] = [30.0e3, 200.0e3];
/// Exposition de départ : plein soleil.
const DEPART: f32 = 5.0e-5;
fn depart_exposition() -> Vec<u8> {
    [DEPART.to_le_bytes(), [0; 4], [0; 4], [0; 4]].concat()
}
const TAILLE_ETOILE: usize = 48;
/// Points ajoutés aux étoiles : planètes hors de la scène, puis corps de la scène trop petits pour un disque.
const PLANETES_MAX: usize = 16;
/// Niveau du relief quand seule la carte de base est là : elle vaut des tuiles de ce niveau.
const PREMIER_NIVEAU_FIN: u8 = 4;
/// Rayon à l'image [points] où un corps cesse d'être un point, et où il n'est plus qu'un disque.
const DISQUE: (f64, f64) = (2.0, 4.0);

const SOURCES_ETOILE: [&str; 4] = [
    include_str!("shaders/constantes.wgsl"),
    include_str!("shaders/commun.wgsl"),
    include_str!("shaders/corps.wgsl"),
    include_str!("shaders/etoile.wgsl"),
];
const SOURCES_ROCHE: [&str; 9] = [
    include_str!("shaders/constantes.wgsl"),
    include_str!("shaders/commun.wgsl"),
    include_str!("shaders/corps.wgsl"),
    include_str!("shaders/cartes.wgsl"),
    include_str!("shaders/tuiles.wgsl"),
    include_str!("shaders/relief.wgsl"),
    include_str!("shaders/relief_lu.wgsl"),
    terrain::REGOLITHE,
    include_str!("shaders/roche.wgsl"),
];
const SOURCES_TERRE: [&str; 15] = [
    include_str!("shaders/constantes.wgsl"),
    include_str!("shaders/commun.wgsl"),
    include_str!("shaders/corps.wgsl"),
    include_str!("shaders/cartes.wgsl"),
    include_str!("shaders/tuiles.wgsl"),
    include_str!("shaders/relief.wgsl"),
    AIR,
    include_str!("shaders/terre_liens.wgsl"),
    include_str!("shaders/pres_liens.wgsl"),
    include_str!("shaders/aerien_lire.wgsl"),
    include_str!("shaders/terre.wgsl"),
    include_str!("shaders/relief_lu.wgsl"),
    include_str!("shaders/sol.wgsl"),
    include_str!("shaders/ombrage_lire.wgsl"),
    include_str!("shaders/nuages.wgsl"),
];

pub(crate) fn module(p: &Peripherique, nom: &str, sources: &[&str]) -> wgpu::ShaderModule {
    let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // Direct3D prend ce nom pour celui d'un fichier et refuse les accents.
        label: nom.is_ascii().then_some(nom),
        source: wgpu::ShaderSource::Wgsl(sources.concat().into()),
    });
    // La validation dit seulement qu'il y a une erreur : voici laquelle.
    #[cfg(debug_assertions)]
    for m in pollster::block_on(module.get_compilation_info()).messages {
        eprintln!("{nom} : {} ({:?})", m.message, m.location);
    }
    module
}

/// Genres de liaisons employés ici.
#[derive(Clone, Copy)]
pub(crate) enum Lien {
    Uniforme,
    Stockage,
    /// Tampon écrit par un calcul.
    Calcule,
    Image,
    Cube,
    /// Pile de tuiles.
    Pile,
    /// Image en trois dimensions.
    Volume,
    Filtre,
    /// Volume écrit par un calcul.
    Ecriture,
    /// Image à plusieurs prises par point, lue prise par prise.
    Prises,
    /// Le même, en demi-flottants.
    EcritureFine,
}

pub(crate) fn disposition(
    p: &Peripherique,
    nom: &str,
    etapes: wgpu::ShaderStages,
    liens: &[Lien],
) -> wgpu::BindGroupLayout {
    disposition_depuis(p, nom, etapes, 0, liens)
}

/// Liaisons numérotées depuis `premier`.
pub(crate) fn disposition_depuis(
    p: &Peripherique,
    nom: &str,
    etapes: wgpu::ShaderStages,
    premier: u32,
    liens: &[Lien],
) -> wgpu::BindGroupLayout {
    let numerotes: Vec<_> = (premier..).zip(liens.iter().copied()).collect();
    disposition_de(p, nom, etapes, &numerotes)
}

/// Chaque liaison à son numéro.
pub(crate) fn disposition_de(
    p: &Peripherique,
    nom: &str,
    etapes: wgpu::ShaderStages,
    liens: &[(u32, Lien)],
) -> wgpu::BindGroupLayout {
    let tampon = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let ecriture = |format| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension: wgpu::TextureViewDimension::D3,
    };
    let entrees: Vec<_> = liens
        .iter()
        .map(|(i, l)| wgpu::BindGroupLayoutEntry {
            binding: *i,
            visibility: etapes,
            ty: match l {
                Lien::Uniforme => tampon(wgpu::BufferBindingType::Uniform),
                Lien::Stockage => tampon(wgpu::BufferBindingType::Storage { read_only: true }),
                Lien::Calcule => tampon(wgpu::BufferBindingType::Storage { read_only: false }),
                Lien::Image => texture(wgpu::TextureViewDimension::D2),
                Lien::Cube => texture(wgpu::TextureViewDimension::Cube),
                Lien::Pile => texture(wgpu::TextureViewDimension::D2Array),
                Lien::Volume => texture(wgpu::TextureViewDimension::D3),
                Lien::Filtre => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                Lien::Prises => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: true,
                },
                Lien::Ecriture => ecriture(wgpu::TextureFormat::Rgba8Unorm),
                Lien::EcritureFine => ecriture(wgpu::TextureFormat::Rgba16Float),
            },
            count: None,
        })
        .collect();
    p.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(nom),
            entries: &entrees,
        })
}

pub(crate) fn groupe(
    p: &Peripherique,
    layout: &wgpu::BindGroupLayout,
    liens: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    groupe_depuis(p, layout, 0, liens)
}

pub(crate) fn groupe_depuis(
    p: &Peripherique,
    layout: &wgpu::BindGroupLayout,
    premier: u32,
    liens: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let numerotes: Vec<_> = (premier..).zip(liens.iter().cloned()).collect();
    groupe_de(p, layout, &numerotes)
}

/// Chaque ressource à son numéro.
pub(crate) fn groupe_de(
    p: &Peripherique,
    layout: &wgpu::BindGroupLayout,
    liens: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entrees: Vec<_> = liens
        .iter()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: *i,
            resource: r.clone(),
        })
        .collect();
    p.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entrees,
    })
}

pub(crate) fn image(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::TextureView(v)
}

type Facteurs = (wgpu::BlendFactor, wgpu::BlendFactor);

fn melange((sc, dc): Facteurs, (sa, da): Facteurs) -> wgpu::BlendState {
    let c = |src_factor, dst_factor| wgpu::BlendComponent {
        src_factor,
        dst_factor,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: c(sc, dc),
        alpha: c(sa, da),
    }
}

pub(crate) struct Dessin<'a> {
    pub module: &'a wgpu::ShaderModule,
    pub sommets: &'a str,
    pub points: &'a str,
    pub dispositions: Vec<&'a wgpu::BindGroupLayout>,
    pub format: wgpu::TextureFormat,
    pub melange: Option<wgpu::BlendState>,
    pub bande: bool,
    /// Images écrites à la fois, toutes du même format.
    pub cibles: usize,
    pub masque: wgpu::ColorWrites,
    /// Valeurs des `override` du programme de points. Celui des sommets garde les siennes.
    pub constantes: &'a [(&'a str, f64)],
}

pub(crate) fn programme(p: &Peripherique, d: &Dessin<'_>) -> wgpu::RenderPipeline {
    let dispositions: Vec<_> = d.dispositions.iter().map(|l| Some(*l)).collect();
    let layout = p.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &dispositions,
        immediate_size: 0,
    });
    p.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(d.points),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: d.module,
            entry_point: Some(d.sommets),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState {
            topology: if d.bande {
                wgpu::PrimitiveTopology::TriangleStrip
            } else {
                wgpu::PrimitiveTopology::TriangleList
            },
            ..Default::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: d.module,
            entry_point: Some(d.points),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: d.constantes,
                ..Default::default()
            },
            targets: &vec![
                Some(wgpu::ColorTargetState {
                    format: d.format,
                    blend: d.melange,
                    write_mask: d.masque,
                });
                d.cibles
            ],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Copie un volume et ses niveaux, quatre octets par point.
pub(crate) fn envoyer_volume(
    p: &Peripherique,
    nom: &str,
    (cote, etages): (usize, usize),
    format: wgpu::TextureFormat,
    niveaux: &[Vec<u8>],
) -> wgpu::TextureView {
    let taille = |niveau: usize| wgpu::Extent3d {
        width: (cote >> niveau).max(1) as u32,
        height: (cote >> niveau).max(1) as u32,
        depth_or_array_layers: (etages >> niveau).max(1) as u32,
    };
    let t = p.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(nom),
        size: taille(0),
        mip_level_count: niveaux.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (i, octets) in niveaux.iter().enumerate() {
        let e = taille(i);
        p.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t,
                mip_level: i as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            octets,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * e.width),
                rows_per_image: Some(e.height),
            },
            e,
        );
    }
    t.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Copie une pile d'images carrées et leurs niveaux, quatre octets signés par point.
pub(crate) fn envoyer_pile(
    p: &Peripherique,
    nom: &str,
    (cote, couches): (usize, usize),
    niveaux: &[Vec<u8>],
) -> wgpu::TextureView {
    let t = p.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(nom),
        size: wgpu::Extent3d {
            width: cote as u32,
            height: cote as u32,
            depth_or_array_layers: couches as u32,
        },
        mip_level_count: niveaux.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Snorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (i, o) in niveaux.iter().enumerate() {
        let c = (cote >> i).max(1) as u32;
        p.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t,
                mip_level: i as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            o,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * c),
                rows_per_image: Some(c),
            },
            wgpu::Extent3d {
                width: c,
                height: c,
                depth_or_array_layers: couches as u32,
            },
        );
    }
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

pub(crate) fn signes(niveaux: &[Vec<i8>]) -> Vec<Vec<u8>> {
    niveaux
        .iter()
        .map(|n| n.iter().map(|v| v.cast_unsigned()).collect())
        .collect()
}

/// Ce que les nuages ajoutent à la mesure : grain, pavé des formes et ses seuils.
struct Ciel {
    grain: wgpu::TextureView,
    pave: wgpu::TextureView,
    seuils: wgpu::Buffer,
}
impl Ciel {
    fn new(p: &Peripherique, f: &Formes, grain: &[Vec<u8>]) -> Self {
        let mut nombres: Vec<f64> = Vec::new();
        for niveau in &f.seuils {
            for i in 0..formes::SEUILS {
                nombres.extend(niveau.iter().map(|s| f64::from(s[i])));
            }
        }
        nombres.extend(formes::EPAISSEURS);
        Self {
            grain: envoyer_volume(
                p,
                "grain des nuages",
                (formes::GRAIN, formes::GRAIN),
                wgpu::TextureFormat::Rgba8Unorm,
                grain,
            ),
            pave: envoyer_volume(
                p,
                "formes des nuages",
                (formes::COTE, formes::ETAGES),
                wgpu::TextureFormat::Rgba8Snorm,
                &signes(&f.niveaux),
            ),
            seuils: p.tampon(&octets(&nombres), wgpu::BufferUsages::UNIFORM),
        }
    }
}

/// Programme de calcul, avec ses liaisons.
pub(crate) fn calcul_lie(
    p: &Peripherique,
    module: &wgpu::ShaderModule,
    entree: &str,
    liens: &[Option<&wgpu::BindGroupLayout>],
) -> wgpu::ComputePipeline {
    calcul_regle(p, module, entree, liens, &[])
}

/// Le même, avec des constantes choisies à la création.
pub(crate) fn calcul_regle(
    p: &Peripherique,
    module: &wgpu::ShaderModule,
    entree: &str,
    liens: &[Option<&wgpu::BindGroupLayout>],
    constantes: &[(&str, f64)],
) -> wgpu::ComputePipeline {
    let layout = p.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: liens,
        immediate_size: 0,
    });
    p.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entree),
            layout: Some(&layout),
            module,
            entry_point: Some(entree),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: constantes,
                ..Default::default()
            },
            cache: None,
        })
}

/// De quoi copier une scène sur le GPU, y compris depuis un autre fil que celui qui dessine.
pub struct Atelier {
    d_etoile: wgpu::BindGroupLayout,
    d_roche: wgpu::BindGroupLayout,
    d_terre: wgpu::BindGroupLayout,
    d_terrain: wgpu::BindGroupLayout,
    d_ciel: wgpu::BindGroupLayout,
    lisse: wgpu::Sampler,
    carte: wgpu::Sampler,
    /// Détail des nuages, commun à toutes les planètes, et de quoi le lire bout à bout.
    bruit: wgpu::TextureView,
    /// Grain du sol de la Terre, et sa pente.
    bruit_du_sol: wgpu::TextureView,
    repete: wgpu::Sampler,
    /// Pentes du même bruit, une tranche par taille. `regolithe.rs`.
    pentes: wgpu::TextureView,
    regolithe: Arc<Regolithe>,
    /// Sans mélange entre points voisins : une borne moyennée n'en est plus une.
    net: wgpu::Sampler,
}

/// Effets que le joueur allume, éteint ou règle. L'image reste juste sans eux, sauf ce que chacun porte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effets {
    /// Étoiles visibles même près d'une Terre en plein soleil. Sinon, comme un appareil photo.
    pub etoiles: bool,
    pub nuages: bool,
    /// Pas du volume des nuages. Zéro : couche plate, comme de très loin.
    pub pas_nuages: u32,
    /// Côté du carré de points de l'image dont le volume ne calcule qu'un seul, de 1 à 4. Les images suivantes comblent.
    pub maille_nuages: u32,
    /// Petits cratères inventés sous la finesse des données lunaires.
    pub detail_lune: bool,
    /// Grain, mottes et éboulis inventés sous la finesse des photos de la Terre.
    pub detail_sol: bool,
    pub ombres_nuages: bool,
    /// Les nuages font aussi de l'ombre dans l'air.
    pub ombres_air: bool,
    pub ombres_relief: bool,
    pub air: bool,
    /// Zéro : air calculé une fois par image dans un volume. Sinon point par point, bien plus cher, pour comparer : autant de fois
    /// plus de pas.
    pub air_par_point: u32,
    pub villes: bool,
    /// Soleil et ciel dans l'eau.
    pub reflets: bool,
    pub relief: bool,
    /// Lumière diffusée par l'optique.
    pub halo: bool,
    /// Développement de l'image. Un : neutre.
    pub contraste: f32,
    pub couleur: f32,
    /// Exposition locale : part dont les grandes ombres s'ouvrent, et dont les grands clairs se retiennent. Zéro : comme une photo
    /// d'une seule pose.
    pub ombres_ouvertes: f32,
    /// Côté de l'image calculée, en part de celui de l'écran, d'un demi à un. Plus petite, elle s'agrandit en suivant les contours.
    pub definition: f32,
    /// Permet à l'application de baisser la définition quand la machine ne tient plus trente images par seconde. Le moteur n'en fait rien.
    pub tenir_30: bool,
}

impl Default for Effets {
    fn default() -> Self {
        Self {
            etoiles: true,
            nuages: true,
            pas_nuages: 20,
            maille_nuages: 3,
            detail_lune: true,
            detail_sol: true,
            ombres_nuages: true,
            ombres_air: true,
            ombres_relief: true,
            air: true,
            air_par_point: 0,
            villes: true,
            reflets: true,
            relief: true,
            halo: true,
            contraste: 1.25,
            couleur: 1.15,
            ombres_ouvertes: 0.8,
            definition: 1.0,
            tenir_30: false,
        }
    }
}

impl Effets {
    /// Taille de l'image calculée pour un écran de cette taille.
    pub fn taille(&self, ecran: (u32, u32)) -> (u32, u32) {
        let part = f64::from(self.definition.clamp(0.5, 1.0));
        let cote = |n: u32| ((f64::from(n) * part).round() as u32).max(1);
        (cote(ecran.0), cote(ecran.1))
    }

    /// Rangs lus par `commun.wgsl`.
    fn bits(&self) -> u32 {
        [
            self.nuages,
            self.ombres_nuages,
            self.ombres_relief,
            self.air,
            self.villes,
            self.reflets,
            self.relief,
            self.detail_lune,
            self.detail_sol,
        ]
        .iter()
        .enumerate()
        .map(|(i, &v)| u32::from(v) << i)
        .sum()
    }
}

/// Exposition d'un œil habitué au noir : quatre fois moins que la nuit complète, assez pour lire la Voie lactée.
pub const CIEL_VISIBLE: f32 = 100.0;

/// Caméra et astres dans les axes d'un corps, espace unité.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Vue {
    pub o: Vec3,
    pub soleil: Vec3,
    /// Voisin qui renvoie le plus de lumière.
    pub second: Option<Vec3>,
}
impl Vue {
    /// Astre qui éclaire les nuages autour de la caméra. Même règle que `astre` dans `nuages.wgsl`.
    pub fn astre(&self) -> Vec3 {
        self.second
            .filter(|_| self.o.scalaire(self.soleil) < -0.14 * self.o.norme())
            .unwrap_or(self.soleil)
    }
}

/// Un pour un œil dans l'espace ou de nuit, zéro sous un ciel de jour. `o` : caméra en espace unité.
fn air_sombre(Vue { o, soleil, .. }: Vue) -> f64 {
    let r = o.norme();
    // Air restant au-dessus de la caméra, hauteur d'échelle de huit kilomètres.
    let air = exp(-(r - 1.0).max(0.0) * 6_378.0 / 8.0);
    // Soleil de douze degrés sous l'horizon à deux.
    let jour = ((o.scalaire(soleil) / r + 0.208) / 0.173).clamp(0.0, 1.0);
    exp(-air * jour * jour * (3.0 - 2.0 * jour) / 2.0e-3)
}

/// Programmes et réglages, communs à toutes les scènes.
pub struct Moteur {
    pub effets: Effets,
    atelier: Arc<Atelier>,
    d_halo: wgpu::BindGroupLayout,
    d_sortie: wgpu::BindGroupLayout,
    etoile: wgpu::RenderPipeline,
    roche: wgpu::RenderPipeline,
    roche_lisser: wgpu::RenderPipeline,
    roche_poser: wgpu::RenderPipeline,
    lissage: Lissage,
    terre_eteindre: wgpu::RenderPipeline,
    /// Un programme par allure, voir `Allure`.
    terre_ajouter: [wgpu::RenderPipeline; 4],
    /// Les mêmes quand tout le sol visible a ses tuiles, voir `Allure::COUVERTES`.
    terre_couverte: [wgpu::RenderPipeline; 4],
    tri: Tri,
    /// Ce qui se voit derrière une crête : dans tous les cas, puis avec des tuiles partout.
    terre_seconde: [wgpu::RenderPipeline; 2],
    nuager: [wgpu::RenderPipeline; 4],
    d_volume: wgpu::BindGroupLayout,
    cumuler: wgpu::RenderPipeline,
    d_cumul: wgpu::BindGroupLayout,
    reprise: wgpu::Buffer,
    /// Vue de l'image d'avant, et images déjà réunies.
    precedente: Option<(Reprojection, Vec3, u32)>,
    /// Images réunies depuis la dernière coupe.
    rang: u32,
    /// Part de l'air sombre entre la caméra et l'espace. Zéro sous un ciel de jour, qui noie les étoiles.
    nuit: f64,
    lueur: Lueur,
    pres: Pres,
    aerien: Aerien,
    ombrage: Ombrage,
    locale: Locale,
    voie: wgpu::RenderPipeline,
    etoiles: wgpu::RenderPipeline,
    halo_reduire: wgpu::RenderPipeline,
    halo_agrandir: wgpu::RenderPipeline,
    sortie: wgpu::RenderPipeline,
    /// La même, dans une image plus petite que l'écran, puis son agrandissement.
    developper: wgpu::RenderPipeline,
    agrandir: wgpu::RenderPipeline,
    d_agrandir: wgpu::BindGroupLayout,
    r_agrandir: wgpu::Buffer,
    compter: wgpu::ComputePipeline,
    adapter: wgpu::ComputePipeline,
    casiers: wgpu::Buffer,
    etat: wgpu::Buffer,
    reglage: wgpu::Buffer,
    image: wgpu::Buffer,
    r_sortie: wgpu::Buffer,
    d_image: wgpu::BindGroupLayout,
    terrain: Terrain,
    cible: Option<Cible>,
    chrono: Option<Chrono>,
    /// Seulement pendant une analyse.
    canaux: Option<Canaux>,
}

/// Étapes chronométrées sur le GPU, dans l'ordre.
pub const ETAPES: [&str; 4] = ["corps", "ciel", "halo", "sortie"];

/// Durée GPU de chaque étape d'une image, quelques images après elle.
pub type Durees = [Duration; ETAPES.len()];

struct Chrono {
    marques: wgpu::QuerySet,
    resolu: wgpu::Buffer,
    /// Un tampon par image encore en route. Tous occupés : l'image n'est pas chronométrée.
    lus: Vec<(wgpu::Buffer, Arc<AtomicU8>)>,
    /// Nanosecondes par battement.
    periode: f64,
    dernieres: Option<Durees>,
}

const LIBRE: u8 = 0;
const EN_ROUTE: u8 = 1;
const ARRIVE: u8 = 2;
const MARQUES: u32 = 2 * ETAPES.len() as u32;

/// Durée de chaque étape, de la fin de la précédente à la sienne. Un GPU qui travaille par tuiles commence une passe
/// avant la fin de celle d'avant : début et fin d'une même passe compteraient deux fois le temps partagé.
fn durees(marques: &[u64], periode: f64) -> Durees {
    let mut avant = marques.first().copied().unwrap_or(0);
    std::array::from_fn(|k| {
        let fin = marques.get(2 * k + 1).copied().unwrap_or(0).max(avant);
        let d = Duration::from_nanos(((fin - avant) as f64 * periode) as u64);
        avant = fin;
        d
    })
}

impl Chrono {
    fn new(p: &Peripherique) -> Option<Self> {
        if !p.fiche().horodatages {
            return None;
        }
        let tampon = |usage| {
            p.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("chronomètre"),
                size: u64::from(MARQUES) * 8,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            marques: p.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("chronomètre"),
                ty: wgpu::QueryType::Timestamp,
                count: MARQUES,
            }),
            resolu: tampon(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            lus: (0..4)
                .map(|_| {
                    (
                        tampon(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
                        Arc::default(),
                    )
                })
                .collect(),
            periode: p.queue.get_timestamp_period().into(),
            dernieres: None,
        })
    }

    /// Début au premier dessin d'une étape, fin au dernier.
    fn marques(
        &self,
        etape: u32,
        premier: bool,
        dernier: bool,
    ) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        (premier || dernier).then(|| wgpu::RenderPassTimestampWrites {
            query_set: &self.marques,
            beginning_of_pass_write_index: premier.then_some(2 * etape),
            end_of_pass_write_index: dernier.then_some(2 * etape + 1),
        })
    }

    fn relever(&mut self) {
        for (t, etat) in &self.lus {
            if etat.load(Ordering::Acquire) != ARRIVE {
                continue;
            }
            if let Ok(v) = t.get_mapped_range(..) {
                let m: Vec<u64> = v
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|c| u64::from_le_bytes(*c))
                    .collect();
                self.dernieres = Some(durees(&m, self.periode));
            }
            t.unmap();
            etat.store(LIBRE, Ordering::Release);
        }
    }

    /// Demande la lecture des marques de cette image. À appeler après son envoi.
    fn demander(&self, rang: usize) {
        let (t, etat) = &self.lus[rang];
        etat.store(EN_ROUTE, Ordering::Release);
        let e = Arc::clone(etat);
        t.map_async(wgpu::MapMode::Read, .., move |r| {
            e.store(if r.is_ok() { ARRIVE } else { LIBRE }, Ordering::Release);
        });
    }
}

/// Textures à la taille de l'image.
struct Cible {
    taille: (u32, u32),
    /// Selon le double de la carte d'ombre à lire.
    g_image: [wgpu::BindGroup; 2],
    /// Distance au sol, plusieurs prises par point, et de quoi garder la plus proche.
    sol: wgpu::TextureView,
    profondeur: wgpu::TextureView,
    /// Faux : aucun sol en triangles dans `sol`.
    sol_present: bool,
    cretes: Cretes,
    lumiere: wgpu::TextureView,
    /// Exposition appliquée à cette image. Celle du tampon d'état sert déjà à la suivante.
    appliquee: wgpu::Buffer,
    halo: Vec<wgpu::TextureView>,
    /// Volume des nuages, air au-dessus et en dessous, à demi-définition.
    volume: [wgpu::TextureView; 3],
    /// Nuages accumulés : l'image d'avant et celle-ci.
    histoire: [wgpu::TextureView; 2],
    /// Celle que cette image écrit.
    neuve: usize,
    g_cumul: [wgpu::BindGroup; 2],
    /// Un par accumulation, puis par cache de lumière.
    g_volume: [[wgpu::BindGroup; 2]; 2],
    /// Points d'image par point calculé des nuages.
    echelle: u32,
    g_compter: wgpu::BindGroup,
    g_locale: wgpu::BindGroup,
    g_reduire: Vec<wgpu::BindGroup>,
    g_agrandir: Vec<wgpu::BindGroup>,
    g_sortie: wgpu::BindGroup,
    /// Image développée, et de quoi l'agrandir. Rien quand elle a la taille de l'écran.
    developpee: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

enum Genre {
    Etoile {
        eclairement: f64,
        exposants: [f64; 3],
    },
    Roche {
        albedo: f64,
        facteur: f64,
        hauteurs: (f64, f64),
        penombre: wgpu::Buffer,
        /// Lueur du corps écran dans son ombre, et la distance pour laquelle elle est calculée [m].
        lueur: Box<[[f32; 4]; 64]>,
        calcule: f64,
    },
    Terre {
        /// Sommets et bases des nuages par région.
        bornes: Vec<bornes::Niveau>,
        /// Demi-grand axe [m].
        rayon: f64,
        atmosphere: Atmosphere,
        nuages: f64,
        villes: f64,
    },
}

/// Prochain numéro de corps.
static NUMEROS: AtomicU64 = AtomicU64::new(0);

struct CorpsGpu {
    /// Le sien, d'une scène à l'autre aussi.
    numero: u64,
    genre: Genre,
    reglages: wgpu::Buffer,
    groupe: wgpu::BindGroup,
    /// Ce que lit son sol en triangles, s'il en a un.
    terrain: Option<wgpu::BindGroup>,
    altitudes: Altitudes,
    /// Demi-grand axe [m].
    rayon: f64,
    /// Cadrage du volume d'air, pour un corps qui en a et d'assez près.
    champ: Option<Champ>,
    /// Un corps peut cacher l'étoile quelque part sur lui.
    ecran: bool,
    /// Où en est l'éclipse. Nul : aucune.
    ombre: Vec3,
    /// Rang de ses archives de tuiles dans la scène : couleur, eau, relief.
    fines: [Option<usize>; 3],
    /// Caméra et direction du Soleil dans son espace unité.
    vue: Vue,
    /// De quoi retrouver la place d'un de ses points dans cette image.
    reprojection: Reprojection,
}

/// Ce que les points de la Terre ont à savoir faire pour une vue. Chaque allure a son programme, sans rien qui n'y serve pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Allure {
    /// Tout : de très loin, pendant une éclipse, ou pour comparer.
    Entiere,
    /// Dans la haute atmosphère ou en grand angle : seul l'air est réglé d'avance.
    Haute,
    /// De l'orbite : aucun nuage proche, et des nuages plats au loin.
    Orbite,
    /// De près : tous les nuages sont en volume.
    Pres,
}
impl Allure {
    /// Valeurs des `override` de `terre.wgsl`.
    const CONSTANTES: [&'static [(&'static str, f64)]; 4] = [
        &[],
        &[("TRAJETS", 0.0), ("ECLIPSES", 0.0)],
        &[("TRAJETS", 0.0), ("ECLIPSES", 0.0), ("PROCHES", 0.0)],
        &[("TRAJETS", 0.0), ("ECLIPSES", 0.0), ("NAPPES", 0.0)],
    ];
    /// Les mêmes quand tout le sol visible a ses tuiles. L'entière sait déjà tout faire.
    const COUVERTES: [&'static [(&'static str, f64)]; 4] = [
        &[("TRAJETS", 0.0), ("ECLIPSES", 0.0), ("SANS_TUILE", 0.0)],
        &[
            ("TRAJETS", 0.0),
            ("ECLIPSES", 0.0),
            ("PROCHES", 0.0),
            ("SANS_TUILE", 0.0),
        ],
        &[
            ("TRAJETS", 0.0),
            ("ECLIPSES", 0.0),
            ("NAPPES", 0.0),
            ("SANS_TUILE", 0.0),
            ("BASE", 0.0),
        ],
        // De près encore, quand aucune tuile de relief ne se fond dans une autre.
        &[
            ("TRAJETS", 0.0),
            ("ECLIPSES", 0.0),
            ("NAPPES", 0.0),
            ("SANS_TUILE", 0.0),
            ("BASE", 0.0),
            ("FONDUS", 0.0),
        ],
    ];
}

/// Une scène copiée sur le GPU. La lâcher rend sa mémoire.
pub struct SceneGpu {
    corps: Vec<CorpsGpu>,
    ciel: wgpu::BindGroup,
    etoiles: wgpu::Buffer,
    nombre: u32,
    /// Points écrits après les étoiles pour cette image.
    points: u32,
    octets: u64,
    fines: Vec<Fines>,
    /// Images préparées, pour l'âge des tuiles.
    image: u64,
    regolithe: Arc<Regolithe>,
}

/// Une image à produire.
pub struct Demande<'a> {
    pub cliche: &'a Cliche,
    pub vers: &'a wgpu::TextureView,
    pub taille: (u32, u32),
    /// Temps écoulé depuis la précédente.
    pub dt: Duration,
    /// Sans rapport avec la précédente : l'exposition se règle tout de suite.
    pub coupe: bool,
}

pub(crate) const RELATIF_CORPS: usize = 6 * 16 + 2 * 16 + 4 * 16 + 3 * 16 + 3 * 16 + 8 * 16;
/// Place de `aplati.w` dans les réglages d’un corps : à qui est le sol en triangles.
/// Hauteur sous laquelle le sol exact est lu [m].
const SOL_EXACT: f64 = 60_000.0;
/// Écart autour de la caméra où l'on cherche le plus haut sol, en tuiles du niveau 16 : un demi-mètre sur la Lune.
const AUTOUR: f64 = 0.01;
const MAILLE_ICI: u64 = RELATIF_CORPS as u64 - 4;

impl Moteur {
    /// `executer` mène la création des programmes : longue la toute première fois, instantanée ensuite.
    pub fn new(
        p: &Peripherique,
        format: wgpu::TextureFormat,
        executer: Executer<'_>,
    ) -> Result<Self, ErreurGpu> {
        p.surveiller(|| Self::creer(p, format, executer))?
    }

    fn creer(
        p: &Peripherique,
        format: wgpu::TextureFormat,
        executer: Executer<'_>,
    ) -> Result<Self, ErreurGpu> {
        use Lien::{Cube, Filtre, Image, Pile, Prises, Stockage, Uniforme, Volume};
        use wgpu::BlendFactor as F;
        let constantes = include_str!("shaders/constantes.wgsl");
        let commun = include_str!("shaders/commun.wgsl");
        let corps = include_str!("shaders/corps.wgsl");
        let cartes = include_str!("shaders/cartes.wgsl");
        let tuiles = include_str!("shaders/tuiles.wgsl");
        let relief = include_str!("shaders/relief.wgsl");
        let tout = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let points = wgpu::ShaderStages::FRAGMENT;
        let mut liens_image: Vec<(u32, Lien)> = (0..)
            .zip([
                Uniforme, Stockage, Prises, Volume, Volume, Volume, Uniforme, Stockage,
            ])
            .collect();
        // `ombrage_lire.wgsl`
        liens_image.extend([(16, Volume), (17, Volume), (18, Uniforme), (19, Volume)]);
        let d_image = disposition_de(p, "image", tout, &liens_image);
        let d_terrain = terrain::disposition_corps(p);
        let terrain = Terrain::new(
            p,
            &d_terrain,
            &[constantes, corps, cartes, tuiles, relief],
            executer,
        )?;
        let d_etoile = disposition(p, "étoile", points, &[Uniforme]);
        let d_roche = disposition(
            p,
            "roche",
            points,
            &[
                Uniforme, Filtre, Image, Image, Uniforme, Uniforme, Stockage, Pile, Pile, Volume, Filtre,
                Cube, Filtre, Pile, Pile,
            ],
        );
        let d_terre = disposition(
            p,
            "terre",
            points | wgpu::ShaderStages::COMPUTE,
            &[
                Uniforme, Uniforme, Image, Image, Image, Filtre, Filtre, Cube, Cube, Cube, Cube, Image,
                Stockage, Pile, Pile, Pile, Volume, Filtre, Cube, Pile, Cube, Filtre, Cube, Volume, Uniforme,
                Volume, Cube, Volume,
            ],
        );
        let d_volume = disposition(p, "volume", points, &[Image, Image, Image, Volume, Uniforme]);
        let d_ciel = disposition(p, "ciel", tout, &[Image, Filtre, Stockage]);
        let d_halo = disposition(p, "halo", points, &[Image, Filtre]);
        let d_sortie = disposition(
            p,
            "sortie",
            points,
            &[Image, Image, Filtre, Uniforme, Stockage, Volume],
        );

        let m_etoile = module(p, "etoile", &SOURCES_ETOILE);
        let m_roche = module(
            p,
            "roche",
            &[&SOURCES_ROCHE[..], &[include_str!("shaders/lisser.wgsl")]].concat(),
        );
        let m_terre = module(p, "terre", &SOURCES_TERRE);
        let lueur = Lueur::new(p, &SOURCES_TERRE.concat(), &d_terre);
        let pres = Pres::new(p, &SOURCES_TERRE.concat(), &d_terre, &lueur.d_lire);
        let ombrage = Ombrage::new(
            p,
            &SOURCES_TERRE.concat(),
            &d_terre,
            [&lueur.d_lire, &pres.d_lire],
        );
        let aerien = Aerien::new(
            p,
            &SOURCES_TERRE.concat(),
            &d_terre,
            [&lueur.d_lire, &pres.d_lire],
            &ombrage,
        );
        let m_cumul = module(
            p,
            "cumul",
            &[
                constantes,
                commun,
                corps,
                tuiles,
                AIR,
                include_str!("shaders/terre_liens.wgsl"),
                include_str!("shaders/cumul.wgsl"),
            ],
        );
        let d_cumul = disposition(p, "cumul", points, &[Image, Image, Image, Uniforme]);
        let m_ciel = module(
            p,
            "ciel",
            &[constantes, commun, include_str!("shaders/ciel.wgsl")],
        );
        let m_mesure = module(p, "mesure", &[include_str!("shaders/mesure.wgsl")]);
        let m_halo = module(p, "halo", &[include_str!("shaders/halo.wgsl")]);
        let m_sortie = module(
            p,
            "sortie",
            &[
                include_str!("shaders/bruit.wgsl"),
                include_str!("shaders/sortie.wgsl"),
            ],
        );
        let m_agrandir = module(
            p,
            "agrandir",
            &[
                include_str!("shaders/bruit.wgsl"),
                include_str!("shaders/agrandir.wgsl"),
            ],
        );
        let d_agrandir = disposition(p, "agrandir", points, &[Image, Uniforme, Filtre]);

        // Le canal alpha garde la part de ciel encore visible.
        let couvrir = melange((F::One, F::OneMinusSrcAlpha), (F::Zero, F::OneMinusSrcAlpha));
        let eteindre = melange((F::Dst, F::Zero), (F::DstAlpha, F::Zero));
        let ajouter = melange((F::One, F::One), (F::Zero, F::One));
        let derriere = melange((F::DstAlpha, F::One), (F::Zero, F::One));
        let agrandir = melange((F::Constant, F::OneMinusConstant), (F::Zero, F::One));
        // Ce que chaque programme demande, puis tous à la fois.
        let mut demandes: Vec<Dessin<'_>> = Vec::new();
        let mut prevoir = |d| {
            demandes.push(d);
            demandes.len() - 1
        };
        fn dessin<'a>(
            module: &'a wgpu::ShaderModule,
            (sommets, points): (&'a str, &'a str),
            dispositions: &[&'a wgpu::BindGroupLayout],
            melange: Option<wgpu::BlendState>,
            format: wgpu::TextureFormat,
        ) -> Dessin<'a> {
            Dessin {
                module,
                sommets,
                points,
                dispositions: dispositions.to_vec(),
                format,
                melange,
                bande: false,
                cibles: 1,
                masque: wgpu::ColorWrites::ALL,
                constantes: &[],
            }
        }
        let corps =
            |module, points, d, m| dessin(module, ("plein_ecran", points), &[&d_image, d], Some(m), LUMIERE);
        let calcul = |entree: &str| {
            p.device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entree),
                    layout: None,
                    module: &m_mesure,
                    entry_point: Some(entree),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                })
        };
        let vide = |taille: usize, usage| p.tampon(&vec![0; taille], usage);
        let image = vide(96, wgpu::BufferUsages::UNIFORM);
        let etat = p.tampon(
            &depart_exposition(),
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let bruit = crate::bruit::niveaux();
        let lissage = Lissage::new(p);
        let l_terre = [&d_image, &d_terre, &d_volume, &pres.d_lire];
        let terre = |sommets, constantes| Dessin {
            constantes,
            ..dessin(&m_terre, (sommets, "ajouter"), &l_terre, Some(ajouter), LUMIERE)
        };
        let etoile = prevoir(corps(&m_etoile, "dessiner", &d_etoile, couvrir));
        let roche = prevoir(corps(&m_roche, "dessiner", &d_roche, couvrir));
        let l_roche = [&d_image, &d_roche, &lissage.d];
        let roche_lisser = prevoir(dessin(
            &m_roche,
            ("plein_ecran", "lisser"),
            &l_roche,
            None,
            LUMIERE,
        ));
        let roche_poser = prevoir(dessin(
            &m_roche,
            ("plein_ecran", "poser_lisse"),
            &l_roche,
            Some(couvrir),
            LUMIERE,
        ));
        let terre_eteindre = prevoir(dessin(
            &m_terre,
            ("plein_ecran", "eteindre"),
            &l_terre,
            Some(eteindre),
            LUMIERE,
        ));
        let terre_ajouter = Allure::CONSTANTES.map(|c| prevoir(terre("plein_ecran", c)));
        let terre_couverte = Allure::COUVERTES.map(|c| prevoir(terre("plein_ecran", c)));
        let terre_seconde = [
            &[("SECONDE", 1.0)][..],
            &[
                ("SECONDE", 1.0),
                ("TRAJETS", 0.0),
                ("ECLIPSES", 0.0),
                ("SANS_TUILE", 0.0),
            ],
        ]
        .map(|c| prevoir(terre("couvrir_les_cretes", c)));
        let l_nuages = [&d_image, &d_terre, &lueur.d_lire, &pres.d_lire];
        let nuager = Allure::CONSTANTES.map(|constantes| {
            prevoir(Dessin {
                cibles: 3,
                constantes,
                ..dessin(&m_terre, ("plein_ecran", "nuager"), &l_nuages, None, LUMIERE)
            })
        });
        let l_cumul = [&d_image, &d_terre, &d_cumul];
        let cumuler = prevoir(dessin(
            &m_cumul,
            ("plein_ecran", "cumuler"),
            &l_cumul,
            None,
            LUMIERE,
        ));
        let voie = prevoir(corps(&m_ciel, "voie_lactee", &d_ciel, derriere));
        let etoiles = prevoir(Dessin {
            bande: true,
            ..dessin(
                &m_ciel,
                ("poser", "briller"),
                &[&d_image, &d_ciel],
                Some(derriere),
                LUMIERE,
            )
        });
        let halo_reduire = prevoir(dessin(&m_halo, ("ecran", "reduire"), &[&d_halo], None, LUMIERE));
        let halo_agrandir = prevoir(dessin(
            &m_halo,
            ("ecran", "agrandir"),
            &[&d_halo],
            Some(agrandir),
            LUMIERE,
        ));
        let sortie = prevoir(dessin(
            &m_sortie,
            ("ecran", "afficher"),
            &[&d_sortie],
            None,
            format,
        ));
        let developper = prevoir(dessin(
            &m_sortie,
            ("ecran", "ranger"),
            &[&d_sortie],
            None,
            DEVELOPPEE,
        ));
        let grandir = prevoir(dessin(
            &m_agrandir,
            ("ecran", "agrandir"),
            &[&d_agrandir],
            None,
            format,
        ));
        let faits = creer_tous(p, executer, &demandes, |d| programme(p, d))?;
        drop(demandes);
        let fait = |i: usize| faits[i].clone();
        Ok(Self {
            etoile: fait(etoile),
            roche: fait(roche),
            roche_lisser: fait(roche_lisser),
            roche_poser: fait(roche_poser),
            lissage,
            terre_eteindre: fait(terre_eteindre),
            terre_ajouter: terre_ajouter.map(fait),
            terre_couverte: terre_couverte.map(fait),
            tri: Tri::new(p),
            terre_seconde: terre_seconde.map(fait),
            nuager: nuager.map(fait),
            cumuler: fait(cumuler),
            d_cumul,
            reprise: vide(80, wgpu::BufferUsages::UNIFORM),
            precedente: None,
            rang: 0,
            nuit: 1.0,
            d_volume,
            lueur,
            pres,
            aerien,
            ombrage,
            locale: Locale::new(p),
            voie: fait(voie),
            etoiles: fait(etoiles),
            effets: Effets::default(),
            halo_reduire: fait(halo_reduire),
            halo_agrandir: fait(halo_agrandir),
            sortie: fait(sortie),
            developper: fait(developper),
            agrandir: fait(grandir),
            d_agrandir,
            r_agrandir: vide(16, wgpu::BufferUsages::UNIFORM),
            compter: calcul("compter"),
            adapter: calcul("adapter"),
            casiers: vide(176 * 4, wgpu::BufferUsages::STORAGE),
            etat,
            reglage: vide(16, wgpu::BufferUsages::UNIFORM),
            r_sortie: vide(16, wgpu::BufferUsages::UNIFORM),
            image,
            d_image,
            terrain,
            atelier: Arc::new(Atelier {
                d_etoile,
                d_roche,
                d_terre,
                d_terrain,
                d_ciel,
                lisse: lisse(p),
                carte: p.device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("carte"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..Default::default()
                }),
                pentes: envoyer_pile(
                    p,
                    "pentes du régolithe",
                    (crate::bruit::COTE, crate::regolithe::TRANCHES),
                    &crate::regolithe::pentes(bruit.first().map_or(&[], Vec::as_slice)),
                ),
                regolithe: Arc::new(Regolithe::new(bruit.first().map_or(&[], Vec::as_slice))),
                net: p.device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("net"),
                    ..Default::default()
                }),
                bruit: envoyer_volume(
                    p,
                    "bruit",
                    (crate::bruit::COTE, crate::bruit::COTE),
                    wgpu::TextureFormat::Rgba8Snorm,
                    &signes(&bruit),
                ),
                bruit_du_sol: envoyer_volume(
                    p,
                    "bruit du sol",
                    (crate::bruit::COTE, crate::bruit::COTE),
                    wgpu::TextureFormat::Rgba8Snorm,
                    &crate::bruit::avec_pentes(&bruit),
                ),
                repete: p.device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("bout à bout"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    address_mode_w: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                }),
            }),
            d_halo,
            d_sortie,
            cible: None,
            chrono: Chrono::new(p),
            canaux: None,
        })
    }

    pub fn atelier(&self) -> &Arc<Atelier> {
        &self.atelier
    }

    /// `agrandie` : l'image est plus petite que l'écran.
    fn preparer_cible(&mut self, p: &Peripherique, taille: (u32, u32), agrandie: bool) {
        let echelle = self.effets.maille_nuages.clamp(1, 4);
        if self
            .cible
            .as_ref()
            .is_some_and(|c| c.taille == taille && c.echelle == echelle && c.developpee.is_some() == agrandie)
        {
            return;
        }
        self.precedente = None;
        let texture_en = |format: wgpu::TextureFormat, l: u32, h: u32| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("lumière"),
                    size: wgpu::Extent3d {
                        width: l.max(1),
                        height: h.max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let texture = |l, h| texture_en(LUMIERE, l, h);
        let lumiere = texture(taille.0, taille.1);
        let developpee = agrandie.then(|| {
            let v = texture_en(DEVELOPPEE, taille.0, taille.1);
            let g = groupe(
                p,
                &self.d_agrandir,
                &[
                    image(&v),
                    self.r_agrandir.as_entire_binding(),
                    wgpu::BindingResource::Sampler(&self.atelier.lisse),
                ],
            );
            (v, g)
        });
        let prises = |format, usage| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("sol"),
                    size: wgpu::Extent3d {
                        width: taille.0,
                        height: taille.1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: terrain::PRISES,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let sol = prises(terrain::DISTANCE, wgpu::TextureUsages::TEXTURE_BINDING);
        let cretes = self.tri.pour(p, taille, &sol);
        let halo: Vec<_> = (1..=NIVEAUX_HALO)
            .map(|n| texture(taille.0 >> n, taille.1 >> n))
            .collect();
        let volume = [(); 3].map(|()| texture(taille.0.div_ceil(echelle), taille.1.div_ceil(echelle)));
        let histoire = [(); 2].map(|()| texture(taille.0, taille.1));
        let filtre = || wgpu::BindingResource::Sampler(&self.atelier.lisse);
        let lit = |v: &wgpu::TextureView| groupe(p, &self.d_halo, &[image(v), filtre()]);
        self.cible = Some(Cible {
            g_image: self.ombrage.vues().map(|[pres, loin, large]| {
                let mut liens: Vec<_> = (0..)
                    .zip([
                        self.image.as_entire_binding(),
                        self.etat.as_entire_binding(),
                        image(&sol),
                        image(&self.aerien.vues[0]),
                        image(&self.aerien.vues[1]),
                        image(&self.aerien.vues[2]),
                        self.aerien.champ.as_entire_binding(),
                        cretes.liste.as_entire_binding(),
                    ])
                    .collect();
                liens.extend([
                    (16, image(pres)),
                    (17, image(loin)),
                    (18, self.ombrage.boite.as_entire_binding()),
                    (19, image(large)),
                ]);
                groupe_de(p, &self.d_image, &liens)
            }),
            cretes,
            profondeur: prises(wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty()),
            sol,
            sol_present: true,
            g_locale: self.locale.groupe(p, &lumiere),
            g_compter: groupe(
                p,
                &self.compter.get_bind_group_layout(0),
                &[
                    image(&lumiere),
                    self.casiers.as_entire_binding(),
                    self.etat.as_entire_binding(),
                ],
            ),
            g_reduire: std::iter::once(&lumiere)
                .chain(&halo)
                .take(halo.len())
                .map(lit)
                .collect(),
            g_agrandir: halo.iter().skip(1).map(lit).collect(),
            g_sortie: groupe(
                p,
                &self.d_sortie,
                &[
                    image(&lumiere),
                    image(&halo[0]),
                    filtre(),
                    self.r_sortie.as_entire_binding(),
                    self.etat.as_entire_binding(),
                    image(&self.locale.vue),
                ],
            ),
            developpee,
            appliquee: p.tampon(&[0; 16], wgpu::BufferUsages::COPY_SRC),
            taille,
            g_volume: histoire.each_ref().map(|h| {
                self.lueur.caches().map(|(vue, boite)| {
                    let (b, c) = (image(&volume[1]), image(&volume[2]));
                    groupe(
                        p,
                        &self.d_volume,
                        &[image(h), b, c, image(vue), boite.as_entire_binding()],
                    )
                })
            }),
            // Écrire l'une demande de lire l'autre.
            g_cumul: [1, 0].map(|autre| {
                groupe(
                    p,
                    &self.d_cumul,
                    &[
                        image(&volume[0]),
                        image(&volume[2]),
                        image(&histoire[autre]),
                        self.reprise.as_entire_binding(),
                    ],
                )
            }),
            histoire,
            neuve: 0,
            echelle,
            volume,
            lumiere,
            halo,
        });
    }

    /// Prépare les commandes d'une image. L'appelant les soumet, seul ou avec d'autres.
    pub fn dessiner(
        &mut self,
        p: &Peripherique,
        scene: &mut SceneGpu,
        d: &Demande<'_>,
    ) -> Result<(), ErreurGpu> {
        p.surveiller(|| self.encoder(p, scene, d))
    }

    /// Image noire, en attendant une scène.
    pub fn vider(&self, p: &Peripherique, vers: &wgpu::TextureView) -> Result<(), ErreurGpu> {
        p.surveiller(|| {
            let mut e = p
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            drop(self.passe(
                &mut e,
                3,
                (false, false),
                vers,
                wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            ));
            p.queue.submit([e.finish()]);
        })
    }

    fn encoder(&mut self, p: &Peripherique, scene: &mut SceneGpu, d: &Demande<'_>) {
        let ecran = (d.taille.0.max(1), d.taille.1.max(1));
        let taille = self.effets.taille(ecran);
        self.preparer_cible(p, taille, taille != ecran);
        let [a, b, c, e] = [taille.0, taille.1, ecran.0, ecran.1].map(f64::from);
        p.queue.write_buffer(&self.r_agrandir, 0, &octets(&[a, b, c, e]));
        let proj = Projection::new(d.cliche, taille.0, taille.1);
        let lots = scene.preparer(p, d.cliche, &proj);
        // Une tuile entre dans la grille avant sa cuisson, qui la relit, et le tout avant le premier dessin.
        let mut cuissons = Vec::new();
        for l in &lots {
            let c = &scene.corps[l.corps];
            let (Some(_), Some(f)) = (&c.terrain, c.fines[2].and_then(|f| scene.fines.get_mut(f))) else {
                continue;
            };
            let tuiles: Vec<_> = f
                .a_cuire(c.vue.soleil, d.coupe)
                .into_iter()
                .map(|(cle, couche, tout)| Cuisson {
                    cle,
                    couche,
                    tout,
                    vues: (0..NIVEAUX as u32)
                        .filter_map(|n| f.vue_horizon(couche, n))
                        .collect(),
                })
                .collect();
            cuissons.push((l.corps, tuiles));
        }
        for f in &mut scene.fines {
            f.avancer(p, d.dt.as_secs_f32(), d.coupe);
        }
        // Les horizons font partie de l'image : le chronomètre part avec le premier.
        let mut commence = false;
        for (i, tuiles) in cuissons {
            if let Some(corps) = scene.corps[i].terrain.as_ref().filter(|_| !tuiles.is_empty()) {
                let marque = self.chrono.as_ref().and_then(|c| c.marques(0, !commence, false));
                self.terrain.cuire(p, corps, &tuiles, marque);
                commence = true;
            }
        }
        // Sous un ciel, l'œil lit à la fois l'ombre et le clair. Dans l'espace et sur la Lune, une ombre est noire.
        let ouvertes = lots
            .iter()
            .map(|l| &scene.corps[l.corps])
            .find_map(|c| match &c.genre {
                Genre::Terre { rayon, .. } => Some((c.vue.o.norme() - 1.0) * rayon),
                _ => None,
            })
            .map_or(0.0, |altitude| {
                let [bas, haut] = OUVERTURE;
                f64::from(self.effets.ombres_ouvertes) * ((haut - altitude) / (haut - bas)).clamp(0.0, 1.0)
            });
        p.queue.write_buffer(
            &self.r_sortie,
            0,
            &octets(&[
                if self.effets.halo { DISPERSION } else { 0.0 },
                self.effets.contraste.into(),
                self.effets.couleur.into(),
                ouvertes,
            ]),
        );

        let commence = self.sol(p, scene, &lots, d.cliche, &proj, !commence) || commence;
        let commence = self.lisser(p, scene, &lots, d, &proj, !commence) || commence;
        // Le cache de lumière des nuages d'abord : entier après une coupe, sinon une tranche par image.
        let terre = lots
            .iter()
            .map(|l| &scene.corps[l.corps])
            .rfind(|c| matches!(c.genre, Genre::Terre { .. }))
            .filter(|_| self.effets.nuages);
        self.nuit = lots
            .iter()
            .map(|l| &scene.corps[l.corps])
            .rfind(|c| matches!(c.genre, Genre::Terre { .. }))
            .map_or(1.0, |c| air_sombre(c.vue));
        let mut cuisson = terre.and_then(|c| self.lueur.preparer(p, c.vue, d.coupe));
        let proche = terre.and_then(|c| match &c.genre {
            Genre::Terre { bornes, rayon, .. } if self.effets.pas_nuages > 0 => {
                Some((c.vue, *rayon, bornes.as_slice()))
            }
            _ => None,
        });
        let mut travaux = self.pres.preparer(p, proche, d.coupe);
        let sous_l_air = lots
            .iter()
            .map(|l| &scene.corps[l.corps])
            .rfind(|c| matches!(c.genre, Genre::Terre { .. }))
            .filter(|c| self.effets.air && c.champ.is_some());
        let aerien = sous_l_air.filter(|_| self.effets.air_par_point == 0);
        let nuages_dans_l_air = self.effets.nuages && self.effets.ombres_air && self.effets.pas_nuages > 0;
        let ombres = nuages_dans_l_air || (self.effets.ombres_air && self.effets.relief);
        // Le sol lit la même carte, même quand l'air s'en passe ou se calcule point par point.
        let ciel = self.effets.nuages
            && self.effets.pas_nuages > 0
            && (self.effets.ombres_air || self.effets.ombres_nuages);
        let eclaires = sous_l_air
            .filter(|_| ombres || ciel)
            .and_then(|c| match &c.genre {
                Genre::Terre { rayon, .. } => Some((c.vue, *rayon)),
                _ => None,
            });
        let mut bandes = self.ombrage.preparer(
            p,
            eclaires,
            (ciel, self.pres.etendue()),
            self.effets.relief && self.effets.ombres_relief && self.effets.ombres_air,
            d.coupe,
        );
        self.aerien
            .regler(p, aerien.and_then(|c| c.champ), self.effets.air_par_point, ombres);
        let vue = lots
            .iter()
            .rfind(|l| matches!(scene.corps[l.corps].genre, Genre::Terre { .. }))
            .map(|l| &scene.corps[l.corps])
            .map(|c| (c.reprojection, c.vue.soleil));
        if d.coupe {
            self.precedente = None;
            // Rien de la vue d'avant : reprise d'une autre exposition, la même vue finissait à un niveau près, tantôt l'un, tantôt l'autre.
            p.queue.write_buffer(&self.etat, 0, &depart_exposition());
            // Un cycle entier de la trame : la première image montrée est déjà nette.
            let cycle = self
                .cible
                .as_ref()
                .map_or(1, |c| (c.echelle * c.echelle) as usize);
            for i in 0..REPRISES.max(cycle + 3) {
                self.reprendre(p, d, &proj, vue);
                self.regler(p, d, true);
                let mut e = p
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                if let (Some(k), Some(c)) = (cuisson.take(), terre) {
                    self.lueur.cuire(&mut e, &c.groupe, k, None);
                }
                if let Some(c) = terre {
                    let travaux = std::mem::take(&mut travaux);
                    self.pres
                        .cuire(&mut e, &c.groupe, self.lueur.lire(), &travaux, None);
                }
                // Après les nuages : ils font de l'ombre dans l'air.
                if let Some(c) = aerien.filter(|_| i == 0) {
                    let bandes = std::mem::take(&mut bandes);
                    self.air(&mut e, c, &bandes, None);
                }
                self.nuages(&mut e, scene, &lots, &proj, false);
                // L'exposition se règle vite ; les nuages demandent quelques images de plus.
                if i < REPRISES {
                    self.corps(&mut e, scene, &lots, &proj, false);
                    self.mesurer(p, &mut e);
                    self.accommoder(p, &mut e);
                }
                p.queue.submit([e.finish()]);
            }
        }
        self.reprendre(p, d, &proj, vue);
        self.regler(p, d, false);
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        // Le chronomètre part à la première passe, quelle qu'elle soit. Un volume proche se déclare prêt avant d'être calculé :
        // l'air, qui le lit, vient donc après lui.
        let mut commence = commence;
        if let (Some(k), Some(c)) = (cuisson, terre) {
            let marques = self.depart(&mut commence);
            self.lueur.cuire(&mut e, &c.groupe, k, marques);
        }
        if let Some(c) = terre.filter(|_| !travaux.is_empty()) {
            let marques = self.depart(&mut commence);
            self.pres
                .cuire(&mut e, &c.groupe, self.lueur.lire(), &travaux, marques);
        }
        if let Some(c) = aerien {
            let marques = self.depart(&mut commence);
            self.air(&mut e, c, &bandes, marques);
        }
        let nuages = self.nuages(&mut e, scene, &lots, &proj, !commence);
        self.corps(&mut e, scene, &lots, &proj, !commence && !nuages);
        self.mesurer(p, &mut e);
        // Avant le ciel : une étoile près du bord de la Terre n'en change pas la clarté.
        if let Some(c) = self.cible.as_ref().filter(|_| ouvertes > 0.0) {
            self.locale.mesurer(&mut e, &c.g_locale, c.taille);
        }
        self.ciel(&mut e, scene);
        if let Some(c) = &self.cible {
            e.copy_buffer_to_buffer(&self.etat, 0, &c.appliquee, 0, 16);
        }
        self.accommoder(p, &mut e);
        self.halo(&mut e);
        self.sortir(&mut e, d.vers);
        self.noter(&mut e, p, scene, &lots);
        if let Some(c) = &mut self.chrono {
            c.relever();
        }
        let libre = self.chrono.as_ref().and_then(|c| {
            let rang = c.lus.iter().position(|l| l.1.load(Ordering::Acquire) == LIBRE)?;
            e.resolve_query_set(&c.marques, 0..MARQUES, &c.resolu, 0);
            e.copy_buffer_to_buffer(&c.resolu, 0, &c.lus[rang].0, 0, u64::from(MARQUES) * 8);
            Some((c, rang))
        });
        p.queue.submit([e.finish()]);
        if let Some((c, rang)) = libre {
            c.demander(rang);
        }
    }

    /// L'ombre des nuages, puis l'air qui la lit.
    fn air(
        &self,
        e: &mut wgpu::CommandEncoder,
        c: &CorpsGpu,
        bandes: &[ombrage::Travail],
        mut marques: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let nuages = [self.lueur.lire(), self.pres.lire()];
        if !bandes.is_empty() {
            self.ombrage.cuire(e, &c.groupe, nuages, bandes, marques.take());
        }
        self.aerien.cuire(e, &c.groupe, nuages, &self.ombrage, marques);
    }

    /// Prépare la prochaine accumulation des nuages : décalage des points calculés, et vue de l'image d'avant.
    fn reprendre(
        &mut self,
        p: &Peripherique,
        d: &Demande<'_>,
        proj: &Projection,
        vue: Option<(Reprojection, Vec3)>,
    ) {
        let (avant, soleil, faites) = self.precedente.unwrap_or((Reprojection::default(), Vec3::NUL, 0));
        self.rang = if faites == 0 { 0 } else { self.rang.wrapping_add(1) };
        self.ecrire_image(p, d, proj);
        // Vue arrêtée, le grain s'efface tant que la lumière ne tourne pas. Au total, elle a au plus un quart de degré de retard.
        let tour = self.cible.as_ref().map_or(1, |c| c.echelle * c.echelle);
        let (immobile, plancher) = vue.map_or((false, SUITE), |(r, s)| {
            let vite = (s - soleil).norme() * f64::from(tour) / RETARD_LUMIERE;
            (
                r.bouge(&avant, proj.focale) < IMMOBILE,
                vite.clamp(SUITE_ARRETEE, SUITE),
            )
        });
        let v = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        let [a, b, c] = avant.lignes;
        let l = [
            v(a, 0.0),
            v(b, 0.0),
            v(c, 0.0),
            v(vue.map_or(Vec3::NUL, |n| n.0.o - avant.o), f64::from(faites)),
            [
                avant.reference.0,
                avant.reference.1,
                plancher,
                self.pres.partage(),
            ],
        ];
        p.queue.write_buffer(&self.reprise, 0, &octets(l.as_flattened()));
        // En mouvement, l'histoire ancienne ne compte plus : l'arrêt repart d'un compte court.
        let assez = if immobile { 64 * tour } else { 64 };
        self.precedente = vue.map(|(r, s)| (r, s, (faites + 1).min(assez)));
        if let Some(c) = &mut self.cible {
            c.neuve = 1 - c.neuve;
        }
    }

    fn ecrire_image(&self, p: &Peripherique, d: &Demande<'_>, proj: &Projection) {
        let [droite, haut, arriere] = proj.axes.0;
        let b = d.cliche.beta;
        let echelle = f64::from(self.cible.as_ref().map_or(1, |c| c.echelle));
        // Le point calculé tremble un peu dans le sien : les bords restent lisses.
        let cote = self.cible.as_ref().map_or(1, |c| c.echelle);
        let (x, y) = trame(self.rang, cote);
        let tremble = |k: f64| 0.6 * ((f64::from(self.rang / (cote * cote)) + 1.0) * k).fract() - 0.3;
        let v = [
            [proj.largeur, proj.hauteur, proj.focale, d.cliche.annees],
            [
                droite.x,
                droite.y,
                droite.z,
                f64::from(if self.effets.etoiles { CIEL_VISIBLE } else { 0.0 }) * self.nuit,
            ],
            [haut.x, haut.y, haut.z, f64::from(self.effets.bits())],
            [arriere.x, arriere.y, arriere.z, f64::from(self.effets.pas_nuages)],
            [b.x, b.y, b.z, DISPERSION],
            [
                f64::from(x) + 0.5 - 0.5 * echelle + tremble(0.754_877_666),
                f64::from(y) + 0.5 - 0.5 * echelle + tremble(0.569_840_291),
                echelle,
                f64::from(rang_tire(self.rang, cote)),
            ],
        ];
        p.queue.write_buffer(&self.image, 0, &octets(v.as_flattened()));
    }

    fn regler(&self, p: &Peripherique, d: &Demande<'_>, immediat: bool) {
        let v = [
            d.dt.as_secs_f64().min(1.0),
            d.cliche.correction,
            f64::from(u8::from(immediat)),
            // Points comptés : un sur quatre.
            self.cible.as_ref().map_or(1.0, |c| {
                f64::from(c.taille.0.div_ceil(2)) * f64::from(c.taille.1.div_ceil(2))
            }),
        ];
        p.queue.write_buffer(&self.reglage, 0, &octets(&v));
    }

    fn passe<'e>(
        &self,
        e: &'e mut wgpu::CommandEncoder,
        etape: u32,
        (premier, dernier): (bool, bool),
        vers: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) -> wgpu::RenderPass<'e> {
        e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(ETAPES[etape as usize]),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: vers,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            timestamp_writes: self
                .chrono
                .as_ref()
                .and_then(|c| c.marques(etape, premier, dernier)),
            ..Default::default()
        })
    }

    /// Distance au sol, avant tout ce qui la lit : nuages, air, lumière. Rend vrai si le chronomètre est parti.
    fn sol(
        &mut self,
        p: &Peripherique,
        scene: &SceneGpu,
        lots: &[Lot],
        cliche: &Cliche,
        proj: &Projection,
        premier: bool,
    ) -> bool {
        let lot = lots
            .iter()
            .rfind(|l| scene.corps[l.corps].terrain.is_some())
            .filter(|_| self.effets.relief);
        let detail = |c: &CorpsGpu| {
            self.effets.detail_lune && matches!(c.genre, Genre::Roche { .. }) && c.fines[2].is_some()
        };
        let parcelles = lot.map_or(0, |l| {
            let c = &scene.corps[l.corps];
            let dernier = c.fines[2]
                .and_then(|f| scene.fines[f].present())
                .unwrap_or(PREMIER_NIVEAU_FIN);
            let sonder = |lieu: Lieu, n: Vec3, demi: f64| {
                let bloc = scene.regolithe.plus_haut_bloc(lieu, demi) * c.rayon;
                Some((scene.hauteur_en(l.corps, lieu, n)?, bloc))
            };
            self.terrain.preparer(
                p,
                (&cliche.corps[l.corps], proj),
                &c.altitudes,
                dernier,
                detail(c).then_some(&sonder),
                (c.numero, c.fines[2].map(|f| &scene.fines[f])),
            )
        });
        for l in lots {
            let c = &scene.corps[l.corps];
            let sien = parcelles > 0 && lot.is_some_and(|s| s.corps == l.corps);
            let etat = f64::from(u8::from(sien)) * if detail(c) { 2.0 } else { 1.0 };
            p.queue.write_buffer(&c.reglages, MAILLE_ICI, &octets(&[etat]));
        }
        let Some(c) = &mut self.cible else { return false };
        if parcelles == 0 && !c.sol_present {
            return false;
        }
        c.sol_present = parcelles > 0;
        let Some(c) = &self.cible else { return false };
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let lie = lot
            .filter(|_| parcelles > 0)
            .and_then(|l| scene.corps[l.corps].terrain.as_ref());
        let mut commence = !premier;
        if let Some(corps) = lie.filter(|_| self.terrain.a_calculer()) {
            self.terrain.calculer(&mut e, corps, self.depart(&mut commence));
        }
        {
            let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sol en triangles"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &c.sol,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &c.profondeur,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: self.chrono.as_ref().and_then(|c| c.marques(0, !commence, false)),
                ..Default::default()
            });
            if let Some(corps) = lie {
                self.terrain.dessiner(&mut r, corps);
            }
        }
        if parcelles > 0 {
            self.tri.trier(&mut e, &c.cretes);
        }
        p.queue.submit([e.finish()]);
        true
    }

    /// Le sol sans air de cette image, réuni aux précédentes. Rend vrai si le chronomètre est parti.
    fn lisser(
        &mut self,
        p: &Peripherique,
        scene: &SceneGpu,
        lots: &[Lot],
        d: &Demande<'_>,
        proj: &Projection,
        premier: bool,
    ) -> bool {
        let lot = lots
            .iter()
            .rfind(|l| scene.corps[l.corps].terrain.is_some())
            .filter(|l| {
                let present = self.cible.as_ref().is_some_and(|c| c.sol_present);
                present && matches!(scene.corps[l.corps].genre, Genre::Roche { .. })
            });
        let sujet = lot.map(|l| {
            let c = &scene.corps[l.corps];
            Sujet {
                numero: c.numero,
                reprojection: c.reprojection,
                soleil: c.vue.soleil,
                ombre: c.ombre,
                tuiles: c.fines.iter().flatten().map(|&f| scene.fines[f].revision).sum(),
            }
        });
        let taille = (proj.largeur as u32, proj.hauteur as u32);
        self.lissage
            .preparer(p, &self.atelier.lisse, taille, sujet, d.coupe);
        let (Some(l), Some(c), Some((vers, avant))) = (lot, &self.cible, self.lissage.ecrire()) else {
            return false;
        };
        self.ecrire_image(p, d, proj);
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let noir = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
            let mut r = self.passe(&mut e, 0, (premier, false), vers, noir);
            let (x, y, largeur, hauteur) = l.rectangle;
            r.set_scissor_rect(x, y, largeur, hauteur);
            r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
            r.set_bind_group(1, &scene.corps[l.corps].groupe, &[]);
            r.set_bind_group(2, avant, &[]);
            r.set_pipeline(&self.roche_lisser);
            r.draw(0..3, 0..1);
        }
        p.queue.submit([e.finish()]);
        true
    }

    fn allure(&self, c: &CorpsGpu, proj: &Projection) -> Allure {
        let e = &self.effets;
        let Some(champ) = c.champ.filter(|_| !c.ecran && (!e.air || e.air_par_point == 0)) else {
            return Allure::Entiere;
        };
        // Un point de l'image au plus loin que porte le regard : au-delà de l'horizon, le plus haut nuage. En deçà de 0,6 fois
        // `VOLUME_MAX` (`terre.wgsl`), aucun nuage plat ne se mêle au volume.
        let point = (champ.horizon() + 0.08) / proj.focale;
        if e.pas_nuages > 0 && point < 0.6 * 5.0e-4 {
            Allure::Pres
        } else if matches!(c.genre, Genre::Terre { rayon, .. } if (champ.rayon() - 1.0) * rayon > crate::pres::JAMAIS)
        {
            Allure::Orbite
        } else {
            Allure::Haute
        }
    }

    /// Mémoire graphique du moteur [octets], en plus de celle des scènes : volumes des nuages et de l'air, puis images de
    /// travail à la taille courante.
    pub fn octets(&self) -> u64 {
        let cible = self.cible.as_ref().map_or(0, |c| {
            // Plusieurs vues peuvent montrer la même texture : chacune compte une fois.
            let mut vues: Vec<&wgpu::Texture> = Vec::new();
            let canaux = self.canaux.as_ref().and_then(|c| c.images.as_ref());
            for v in [&c.sol, &c.profondeur, &c.lumiere]
                .into_iter()
                .chain(canaux.into_iter().flatten())
                .chain(&c.halo)
                .chain(&c.volume)
                .chain(&c.histoire)
            {
                if !vues.contains(&v.texture()) {
                    vues.push(v.texture());
                }
            }
            vues.into_iter().map(poids).sum()
        });
        Pres::octets()
            + Lueur::octets()
            + Aerien::octets()
            + Ombrage::octets()
            + self.terrain.octets()
            + self.lissage.octets()
            + cible
    }

    /// Marque de départ du chronomètre, pour la première passe de l'image seulement.
    fn depart(&self, commence: &mut bool) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        if std::mem::replace(commence, true) {
            return None;
        }
        self.chrono.as_ref().map(|c| wgpu::ComputePassTimestampWrites {
            query_set: &c.marques,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: None,
        })
    }

    /// Air et nuages à demi-définition, puis leur accumulation. Rend faux si rien n'est à faire.
    fn nuages(
        &self,
        e: &mut wgpu::CommandEncoder,
        scene: &SceneGpu,
        lots: &[Lot],
        proj: &Projection,
        premier: bool,
    ) -> bool {
        let Some(c) = &self.cible else { return false };
        let Some(l) = lots
            .iter()
            .rfind(|l| matches!(scene.corps[l.corps].genre, Genre::Terre { .. }))
        else {
            return false;
        };
        let attache = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })
        };
        let (x, y, largeur, hauteur) = l.rectangle;
        {
            let cibles = c.volume.each_ref().map(attache);
            let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("air et nuages"),
                color_attachments: &cibles,
                timestamp_writes: self.chrono.as_ref().and_then(|c| c.marques(0, premier, false)),
                ..Default::default()
            });
            let k = c.echelle;
            // Un point de plus de chaque côté : le décalage et la lecture entre points y puisent.
            let borne = |v: u32, t: u32| v.min(t.div_ceil(k));
            let (x0, y0) = ((x / k).saturating_sub(1), (y / k).saturating_sub(1));
            let x1 = borne((x + largeur).div_ceil(k) + 1, c.taille.0);
            let y1 = borne((y + hauteur).div_ceil(k) + 1, c.taille.1);
            r.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
            r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
            r.set_bind_group(1, &scene.corps[l.corps].groupe, &[]);
            r.set_bind_group(2, self.lueur.lire(), &[]);
            r.set_bind_group(3, self.pres.lire(), &[]);
            r.set_pipeline(&self.nuager[self.allure(&scene.corps[l.corps], proj) as usize]);
            r.draw(0..3, 0..1);
        }
        let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("cumul des nuages"),
            color_attachments: &[attache(&c.histoire[c.neuve])],
            ..Default::default()
        });
        r.set_scissor_rect(x, y, largeur, hauteur);
        r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
        r.set_bind_group(1, &scene.corps[l.corps].groupe, &[]);
        r.set_bind_group(2, &c.g_cumul[c.neuve], &[]);
        r.set_pipeline(&self.cumuler);
        r.draw(0..3, 0..1);
        true
    }

    /// `premier` : rien n'a encore été chronométré dans cette image.
    fn corps(
        &self,
        e: &mut wgpu::CommandEncoder,
        scene: &SceneGpu,
        lots: &[Lot],
        proj: &Projection,
        premier: bool,
    ) {
        let Some(c) = &self.cible else { return };
        let vide = wgpu::LoadOp::Clear(wgpu::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        });
        let mut r = self.passe(e, 0, (premier, true), &c.lumiere, vide);
        r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
        let volume = &c.g_volume[c.neuve][self.lueur.avant()];
        let carres = c.sol_present.then_some(&c.cretes.appel);
        r.set_bind_group(3, self.pres.lire(), &[]);
        for l in lots {
            let c = &scene.corps[l.corps];
            let (x, y, largeur, hauteur) = l.rectangle;
            r.set_scissor_rect(x, y, largeur, hauteur);
            r.set_bind_group(1, &c.groupe, &[]);
            let lisse = self.lissage.lire(c.numero);
            r.set_bind_group(2, lisse.unwrap_or(volume), &[]);
            let programmes: &[_] = match c.genre {
                Genre::Etoile { .. } => &[&self.etoile],
                Genre::Roche { .. } if lisse.is_some() => &[&self.roche_poser],
                Genre::Roche { .. } => &[&self.roche],
                Genre::Terre { .. } => &[&self.terre_eteindre],
            };
            for q in programmes {
                r.set_pipeline(q);
                r.draw(0..3, 0..1);
            }
            if !matches!(c.genre, Genre::Terre { .. }) {
                continue;
            }
            let allure = self.allure(c, proj);
            let couverte = allure != Allure::Entiere
                && c.fines
                    .iter()
                    .all(|f| f.is_some_and(|f| scene.fines[f].partout()));
            let calme = !c.fines[2].is_some_and(|f| scene.fines[f].en_fondu());
            r.set_pipeline(match allure as usize {
                3 if couverte && calme => &self.terre_couverte[3],
                a @ 1.. if couverte => &self.terre_couverte[a - 1],
                a => &self.terre_ajouter[a],
            });
            r.draw(0..3, 0..1);
            // Là seulement où une crête laisse voir un second sol.
            if let Some(appel) = carres {
                r.set_pipeline(&self.terre_seconde[usize::from(couverte)]);
                r.draw_indirect(appel, 0);
            }
        }
    }

    fn mesurer(&self, _p: &Peripherique, e: &mut wgpu::CommandEncoder) {
        let Some(c) = &self.cible else { return };
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        q.set_pipeline(&self.compter);
        q.set_bind_group(0, &c.g_compter, &[]);
        // Un point sur deux de chaque côté, par carrés de trente-deux : `mesure.wgsl`.
        q.dispatch_workgroups(c.taille.0.div_ceil(64), c.taille.1.div_ceil(64), 1);
    }

    fn accommoder(&self, p: &Peripherique, e: &mut wgpu::CommandEncoder) {
        let entree = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let g = p.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.adapter.get_bind_group_layout(0),
            entries: &[
                entree(1, self.casiers.as_entire_binding()),
                entree(2, self.etat.as_entire_binding()),
                entree(3, self.reglage.as_entire_binding()),
            ],
        });
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        q.set_pipeline(&self.adapter);
        q.set_bind_group(0, &g, &[]);
        q.dispatch_workgroups(1, 1, 1);
    }

    fn ciel(&self, e: &mut wgpu::CommandEncoder, scene: &SceneGpu) {
        let Some(c) = &self.cible else { return };
        let mut r = self.passe(e, 1, (true, true), &c.lumiere, wgpu::LoadOp::Load);
        r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
        r.set_bind_group(1, &scene.ciel, &[]);
        r.set_pipeline(&self.voie);
        r.draw(0..3, 0..1);
        r.set_pipeline(&self.etoiles);
        r.draw(0..4, 0..scene.nombre + scene.points);
    }

    fn halo(&self, e: &mut wgpu::CommandEncoder) {
        let Some(c) = &self.cible else { return };
        for (i, (g, v)) in c.g_reduire.iter().zip(&c.halo).enumerate() {
            let mut r = self.passe(e, 2, (i == 0, false), v, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
            r.set_pipeline(&self.halo_reduire);
            r.set_bind_group(0, g, &[]);
            r.draw(0..3, 0..1);
        }
        for (i, (g, v)) in c.g_agrandir.iter().zip(&c.halo).enumerate().rev() {
            let mut r = self.passe(e, 2, (false, i == 0), v, wgpu::LoadOp::Load);
            r.set_pipeline(&self.halo_agrandir);
            r.set_blend_constant(wgpu::Color {
                r: LARGEUR_HALO,
                g: LARGEUR_HALO,
                b: LARGEUR_HALO,
                a: LARGEUR_HALO,
            });
            r.set_bind_group(0, g, &[]);
            r.draw(0..3, 0..1);
        }
    }

    fn sortir(&self, e: &mut wgpu::CommandEncoder, vers: &wgpu::TextureView) {
        let Some(c) = &self.cible else { return };
        let noir = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let Some((developpee, g_agrandir)) = &c.developpee else {
            let mut r = self.passe(e, 3, (true, true), vers, noir);
            r.set_pipeline(&self.sortie);
            r.set_bind_group(0, &c.g_sortie, &[]);
            r.draw(0..3, 0..1);
            return;
        };
        {
            let mut r = self.passe(e, 3, (true, false), developpee, noir);
            r.set_pipeline(&self.developper);
            r.set_bind_group(0, &c.g_sortie, &[]);
            r.draw(0..3, 0..1);
        }
        let mut r = self.passe(e, 3, (false, true), vers, noir);
        r.set_pipeline(&self.agrandir);
        r.set_bind_group(0, g_agrandir, &[]);
        r.draw(0..3, 0..1);
    }

    /// Prépare les canaux d'analyse. Dès lors, chaque image dessinée les écrit aussi, dans une passe hors du chronomètre.
    pub fn ouvrir_canaux(&mut self, p: &Peripherique, executer: Executer<'_>) -> Result<(), ErreurGpu> {
        let a = &self.atelier;
        self.canaux = Some(Canaux::new(
            p,
            executer,
            [
                (&SOURCES_ETOILE, &[&self.d_image, &a.d_etoile]),
                (&SOURCES_ROCHE, &[&self.d_image, &a.d_roche]),
                (
                    &SOURCES_TERRE,
                    &[&self.d_image, &a.d_terre, &self.d_volume, &self.pres.d_lire],
                ),
            ],
        )?);
        Ok(())
    }
    /// Rend toute leur mémoire. Les images suivantes ne les écrivent plus.
    pub fn fermer_canaux(&mut self) {
        self.canaux = None;
    }
    /// Lumière et canaux de la dernière image dessinée. `None` : canaux fermés, ou aucune image depuis leur ouverture.
    pub fn relever(&self, p: &Peripherique) -> Result<Option<Releve>, ErreurGpu> {
        let (Some(c), Some(canaux)) = (&self.cible, &self.canaux) else {
            return Ok(None);
        };
        let o = self.copier_tampon(p, &c.appliquee, 16)?;
        canaux.relire(
            p,
            c.lumiere.texture(),
            f32::from_le_bytes([o[0], o[1], o[2], o[3]]),
        )
    }

    fn noter(&mut self, e: &mut wgpu::CommandEncoder, p: &Peripherique, scene: &SceneGpu, lots: &[Lot]) {
        let (Some(c), Some(canaux)) = (&self.cible, &mut self.canaux) else {
            return;
        };
        canaux.preparer(p, c.taille);
        let Some(images) = &canaux.images else { return };
        let attaches = images.each_ref().map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("canaux"),
            color_attachments: &attaches,
            ..Default::default()
        });
        r.set_bind_group(0, &c.g_image[self.ombrage.avant()], &[]);
        r.set_bind_group(2, &c.g_volume[c.neuve][self.lueur.avant()], &[]);
        r.set_bind_group(3, self.pres.lire(), &[]);
        for l in lots {
            let corps = &scene.corps[l.corps];
            let (x, y, largeur, hauteur) = l.rectangle;
            r.set_scissor_rect(x, y, largeur, hauteur);
            r.set_bind_group(1, &corps.groupe, &[]);
            r.set_pipeline(
                &canaux.programmes[match corps.genre {
                    Genre::Etoile { .. } => 0,
                    Genre::Roche { .. } => 1,
                    Genre::Terre { .. } => 2,
                }],
            );
            let rang = l.corps as u32 + 1;
            r.draw(0..3, rang..rang + 1);
        }
    }

    /// Durées GPU les plus récentes. `None` : pas encore arrivées, ou adaptateur sans chronomètre.
    pub fn durees(&self) -> Option<Durees> {
        self.chrono.as_ref().and_then(|c| c.dernieres)
    }

    /// Exposition et luminance de référence de la dernière image. Lecture synchrone, pour les essais et les captures.
    pub fn exposition(&self, p: &Peripherique) -> Result<(f32, f32), ErreurGpu> {
        let o = self.copier_tampon(p, &self.etat, 16)?;
        let f = |i: usize| f32::from_le_bytes([o[i], o[i + 1], o[i + 2], o[i + 3]]);
        Ok((f(0), f(4)))
    }

    /// Sortie de contrôle : luminance de chaque point de la dernière image [cd/m²], avant halo, exposition et courbe.
    pub fn luminances(&self, p: &Peripherique) -> Result<Vec<[f32; 3]>, ErreurGpu> {
        let Some(c) = &self.cible else {
            return Ok(Vec::new());
        };
        let o = self.copier_tampon(p, &c.appliquee, 16)?;
        let facteur = f32::from_le_bytes([o[0], o[1], o[2], o[3]]);
        let points = p.lire_image(c.lumiere.texture())?;
        Ok(points
            .as_chunks::<8>()
            .0
            .iter()
            .map(|t| [0, 2, 4].map(|i| depuis_demi(u16::from_le_bytes([t[i], t[i + 1]])) / facteur))
            .collect())
    }

    fn copier_tampon(&self, p: &Peripherique, t: &wgpu::Buffer, taille: u64) -> Result<Vec<u8>, ErreurGpu> {
        let lu = p.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: taille,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        e.copy_buffer_to_buffer(t, 0, &lu, 0, taille);
        p.queue.submit([e.finish()]);
        p.lire(&lu)
    }
}

impl Atelier {
    /// Copie une scène sur le GPU. `prets` donne le contenu préparé de chaque fichier. Une archive qui manque laisse
    /// la carte de base seule.
    pub fn charger(
        &self,
        p: &Peripherique,
        scene: &Scene,
        prets: &dyn Fn(&str) -> Option<Arc<Pret>>,
        archives: &Archives,
    ) -> Result<SceneGpu, ErreurGpu> {
        p.surveiller(|| self.copier(p, scene, prets, archives))?
    }

    fn copier(
        &self,
        p: &Peripherique,
        scene: &Scene,
        prets: &dyn Fn(&str) -> Option<Arc<Pret>>,
        archives: &Archives,
    ) -> Result<SceneGpu, ErreurGpu> {
        let absent = |f: &str| ErreurGpu::Validation(format!("{f} : contenu absent ou d'un autre genre"));
        let lire = |f: &str| prets(f).ok_or_else(|| absent(f));
        let mut total = 0;
        let mut noter = |c: Carte| {
            total += c.octets;
            c.vue
        };
        let texture = |f: &str| match &*lire(f)? {
            Pret::Texture(t) => envoyer(p, &[t]),
            _ => Err(absent(f)),
        };
        let relief = |f: &str| match &*lire(f)? {
            Pret::Relief(r, sommets) => Ok((envoyer_relief(p, r), envoyer_bornes(p, sommets), r.bornes())),
            _ => Err(absent(f)),
        };
        let cube = |dossier: &str| {
            let noms = faces(dossier);
            let prets = noms.iter().map(|f| lire(f)).collect::<Result<Vec<_>, _>>()?;
            let mut t = Vec::new();
            for (f, p) in noms.iter().zip(&prets) {
                let (Pret::Texture(x) | Pret::Nuages(x, ..)) = &**p else {
                    return Err(absent(f));
                };
                t.push(x);
            }
            envoyer(p, &t)
        };
        let nappes = |dossier: &str| {
            let prets = faces(dossier)
                .iter()
                .map(|f| lire(f))
                .collect::<Result<Vec<_>, _>>()?;
            let t: Vec<_> = prets
                .iter()
                .filter_map(|p| match &**p {
                    Pret::Nuages(_, _, Some(t)) => Some(t),
                    _ => None,
                })
                .collect();
            if t.len() < prets.len() {
                return Err(absent(dossier));
            }
            envoyer(p, &t)
        };
        let extremes = |dossier: &str| {
            let lus = faces(dossier)
                .iter()
                .map(|f| lire(f))
                .collect::<Result<Vec<_>, _>>()?;
            lus.iter()
                .map(|p| match &**p {
                    Pret::Nuages(_, e, _) => Ok(e.clone()),
                    _ => Err(absent(dossier)),
                })
                .collect::<Result<Vec<_>, _>>()
        };
        let mut fines: Vec<Fines> = Vec::new();
        let ouvrir =
            |fines: &mut Vec<Fines>, noms: &[String], nature: Nature, place: (&wgpu::Buffer, usize)| {
                let liste: Vec<Archive> = noms
                    .iter()
                    .filter_map(|n| Some((n.clone(), Arc::clone(archives.tables.get(n)?))))
                    .collect();
                if liste.is_empty() {
                    return (pile_absente(p, nature), None);
                }
                let f = Fines::new(p, liste, nature, archives.pile, place);
                let vue = f.vue_pile.clone();
                fines.push(f);
                (vue, Some(fines.len() - 1))
            };
        let mut corps = Vec::new();
        for c in &scene.corps {
            let mut siennes = [None; 3];
            let mut terrain = None;
            let mut hauteurs_partout = terrain::RELIEF;
            let index = index_vide(p);
            let reglages = p.tampon(&vec![0; RELATIF_CORPS], wgpu::BufferUsages::UNIFORM);
            let filtre = |s| wgpu::BindingResource::Sampler(s);
            let terrain_de =
                |carte: &_, index: &wgpu::Buffer, pile: &_, sommets: &_, reglages: &wgpu::Buffer| {
                    groupe(
                        p,
                        &self.d_terrain,
                        &[
                            reglages.as_entire_binding(),
                            filtre(&self.carte),
                            image(carte),
                            index.as_entire_binding(),
                            image(pile),
                            image(sommets),
                            filtre(&self.net),
                            image(&self.bruit),
                            filtre(&self.repete),
                            image(&self.pentes),
                        ],
                    )
                };
            let (genre, groupe) = match &c.apparence {
                Apparence::Etoile {
                    eclairement,
                    assombrissement,
                } => (
                    Genre::Etoile {
                        eclairement: *eclairement,
                        exposants: *assombrissement,
                    },
                    groupe(p, &self.d_etoile, &[reglages.as_entire_binding()]),
                ),
                Apparence::Roche {
                    couleur,
                    relief: hauteurs,
                    albedo_geometrique,
                    couleur_fine,
                    relief_fin,
                } => {
                    let (pile_couleur, a) = ouvrir(
                        &mut fines,
                        couleur_fine,
                        Nature::Couleur(Codage::Lineaire),
                        (&index, 0),
                    );
                    let (pile_relief, b) = ouvrir(&mut fines, relief_fin, Nature::Hauteurs, (&index, 2));
                    siennes = [a, None, b];
                    let horizons = match b.and_then(|i| fines.get_mut(i)) {
                        Some(f) => f.avec_horizons(p),
                        None => sans_horizons(p),
                    };
                    let Pret::Albedo(t, moyenne) = &*lire(couleur)? else {
                        return Err(absent(couleur));
                    };
                    let albedo = noter(envoyer(p, &[t])?);
                    let (carte, sommets, bornes) = relief(hauteurs)?;
                    let (carte, sommets) = (noter(carte), noter(sommets));
                    let phases: Vec<f64> = photometrie::phases().iter().map(|&x| x.into()).collect();
                    let phases = p.tampon(&octets(&phases), wgpu::BufferUsages::UNIFORM);
                    let penombre = p.tampon(&[0; 64 * 16], wgpu::BufferUsages::UNIFORM);
                    let g = groupe(
                        p,
                        &self.d_roche,
                        &[
                            reglages.as_entire_binding(),
                            filtre(&self.carte),
                            image(&albedo),
                            image(&carte),
                            phases.as_entire_binding(),
                            penombre.as_entire_binding(),
                            index.as_entire_binding(),
                            image(&pile_couleur),
                            image(&pile_relief),
                            image(&self.bruit),
                            filtre(&self.repete),
                            image(&sommets),
                            filtre(&self.net),
                            image(&horizons),
                            image(&self.pentes),
                        ],
                    );
                    terrain = Some(terrain_de(&carte, &index, &pile_relief, &sommets, &reglages));
                    hauteurs_partout = (bornes.0.into(), f64::from(bornes.1) + 700.0);
                    let genre = Genre::Roche {
                        albedo: *albedo_geometrique,
                        facteur: albedo_geometrique / moyenne,
                        hauteurs: (bornes.0.into(), bornes.1.into()),
                        penombre,
                        lueur: Box::new([[0.0; 4]; 64]),
                        calcule: 0.0,
                    };
                    (genre, g)
                }
                Apparence::Tellurique {
                    jour,
                    nuit,
                    nuages,
                    relief: hauteurs,
                    eau,
                    jour_fin,
                    eau_fine,
                    relief_fin,
                    luminance_nuit,
                    altitude_nuages,
                    atmosphere,
                } => {
                    let (pile_jour, a) =
                        ouvrir(&mut fines, jour_fin, Nature::Couleur(Codage::Srgb), (&index, 0));
                    let (pile_eau, b) = ouvrir(&mut fines, eau_fine, Nature::Grandeur, (&index, 1));
                    let (pile_relief, c_relief) =
                        ouvrir(&mut fines, relief_fin, Nature::Hauteurs, (&index, 2));
                    siennes = [a, b, c_relief];
                    let horizons = match c_relief.and_then(|i| fines.get_mut(i)) {
                        Some(f) => f.avec_horizons(p),
                        None => sans_horizons(p),
                    };
                    let tables = Tables::calculer(p, atmosphere, c.figure.demi_grand_axe().0);
                    let [forme, matiere] = dossiers_nuages(nuages);
                    let cartes = [jour, &forme, nuit, eau, &matiere]
                        .map(|d| cube(d).map(&mut noter))
                        .into_iter()
                        .collect::<Result<Vec<_>, _>>()?;
                    let (hauts, bas) = (extremes(&forme)?, extremes(&matiere)?);
                    let bornes =
                        bornes::niveaux(&hauts.iter().collect::<Vec<_>>(), &bas.iter().collect::<Vec<_>>());
                    let Pret::Formes(f, grain) = &*lire(FORMES)? else {
                        return Err(absent(FORMES));
                    };
                    let sculptes = Ciel::new(p, f, grain);
                    let vue_bornes = noter(envoyer_bornes(p, &bornes));
                    let nappes = noter(nappes(&forme)?);
                    let (carte, sommets, _) = relief(hauteurs)?;
                    let (carte, sommets) = (noter(carte), noter(sommets));
                    let g = groupe(
                        p,
                        &self.d_terre,
                        &[
                            reglages.as_entire_binding(),
                            tables.air.as_entire_binding(),
                            image(&tables.transmission),
                            image(&tables.diffusion),
                            image(&tables.ciel),
                            filtre(&self.lisse),
                            filtre(&self.carte),
                            image(&cartes[0]),
                            image(&cartes[1]),
                            image(&cartes[2]),
                            image(&cartes[3]),
                            image(&carte),
                            index.as_entire_binding(),
                            image(&pile_jour),
                            image(&horizons),
                            image(&pile_eau),
                            image(&sculptes.grain),
                            filtre(&self.repete),
                            image(&cartes[4]),
                            image(&pile_relief),
                            image(&vue_bornes),
                            filtre(&self.net),
                            image(&sommets),
                            image(&sculptes.pave),
                            sculptes.seuils.as_entire_binding(),
                            image(&self.bruit),
                            image(&nappes),
                            image(&self.bruit_du_sol),
                        ],
                    );
                    terrain = Some(terrain_de(&carte, &index, &pile_relief, &sommets, &reglages));
                    let genre = Genre::Terre {
                        atmosphere: **atmosphere,
                        nuages: *altitude_nuages,
                        villes: *luminance_nuit,
                        bornes,
                        rayon: c.figure.demi_grand_axe().0,
                    };
                    (genre, g)
                }
            };
            let mer = matches!(genre, Genre::Terre { .. });
            corps.push(CorpsGpu {
                numero: NUMEROS.fetch_add(1, Ordering::Relaxed),
                genre,
                reglages,
                groupe,
                terrain,
                altitudes: Altitudes::new(hauteurs_partout, mer),
                rayon: c.figure.demi_grand_axe().0,
                fines: siennes,
                vue: Vue {
                    o: Vec3::NUL,
                    soleil: Vec3::NUL,
                    second: None,
                },
                reprojection: Reprojection::default(),
                champ: None,
                ecran: false,
                ombre: Vec3::NUL,
            });
        }
        let voie = noter(texture(&scene.ciel.voie_lactee)?);
        let f = &scene.ciel.etoiles;
        let Pret::Etoiles(liste) = &*lire(f)? else {
            return Err(absent(f));
        };
        let mut donnees = Vec::with_capacity((liste.len() + PLANETES_MAX) * TAILLE_ETOILE);
        for e in liste {
            let teinte = photometrie::couleur(photometrie::temperature(e.couleur));
            donnees.extend(point(
                e.direction,
                e.mouvement,
                teinte.map(|c| c * photometrie::eclairement(e.magnitude)),
            ));
        }
        donnees.resize(donnees.len() + PLANETES_MAX * TAILLE_ETOILE, 0);
        let etoiles = p.tampon(&donnees, wgpu::BufferUsages::STORAGE);
        let ciel = groupe(
            p,
            &self.d_ciel,
            &[
                image(&voie),
                wgpu::BindingResource::Sampler(&self.lisse),
                etoiles.as_entire_binding(),
            ],
        );
        Ok(SceneGpu {
            corps,
            ciel,
            etoiles,
            nombre: liste.len() as u32,
            points: 0,
            octets: total + donnees.len() as u64 + fines.iter().map(Fines::octets).sum::<u64>(),
            fines,
            image: 0,
            regolithe: Arc::clone(&self.regolithe),
        })
    }
}

/// Tables des archives de tuiles ouvertes, par nom, et tuiles gardées en mémoire graphique pour chacune.
#[derive(Clone, Debug, Default)]
pub struct Archives {
    pub tables: HashMap<String, Arc<Table>>,
    pub pile: u32,
}

/// Octets d'une texture, tous niveaux et toutes prises comptés. Une profondeur en compte quatre par point.
fn poids(t: &wgpu::Texture) -> u64 {
    let (l, h) = t.format().block_dimensions();
    let bloc = u64::from(t.format().block_copy_size(None).unwrap_or(4)) * u64::from(t.sample_count());
    (0..t.mip_level_count())
        .map(|n| {
            let c = |x: u32, b: u32| u64::from((x >> n).max(1).div_ceil(b));
            bloc * c(t.width(), l) * c(t.height(), h) * u64::from(t.depth_or_array_layers())
        })
        .sum()
}

struct Lot {
    corps: usize,
    rectangle: (u32, u32, u32, u32),
}

fn point(direction: Vec3, mouvement: Vec3, eclairement: [f64; 3]) -> Vec<u8> {
    let (d, m, e) = (direction, mouvement, eclairement);
    octets(&[d.x, d.y, d.z, 0.0, m.x, m.y, m.z, 0.0, e[0], e[1], e[2], 0.0])
}

fn angle(a: Vec3, b: Vec3) -> f64 {
    let c = a.scalaire(b) / (a.norme() * b.norme());
    kerr_mesures::math::acos(c.clamp(-1.0, 1.0))
}

impl SceneGpu {
    /// Mémoire graphique des cartes, des étoiles et des tuiles [octets]. Celle du moteur se compte à part, `Moteur::octets`.
    pub fn octets(&self) -> u64 {
        self.octets
    }

    /// Tuiles que ce cliché demande et qui manquent encore. L'hôte les lit et les rend par [`SceneGpu::poser`].
    pub fn demander(&mut self, c: &Cliche, taille: (u32, u32)) -> Vec<DemandeTuile> {
        self.image += 1;
        let proj = Projection::new(c, taille.0.max(1), taille.1.max(1));
        let mut demandes = Vec::new();
        for (i, corps) in self.corps.iter_mut().enumerate().take(c.corps.len()) {
            let vu = &c.corps[i];
            if proj
                .rectangle(vu.vers, vu.rayons.0 + corps.altitudes.partout.1)
                .is_none()
            {
                continue;
            }
            // Derrière une crête, une tuile ne se verrait pas : au sol, une sur trois.
            let dernier = corps.fines[2]
                .filter(|_| corps.terrain.is_some())
                .map(|f| self.fines[f].niveaux().1 as u8);
            let visibles = dernier.and_then(|d| terrain::visibles(vu, &proj, &corps.altitudes, d));
            for f in corps.fines.into_iter().flatten() {
                let fines = &mut self.fines[f];
                demandes.extend(fines.demander(
                    vu,
                    &proj,
                    &corps.altitudes,
                    visibles.as_ref(),
                    self.image,
                    f,
                ));
            }
            // Assez bas pour s'y poser : le sol exact.
            let sous = SousCamera::new(vu.axes.appliquer(-vu.vers), vu.rayons);
            if let Some(f) = corps.fines[2].filter(|_| corps.terrain.is_some() && sous.hauteur < SOL_EXACT)
                && let Some(cle) = corps.altitudes.survoler(sous.verticale)
            {
                demandes.extend(self.fines[f].relire(cle, f));
            }
        }
        for i in 0..self.corps.len().min(c.corps.len()) {
            let sol = self.sol_exact(i, &c.corps[i]).map(|(sol, _)| sol);
            self.corps[i].altitudes.poser_le_sol(sol);
        }
        demandes
    }

    /// Hauteur exacte d'un lieu [m], détail inventé compris. `None` : sa tuile n'est pas entière en mémoire.
    fn hauteur_en(&self, i: usize, l: Lieu, n: Vec3) -> Option<f64> {
        let g = &self.corps[i];
        let releve = g.altitudes.exacte(l)?;
        Some(match (&g.genre, g.fines[2]) {
            (Genre::Roche { .. }, Some(f)) => {
                let dernier = self.fines[f].niveaux().1 as u8;
                releve + self.regolithe.hauteur(l, n, dernier) * g.rayon
            }
            _ => releve,
        })
    }

    /// Hauteur du sol sous la caméra [m], détail inventé compris, puis celle du plus haut point à portée de pied.
    fn sol_exact(&self, i: usize, vu: &CorpsVu) -> Option<(f64, f64)> {
        let g = &self.corps[i];
        g.terrain.as_ref()?;
        let s = SousCamera::new(vu.axes.appliquer(-vu.vers), vu.rayons);
        let l = s.lieu();
        let hauteur = |x: f64, y: f64| {
            let l = Lieu {
                reste: [l.reste[0] + x, l.reste[1] + y],
                ..l
            };
            self.hauteur_en(i, l, s.verticale)
        };
        let ici = hauteur(0.0, 0.0)?;
        // Autour des pieds aussi : on se pose sur un bloc, pas dans son flanc.
        let autour = [(AUTOUR, 0.0), (-AUTOUR, 0.0), (0.0, AUTOUR), (0.0, -AUTOUR)];
        let haut = autour
            .iter()
            .try_fold(ici, |a, &(x, y)| Some(a.max(hauteur(x, y)?)))?;
        Some((ici, haut))
    }

    /// Hauteur de la caméra au-dessus du sol sous elle, ou du plus haut sol possible tant que le vrai n'est pas lu [m], pour un corps qui a un sol en relief. `None` : ce sol
    /// n'est pas encore connu.
    pub fn survol(&self, c: &Cliche, corps: usize) -> Option<f64> {
        let (g, vu) = (self.corps.get(corps)?, c.corps.get(corps)?);
        g.terrain.as_ref()?;
        let s = SousCamera::new(vu.axes.appliquer(-vu.vers), vu.rayons);
        let sol = self.sol_exact(corps, vu).map(|(_, haut)| haut);
        Some(s.hauteur - sol.or_else(|| g.altitudes.sommet(s.verticale))?)
    }

    /// Range une tuile demandée. `None` : illisible.
    pub fn poser(&mut self, p: &Peripherique, carte: usize, cle: Cle, tuile: Option<&Tuile>) {
        let image = self.image;
        let Some(f) = self.fines.get_mut(carte) else {
            return;
        };
        let (posee, partie) = f.poser(p, cle, tuile, image);
        if let Some(Tuile::Hauteurs(h)) = tuile
            && let Some(c) = self.corps.iter_mut().find(|c| c.fines[2] == Some(carte))
        {
            if let Some(partie) = partie {
                c.altitudes.oublier(partie);
            }
            if posee {
                c.altitudes.noter(cle, h);
            }
            c.altitudes.garder(cle, h);
        }
    }

    /// Flou dû aux tuiles qui n'ont pas encore paru, par carte de tuiles : niveaux de détail manquants, en moyenne.
    pub fn retards(&self) -> Vec<f64> {
        self.fines.iter().map(Fines::retard).collect()
    }

    /// Une demande que l'hôte n'a pas pu servir maintenant. Elle reviendra.
    pub fn abandonner(&mut self, carte: usize, cle: Cle) {
        if let Some(f) = self.fines.get_mut(carte) {
            f.abandonner(cle);
        }
    }

    fn soleil(&self) -> Option<(usize, f64)> {
        self.corps.iter().enumerate().find_map(|(i, c)| match c.genre {
            Genre::Etoile { eclairement, .. } => Some((i, eclairement)),
            _ => None,
        })
    }

    /// Écrit les réglages de chaque corps et rend l'ordre des dessins, du plus loin au plus près.
    fn preparer(&mut self, p: &Peripherique, c: &Cliche, proj: &Projection) -> Vec<Lot> {
        let (mut lots, mut points) = (Vec::new(), Vec::new());
        self.rougir(p, c);
        for i in 0..self.corps.len().min(c.corps.len()) {
            let vu = &c.corps[i];
            let sommet = match &self.corps[i].genre {
                Genre::Etoile { .. } => 0.0,
                Genre::Roche { hauteurs, .. } => hauteurs.1.max(0.0),
                Genre::Terre { atmosphere, .. } => atmosphere.sommet,
            };
            let rayon = vu.rayons.0 + sommet;
            let Some(rectangle) = proj.rectangle(vu.vers, rayon) else {
                continue;
            };
            if rectangle.2 == 0 || rectangle.3 == 0 {
                continue;
            }
            let part = part_de_disque(vu.rayons.0 / vu.vers.norme() * proj.focale);
            if part < 1.0 {
                // Entier : le disque, posé devant, ne laisse déjà passer que le reste.
                points.push(i);
            }
            if part <= 0.0 {
                continue;
            }
            self.regler(p, c, proj, i, part);
            lots.push((vu.vers.norme(), Lot { corps: i, rectangle }));
        }
        lots.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut donnees = Vec::new();
        for q in c.planetes.iter().take(PLANETES_MAX) {
            let ua = |d: f64| d / UNITE_ASTRONOMIQUE;
            let m = photometrie::magnitude_planete(
                q.corps.0,
                ua(q.distance),
                ua(q.distance_soleil),
                q.phase.to_degrees(),
            );
            let e = m.map_or([0.0; 3], |(teinte, m)| {
                teinte.map(|c| c * photometrie::eclairement(m))
            });
            // Direction déjà apparente : le programme lui applique l'aberration, on la défait donc ici.
            let vraie = (q.direction - c.beta).unitaire().unwrap_or(q.direction);
            donnees.extend(point(vraie, Vec3::NUL, e));
        }
        for i in points {
            let d = c.corps[i].vers;
            let e = match self.corps[i].genre {
                Genre::Etoile { eclairement, .. } => {
                    let ua = d.norme() / UNITE_ASTRONOMIQUE;
                    [eclairement / (ua * ua); 3]
                }
                _ => self.renvoi(c, i, -d),
            };
            if donnees.len() < PLANETES_MAX * TAILLE_ETOILE
                && let Some(u) = d.unitaire()
            {
                let vraie = (u - c.beta).unitaire().unwrap_or(u);
                donnees.extend(point(vraie, Vec3::NUL, e));
            }
        }
        self.points = (donnees.len() / TAILLE_ETOILE) as u32;
        if !donnees.is_empty() {
            p.queue.write_buffer(
                &self.etoiles,
                u64::from(self.nombre) * TAILLE_ETOILE as u64,
                &donnees,
            );
        }
        lots.into_iter().map(|l| l.1).collect()
    }

    /// Éclairement reçu en un lieu placé à `vers` du corps `j`, qui renvoie la lumière de l'étoile.
    fn renvoi(&self, c: &Cliche, j: usize, vers: Vec3) -> [f64; 3] {
        let Some((s, eclairement)) = self.soleil() else {
            return [0.0; 3];
        };
        let (albedo, air) = match &self.corps[j].genre {
            Genre::Etoile { .. } => return [0.0; 3],
            Genre::Roche { albedo, .. } => ([*albedo; 3], false),
            Genre::Terre { .. } => (ALBEDO_TERRE, true),
        };
        let v = &c.corps[j];
        let d = v.voisins[s].norme() / UNITE_ASTRONOMIQUE;
        let phase = angle(v.voisins[s], vers);
        let clair = photometrie::clair(
            eclairement / (d * d),
            albedo,
            air,
            phase,
            v.rayons.0 / vers.norme(),
        );
        let recu = self.part_recue(c, j, s);
        [0, 1, 2].map(|k| clair[k] * recu[k])
    }

    /// Part de la lumière de l'étoile `s` que reçoit le corps `j`, en moyenne sur son disque, éclipses comprises : ce qui
    /// passe à côté de l'écran, puis la lueur rouge que courbe son air.
    fn part_recue(&self, c: &Cliche, j: usize, s: usize) -> [f64; 3] {
        let v = &c.corps[j];
        let taille = |k: usize, d: f64| asin((c.corps[k].rayons.0 / d).min(1.0));
        let soleil = v.voisins[s];
        let etoile = taille(s, soleil.norme());
        let mut part = [1.0; 3];
        for k in (0..self.corps.len()).filter(|&k| k != j && k != s) {
            let (d, ecran) = (v.voisins[k].norme(), v.voisins[k]);
            let bord = 1.5 * taille(k, d) + etoile + v.rayons.0 / d;
            if ecran.scalaire(soleil) <= 0.0 || d >= soleil.norme() || angle(ecran, soleil) > bord {
                continue;
            }
            let lueur = match (&self.corps[j].genre, &self.corps[k].genre) {
                (Genre::Roche { lueur, .. }, Genre::Terre { .. }) => Some(lueur),
                _ => None,
            };
            let vers = soleil.unitaire().unwrap_or(Vec3::NUL);
            let appui = if vers.z.abs() < 0.9 {
                Vec3::new(0.0, 0.0, 1.0)
            } else {
                Vec3::new(1.0, 0.0, 0.0)
            };
            let x = vers.vectoriel(appui).unitaire().unwrap_or(Vec3::NUL);
            let y = vers.vectoriel(x);
            const LIEUX: u32 = 64;
            let mut somme = [0.0; 3];
            for n in 0..LIEUX {
                // Spirale de Vogel : des lieux de même aire sur tout le disque.
                let r = v.rayons.0 * kerr_mesures::math::racine((f64::from(n) + 0.5) / f64::from(LIEUX));
                let a = 2.399_963_229_728_653 * f64::from(n);
                let lieu = x * (r * kerr_mesures::math::cos(a)) + y * (r * kerr_mesures::math::sin(a));
                let e = ecran - lieu;
                let (t, ecart) = (taille(k, e.norme()), angle(e, soleil));
                let direct = photometrie::part_visible(etoile, t, ecart);
                let rouge = lueur.map_or([0.0; 3], |l| photometrie::lire_penombre(l, ecart / t));
                for (s, r) in somme.iter_mut().zip(rouge) {
                    *s += direct + r;
                }
            }
            part = [0, 1, 2].map(|i| part[i] * somme[i] / f64::from(LIEUX));
        }
        part
    }

    /// Lueur de l'air d'une planète sur chaque corps qu'elle éclipse ou va éclipser. Recalculée si leur distance change.
    fn rougir(&mut self, p: &Peripherique, c: &Cliche) {
        let Some((s, _)) = self.soleil() else { return };
        let planete = self
            .corps
            .iter()
            .take(c.corps.len())
            .enumerate()
            .find_map(|(k, x)| match x.genre {
                Genre::Terre { atmosphere, .. } => Some((k, atmosphere)),
                _ => None,
            });
        let Some((k, atmosphere)) = planete else { return };
        for (i, vu) in c.corps.iter().enumerate().take(self.corps.len()) {
            let Genre::Roche {
                penombre,
                lueur,
                calcule,
                ..
            } = &mut self.corps[i].genre
            else {
                continue;
            };
            let (d, soleil) = (vu.voisins[k].norme(), vu.voisins[s]);
            let (rayon, etoile) = (
                c.corps[k].rayons.0,
                asin((c.corps[s].rayons.0 / soleil.norme()).min(1.0)),
            );
            let bord = 1.5 * asin((rayon / d).min(1.0)) + etoile + 1.2 * vu.rayons.0 / d;
            if angle(vu.voisins[k], soleil) > bord || (d / *calcule - 1.0).abs() <= 0.005 {
                continue;
            }
            **lueur = photometrie::penombre(&atmosphere, rayon, d, etoile);
            let o: Vec<u8> = lueur
                .as_flattened()
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect();
            p.queue.write_buffer(penombre, 0, &o);
            *calcule = d;
        }
    }

    /// `part` : ce que le disque montre, le reste étant un point.
    fn regler(&mut self, p: &Peripherique, c: &Cliche, proj: &Projection, i: usize, part: f64) {
        let vu: &CorpsVu = &c.corps[i];
        let r = Rayons::new(proj, vu.vers, &vu.axes, vu.rayons);
        let v = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        let mut n: Vec<f64> = Vec::with_capacity(RELATIF_CORPS / 4);
        for m in r.d.iter().chain(&r.n) {
            n.extend(v(*m, 0.0));
        }
        n[3] = part;
        n.extend(v(r.o, r.reference.0));
        n.extend([vu.rayons.0, vu.rayons.0, vu.rayons.1, r.reference.1]);

        let soleil = self.soleil().filter(|s| s.0 != i);
        self.corps[i].reprojection = r.reprojection();
        self.corps[i].champ = match &self.corps[i].genre {
            Genre::Terre { atmosphere, .. } => Champ::new(
                &r,
                (proj.largeur, proj.hauteur),
                1.0 + atmosphere.sommet / vu.rayons.0,
            ),
            _ => None,
        };
        // Lumière principale, puis le voisin qui en renvoie le plus.
        let mut taille = 0.0;
        match soleil {
            Some((s, e)) => {
                let d = vu.voisins[s];
                let ua = d.norme() / UNITE_ASTRONOMIQUE;
                taille = asin((c.corps[s].rayons.0 / d.norme()).min(1.0));
                n.extend(v(vu.axes.appliquer(d).unitaire().unwrap_or(Vec3::NUL), taille));
                n.extend([e / (ua * ua); 4]);
            }
            None => n.extend([0.0; 8]),
        }
        let second = (0..self.corps.len())
            .filter(|&j| j != i)
            .map(|j| (j, self.renvoi(c, j, c.corps[j].voisins[i])))
            .max_by(|a, b| a.1[1].total_cmp(&b.1[1]))
            .filter(|x| x.1[1] > 1e-9);
        let sens = |j: usize| vu.axes.appliquer(vu.voisins[j]).unitaire();
        self.corps[i].vue = Vue {
            o: r.o,
            soleil: soleil.and_then(|(s, _)| sens(s)).unwrap_or(Vec3::NUL),
            second: second.and_then(|(j, _)| sens(j)),
        };
        match second {
            Some((j, e)) => {
                let d = vu.voisins[j];
                let t = asin((c.corps[j].rayons.0 / d.norme()).min(1.0));
                n.extend(v(vu.axes.appliquer(d).unitaire().unwrap_or(Vec3::NUL), t));
                n.extend([e[0], e[1], e[2], e[1]]);
            }
            None => n.extend([0.0; 8]),
        }
        // Le corps qui passe devant l'étoile, vu d'au moins un lieu de celui-ci.
        let ecran = soleil.and_then(|(s, _)| {
            (0..self.corps.len()).filter(|&j| j != i && j != s).find(|&j| {
                let d = vu.voisins[j];
                let bord = asin((c.corps[j].rayons.0 / d.norme()).min(1.0)) + taille;
                d.norme() < vu.voisins[s].norme()
                    && angle(d, vu.voisins[s]) < bord + 1.2 * vu.rayons.0 / d.norme()
            })
        });
        self.corps[i].ecran = ecran.is_some();
        // Écart entre le centre du corps qui cache et celui du Soleil, vus d'ici.
        self.corps[i].ombre = ecran.zip(soleil).map_or(Vec3::NUL, |(j, (s, _))| {
            let vers = |k: usize| vu.voisins[k] * (1.0 / vu.voisins[k].norme());
            vers(j) - vers(s)
        });
        match ecran {
            Some(j) => n.extend(v(vu.axes.appliquer(vu.voisins[j]), c.corps[j].rayons.0)),
            None => n.extend([0.0; 4]),
        }
        let air = ecran.and_then(|j| match &self.corps[j].genre {
            Genre::Terre { atmosphere, .. } => {
                Some((*atmosphere, c.corps[j].rayons.0, vu.voisins[j].norme()))
            }
            _ => None,
        });
        let vers_soleil = soleil.map_or(0.0, |(s, _)| 1.0 / vu.voisins[s].norme());
        let rayon = vu.rayons.0;
        let points_par_metre = proj.focale / (vu.vers.norme() - rayon).max(1.0);
        match &mut self.corps[i].genre {
            Genre::Etoile {
                eclairement,
                exposants,
            } => {
                // Luminance moyenne du disque, puis au centre d'après l'assombrissement du bord.
                let t = rayon / UNITE_ASTRONOMIQUE;
                let moyenne = *eclairement / (core::f64::consts::PI * t * t);
                n.extend(exposants.map(|a| moyenne * (a + 2.0) / 2.0));
                n.push(0.0);
                n.extend(*exposants);
                n.push(0.0);
            }
            Genre::Roche {
                facteur, hauteurs, ..
            } => {
                n.extend([1.0 / rayon, hauteurs.0 / rayon, hauteurs.1 / rayon, *facteur]);
                let visible = (hauteurs.1 - hauteurs.0) * points_par_metre > 0.4;
                n.extend([
                    f64::from(u8::from(visible)),
                    0.0,
                    f64::from(u8::from(air.is_some())),
                    vers_soleil,
                ]);
            }
            Genre::Terre { nuages, villes, .. } => {
                // Vent moyen de 7 m/s : pente quadratique de Cox et Munk.
                n.extend([1.0 / rayon, *nuages / rayon, *villes, 0.003 + 0.005_12 * 7.0]);
                n.extend([0.0, 0.0, 0.0, vers_soleil]);
            }
        }
        for f in self.corps[i].fines {
            match f.map(|f| (self.fines[f].niveaux(), self.fines[f].lieux())) {
                Some(((a, b), lieux)) => n.extend([a, b, 1.0, lieux]),
                None => n.extend([1.0, 0.0, 0.0, 0.0]),
            }
        }
        let camera = vu.axes.appliquer(-vu.vers);
        n.extend(SousCamera::new(camera, vu.rayons).nombres(camera));
        debug_assert_eq!(n.len() * 4, RELATIF_CORPS);
        p.queue.write_buffer(&self.corps[i].reglages, 0, &octets(&n));
    }
}

/// Part du disque dans l'éclat d'un corps, selon son rayon à l'image [points]. Plus petit, il tombe entre les points
/// et scintille : une tache de flux connu le remplace.
fn part_de_disque(rayon: f64) -> f64 {
    let x = ((rayon - DISQUE.0) / (DISQUE.1 - DISQUE.0)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod essais {
    use super::*;

    /// Un même point tire une valeur neuve à chaque tour, autant de tours que l'histoire en retient.
    #[test]
    fn un_point_arrete_ne_retire_pas_les_memes_valeurs() {
        for maille in 1..=4u32 {
            let tour = maille * maille;
            let tires: std::collections::BTreeSet<_> = (0..64)
                .map(|n| rang_tire(5 % tour + n * tour, maille) / tour)
                .collect();
            assert!(tires.len() == 64, "maille {maille} : {} tirages", tires.len());
        }
    }

    #[test]
    fn etapes_entrelacees_comptees_une_fois() {
        // La deuxième commence pendant la première, la troisième n'a rien à faire, la dernière est normale.
        let d = durees(&[100, 200, 120, 260, 130, 250, 270, 300], 2.0);
        assert_eq!(d.map(|d| d.as_nanos()), [200, 120, 0, 80]);
        assert_eq!(d.iter().sum::<Duration>(), Duration::from_nanos(400));
    }
}
