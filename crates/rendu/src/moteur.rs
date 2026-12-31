//! Moteur des scènes : du cliché à l'image.
//!
//! Ordre d'une image : corps du plus lointain au plus proche, mesure de la lumière, ciel là où rien ne le cache, halo de
//! l'optique, puis courbe de sortie. Chaque genre de corps a son programme : une scène sans planète à air n'en paie rien.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use kerr_contenu::scene::{Apparence, Atmosphere, Scene, faces};
use kerr_contenu::texture::Codage;
use kerr_contenu::tuiles::{Cle, Nature, Table, Tuile};
use kerr_mesures::math::asin;
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::{Cliche, CorpsVu};

use crate::cartes::{Carte, Pret, depuis_demi, envoyer, envoyer_relief};
use crate::geometrie::{Projection, Rayons};
use crate::peripherique::{ErreurGpu, Peripherique};
use crate::photometrie::{self, ALBEDO_TERRE};
use crate::tables::{AIR, Tables, lisse, octets};
use crate::tuiles::{DemandeTuile, Fines, absentes};

const UNITE_ASTRONOMIQUE: f64 = 149_597_870_700.0;
const LUMIERE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Part de la lumière que l'optique disperse hors du point visé.
const DISPERSION: f64 = 0.03;
const NIVEAUX_HALO: u32 = 7;
/// Poids du niveau plus large à chaque agrandissement du halo.
const LARGEUR_HALO: f64 = 0.65;
/// Essais d'exposition d'une image isolée : la première mesure peut partir d'une image noire ou saturée.
const REPRISES: usize = 4;
/// Exposition de départ : plein soleil.
const DEPART: f32 = 5.0e-5;
const TAILLE_ETOILE: usize = 48;
/// Points ajoutés aux étoiles : planètes hors de la scène, puis corps de la scène trop petits pour un disque.
const PLANETES_MAX: usize = 16;
/// Rayon à l'image [points] où un corps cesse d'être un point, et où il n'est plus qu'un disque.
const DISQUE: (f64, f64) = (2.0, 4.0);

fn module(p: &Peripherique, nom: &str, sources: &[&str]) -> wgpu::ShaderModule {
    p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        // Direct3D prend ce nom pour celui d'un fichier et refuse les accents.
        label: nom.is_ascii().then_some(nom),
        source: wgpu::ShaderSource::Wgsl(sources.concat().into()),
    })
}

/// Genres de liaisons employés ici.
#[derive(Clone, Copy)]
enum Lien {
    Uniforme,
    Stockage,
    Image,
    Cube,
    /// Pile de tuiles.
    Pile,
    /// Image en trois dimensions.
    Volume,
    /// Grille d'entiers qui désigne les tuiles.
    Grille,
    Filtre,
}

fn disposition(
    p: &Peripherique,
    nom: &str,
    etapes: wgpu::ShaderStages,
    liens: &[Lien],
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
    let entrees: Vec<_> = liens
        .iter()
        .enumerate()
        .map(|(i, l)| wgpu::BindGroupLayoutEntry {
            binding: i as u32,
            visibility: etapes,
            ty: match l {
                Lien::Uniforme => tampon(wgpu::BufferBindingType::Uniform),
                Lien::Stockage => tampon(wgpu::BufferBindingType::Storage { read_only: true }),
                Lien::Image => texture(wgpu::TextureViewDimension::D2),
                Lien::Cube => texture(wgpu::TextureViewDimension::Cube),
                Lien::Pile => texture(wgpu::TextureViewDimension::D2Array),
                Lien::Volume => texture(wgpu::TextureViewDimension::D3),
                Lien::Grille => wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                Lien::Filtre => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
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

fn groupe(
    p: &Peripherique,
    layout: &wgpu::BindGroupLayout,
    liens: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entrees: Vec<_> = liens
        .iter()
        .enumerate()
        .map(|(i, r)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect();
    p.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entrees,
    })
}

fn image(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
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

struct Dessin<'a> {
    module: &'a wgpu::ShaderModule,
    sommets: &'a str,
    points: &'a str,
    dispositions: &'a [&'a wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
    melange: Option<wgpu::BlendState>,
    bande: bool,
    /// Images écrites à la fois, toutes du même format.
    cibles: usize,
}

fn programme(p: &Peripherique, d: &Dessin<'_>) -> wgpu::RenderPipeline {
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
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &vec![
                Some(wgpu::ColorTargetState {
                    format: d.format,
                    blend: d.melange,
                    write_mask: wgpu::ColorWrites::ALL,
                });
                d.cibles
            ],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn envoyer_bruit(p: &Peripherique) -> wgpu::TextureView {
    let niveaux = crate::bruit::niveaux();
    let taille = |niveau: usize| {
        let c = (crate::bruit::COTE >> niveau) as u32;
        wgpu::Extent3d {
            width: c,
            height: c,
            depth_or_array_layers: c,
        }
    };
    let t = p.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bruit des nuages"),
        size: taille(0),
        mip_level_count: niveaux.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: wgpu::TextureFormat::R8Snorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (i, n) in niveaux.iter().enumerate() {
        let octets: Vec<u8> = n.iter().map(|v| v.cast_unsigned()).collect();
        let e = taille(i);
        p.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &t,
                mip_level: i as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &octets,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(e.width),
                rows_per_image: Some(e.height),
            },
            e,
        );
    }
    t.create_view(&wgpu::TextureViewDescriptor::default())
}

/// De quoi copier une scène sur le GPU, y compris depuis un autre fil que celui qui dessine.
pub struct Atelier {
    d_etoile: wgpu::BindGroupLayout,
    d_roche: wgpu::BindGroupLayout,
    d_terre: wgpu::BindGroupLayout,
    d_ciel: wgpu::BindGroupLayout,
    lisse: wgpu::Sampler,
    carte: wgpu::Sampler,
    /// Détail des nuages, commun à toutes les planètes, et de quoi le lire bout à bout.
    bruit: wgpu::TextureView,
    repete: wgpu::Sampler,
}

/// Effets que le joueur allume, éteint ou règle. L'image reste juste sans eux, sauf ce que chacun porte.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effets {
    /// Étoiles visibles même près d'une Terre en plein soleil. Sinon, comme un appareil photo.
    pub etoiles: bool,
    pub nuages: bool,
    /// Pas du volume des nuages. Zéro : couche plate, comme de très loin.
    pub pas_nuages: u32,
    /// Volume calculé pour chaque point de l'image, au lieu d'un sur quatre.
    pub nuages_pleins: bool,
    /// Petits cratères inventés sous la finesse des données lunaires.
    pub detail_lune: bool,
    pub ombres_nuages: bool,
    pub ombres_relief: bool,
    pub air: bool,
    pub villes: bool,
    /// Soleil et ciel dans l'eau.
    pub reflets: bool,
    pub relief: bool,
    /// Lumière diffusée par l'optique.
    pub halo: bool,
    /// Développement de l'image. Un : neutre.
    pub contraste: f32,
    pub couleur: f32,
}

impl Default for Effets {
    fn default() -> Self {
        Self {
            etoiles: true,
            nuages: true,
            pas_nuages: 20,
            nuages_pleins: false,
            detail_lune: true,
            ombres_nuages: true,
            ombres_relief: true,
            air: true,
            villes: true,
            reflets: true,
            relief: true,
            halo: true,
            contraste: 1.25,
            couleur: 1.15,
        }
    }
}

impl Effets {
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
            self.nuages_pleins,
            self.detail_lune,
        ]
        .iter()
        .enumerate()
        .map(|(i, &v)| u32::from(v) << i)
        .sum()
    }
}

/// Exposition d'un œil habitué au noir : quatre fois moins que la nuit complète, assez pour lire la Voie lactée.
pub const CIEL_VISIBLE: f32 = 100.0;

/// Programmes et réglages, communs à toutes les scènes.
pub struct Moteur {
    pub effets: Effets,
    atelier: Arc<Atelier>,
    d_halo: wgpu::BindGroupLayout,
    d_sortie: wgpu::BindGroupLayout,
    etoile: wgpu::RenderPipeline,
    roche: wgpu::RenderPipeline,
    terre_eteindre: wgpu::RenderPipeline,
    terre_ajouter: wgpu::RenderPipeline,
    nuager: wgpu::RenderPipeline,
    d_volume: wgpu::BindGroupLayout,
    voie: wgpu::RenderPipeline,
    etoiles: wgpu::RenderPipeline,
    halo_reduire: wgpu::RenderPipeline,
    halo_agrandir: wgpu::RenderPipeline,
    sortie: wgpu::RenderPipeline,
    compter: wgpu::ComputePipeline,
    adapter: wgpu::ComputePipeline,
    casiers: wgpu::Buffer,
    etat: wgpu::Buffer,
    reglage: wgpu::Buffer,
    image: wgpu::Buffer,
    r_sortie: wgpu::Buffer,
    g_image: wgpu::BindGroup,
    cible: Option<Cible>,
    chrono: Option<Chrono>,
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
    lumiere: wgpu::TextureView,
    /// Exposition appliquée à cette image. Celle du tampon d'état sert déjà à la suivante.
    appliquee: wgpu::Buffer,
    halo: Vec<wgpu::TextureView>,
    /// Volume des nuages, air au-dessus et en dessous, à demi-définition.
    volume: [wgpu::TextureView; 3],
    g_volume: wgpu::BindGroup,
    g_compter: wgpu::BindGroup,
    g_reduire: Vec<wgpu::BindGroup>,
    g_agrandir: Vec<wgpu::BindGroup>,
    g_sortie: wgpu::BindGroup,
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
        /// Distance du corps écran pour laquelle la lueur est calculée [m].
        calcule: f64,
    },
    Terre {
        atmosphere: Atmosphere,
        nuages: f64,
        villes: f64,
    },
}

struct CorpsGpu {
    genre: Genre,
    reglages: wgpu::Buffer,
    groupe: wgpu::BindGroup,
    /// Rang de ses deux archives de tuiles dans la scène.
    fines: [Option<usize>; 2],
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

const RELATIF_CORPS: usize = 6 * 16 + 2 * 16 + 4 * 16 + 3 * 16 + 2 * 16;

impl Moteur {
    pub fn new(p: &Peripherique, format: wgpu::TextureFormat) -> Result<Self, ErreurGpu> {
        p.surveiller(|| Self::creer(p, format))
    }

    fn creer(p: &Peripherique, format: wgpu::TextureFormat) -> Self {
        use Lien::{Cube, Filtre, Grille, Image, Pile, Stockage, Uniforme, Volume};
        use wgpu::BlendFactor as F;
        let constantes = include_str!("shaders/constantes.wgsl");
        let commun = include_str!("shaders/commun.wgsl");
        let corps = include_str!("shaders/corps.wgsl");
        let cartes = include_str!("shaders/cartes.wgsl");
        let tuiles = include_str!("shaders/tuiles.wgsl");
        let tout = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let points = wgpu::ShaderStages::FRAGMENT;
        let d_image = disposition(p, "image", tout, &[Uniforme, Stockage]);
        let d_etoile = disposition(p, "étoile", points, &[Uniforme]);
        let d_roche = disposition(
            p,
            "roche",
            points,
            &[
                Uniforme, Filtre, Image, Image, Uniforme, Uniforme, Grille, Pile, Grille, Pile, Volume,
                Filtre,
            ],
        );
        let d_terre = disposition(
            p,
            "terre",
            points,
            &[
                Uniforme, Uniforme, Image, Image, Image, Filtre, Filtre, Cube, Cube, Cube, Cube, Image,
                Grille, Pile, Grille, Pile, Volume, Filtre,
            ],
        );
        let d_volume = disposition(p, "volume", points, &[Image, Image, Image]);
        let d_ciel = disposition(p, "ciel", tout, &[Image, Filtre, Stockage]);
        let d_halo = disposition(p, "halo", points, &[Image, Filtre]);
        let d_sortie = disposition(p, "sortie", points, &[Image, Image, Filtre, Uniforme]);

        let m_etoile = module(
            p,
            "etoile",
            &[constantes, commun, corps, include_str!("shaders/etoile.wgsl")],
        );
        let m_roche = module(
            p,
            "roche",
            &[
                constantes,
                commun,
                corps,
                cartes,
                tuiles,
                include_str!("shaders/roche.wgsl"),
            ],
        );
        let m_terre = module(
            p,
            "terre",
            &[
                constantes,
                commun,
                corps,
                cartes,
                tuiles,
                AIR,
                include_str!("shaders/terre.wgsl"),
            ],
        );
        let m_ciel = module(
            p,
            "ciel",
            &[constantes, commun, include_str!("shaders/ciel.wgsl")],
        );
        let m_mesure = module(p, "mesure", &[include_str!("shaders/mesure.wgsl")]);
        let m_halo = module(p, "halo", &[include_str!("shaders/halo.wgsl")]);
        let m_sortie = module(p, "sortie", &[include_str!("shaders/sortie.wgsl")]);

        // Le canal alpha garde la part de ciel encore visible.
        let couvrir = melange((F::One, F::OneMinusSrcAlpha), (F::Zero, F::OneMinusSrcAlpha));
        let eteindre = melange((F::Dst, F::Zero), (F::DstAlpha, F::Zero));
        let ajouter = melange((F::One, F::One), (F::Zero, F::One));
        let derriere = melange((F::DstAlpha, F::One), (F::Zero, F::One));
        let agrandir = melange((F::Constant, F::OneMinusConstant), (F::Zero, F::One));
        let dessin =
            |module, sommets, points, dispositions: &[&wgpu::BindGroupLayout], melange, format, bande| {
                programme(
                    p,
                    &Dessin {
                        module,
                        sommets,
                        points,
                        dispositions,
                        format,
                        melange,
                        bande,
                        cibles: 1,
                    },
                )
            };
        let corps = |module, points, d, m| {
            dessin(
                module,
                "plein_ecran",
                points,
                &[&d_image, d],
                Some(m),
                LUMIERE,
                false,
            )
        };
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
        let image = vide(80, wgpu::BufferUsages::UNIFORM);
        let etat = p.tampon(
            &[DEPART.to_le_bytes(), [0; 4], [0; 4], [0; 4]].concat(),
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let g_image = groupe(
            p,
            &d_image,
            &[image.as_entire_binding(), etat.as_entire_binding()],
        );
        Self {
            etoile: corps(&m_etoile, "dessiner", &d_etoile, couvrir),
            roche: corps(&m_roche, "dessiner", &d_roche, couvrir),
            terre_eteindre: corps(&m_terre, "eteindre", &d_terre, eteindre),
            terre_ajouter: dessin(
                &m_terre,
                "plein_ecran",
                "ajouter",
                &[&d_image, &d_terre, &d_volume],
                Some(ajouter),
                LUMIERE,
                false,
            ),
            nuager: programme(
                p,
                &Dessin {
                    module: &m_terre,
                    sommets: "plein_ecran",
                    points: "nuager",
                    dispositions: &[&d_image, &d_terre],
                    format: LUMIERE,
                    melange: None,
                    bande: false,
                    cibles: 3,
                },
            ),
            d_volume,
            voie: corps(&m_ciel, "voie_lactee", &d_ciel, derriere),
            etoiles: dessin(
                &m_ciel,
                "poser",
                "briller",
                &[&d_image, &d_ciel],
                Some(derriere),
                LUMIERE,
                true,
            ),
            effets: Effets::default(),
            halo_reduire: dessin(&m_halo, "ecran", "reduire", &[&d_halo], None, LUMIERE, false),
            halo_agrandir: dessin(
                &m_halo,
                "ecran",
                "agrandir",
                &[&d_halo],
                Some(agrandir),
                LUMIERE,
                false,
            ),
            sortie: dessin(&m_sortie, "ecran", "afficher", &[&d_sortie], None, format, false),
            compter: calcul("compter"),
            adapter: calcul("adapter"),
            casiers: vide(176 * 4, wgpu::BufferUsages::STORAGE),
            etat,
            reglage: vide(16, wgpu::BufferUsages::UNIFORM),
            r_sortie: vide(16, wgpu::BufferUsages::UNIFORM),
            image,
            g_image,
            atelier: Arc::new(Atelier {
                d_etoile,
                d_roche,
                d_terre,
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
                bruit: envoyer_bruit(p),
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
        }
    }

    pub fn atelier(&self) -> &Arc<Atelier> {
        &self.atelier
    }

    fn preparer_cible(&mut self, p: &Peripherique, taille: (u32, u32)) {
        if self.cible.as_ref().is_some_and(|c| c.taille == taille) {
            return;
        }
        let texture = |l: u32, h: u32| {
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
                    format: LUMIERE,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let lumiere = texture(taille.0, taille.1);
        let halo: Vec<_> = (1..=NIVEAUX_HALO)
            .map(|n| texture(taille.0 >> n, taille.1 >> n))
            .collect();
        let volume = [(); 3].map(|()| texture(taille.0.div_ceil(2), taille.1.div_ceil(2)));
        let filtre = || wgpu::BindingResource::Sampler(&self.atelier.lisse);
        let lit = |v: &wgpu::TextureView| groupe(p, &self.d_halo, &[image(v), filtre()]);
        self.cible = Some(Cible {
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
                ],
            ),
            appliquee: p.tampon(&[0; 16], wgpu::BufferUsages::COPY_SRC),
            taille,
            g_volume: groupe(p, &self.d_volume, &volume.each_ref().map(image)),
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
        let taille = (d.taille.0.max(1), d.taille.1.max(1));
        self.preparer_cible(p, taille);
        let proj = Projection::new(d.cliche, taille.0, taille.1);
        self.ecrire_image(p, d, &proj);
        for f in &mut scene.fines {
            f.avancer(p, d.dt.as_secs_f32(), d.coupe);
        }
        let lots = scene.preparer(p, d.cliche, &proj);
        p.queue.write_buffer(
            &self.r_sortie,
            0,
            &octets(&[
                if self.effets.halo { DISPERSION } else { 0.0 },
                self.effets.contraste.into(),
                self.effets.couleur.into(),
                0.0,
            ]),
        );

        if d.coupe {
            for _ in 0..REPRISES {
                self.regler(p, d, true);
                let mut e = p
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                self.corps(&mut e, scene, &lots);
                self.mesurer(p, &mut e);
                self.accommoder(p, &mut e);
                p.queue.submit([e.finish()]);
            }
        }
        self.regler(p, d, false);
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.corps(&mut e, scene, &lots);
        self.mesurer(p, &mut e);
        self.ciel(&mut e, scene);
        if let Some(c) = &self.cible {
            e.copy_buffer_to_buffer(&self.etat, 0, &c.appliquee, 0, 16);
        }
        self.accommoder(p, &mut e);
        self.halo(&mut e);
        self.sortir(&mut e, d.vers);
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

    fn ecrire_image(&self, p: &Peripherique, d: &Demande<'_>, proj: &Projection) {
        let [droite, haut, arriere] = proj.axes.0;
        let b = d.cliche.beta;
        let v = [
            [proj.largeur, proj.hauteur, proj.focale, d.cliche.annees],
            [
                droite.x,
                droite.y,
                droite.z,
                f64::from(if self.effets.etoiles { CIEL_VISIBLE } else { 0.0 }),
            ],
            [haut.x, haut.y, haut.z, f64::from(self.effets.bits())],
            [arriere.x, arriere.y, arriere.z, f64::from(self.effets.pas_nuages)],
            [b.x, b.y, b.z, DISPERSION],
        ];
        p.queue.write_buffer(&self.image, 0, &octets(v.as_flattened()));
    }

    fn regler(&self, p: &Peripherique, d: &Demande<'_>, immediat: bool) {
        let v = [
            d.dt.as_secs_f64().min(1.0),
            d.cliche.correction,
            f64::from(u8::from(immediat)),
            // Points comptés : un sur quatre.
            f64::from(d.taille.0.div_ceil(2)) * f64::from(d.taille.1.div_ceil(2)),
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

    fn corps(&self, e: &mut wgpu::CommandEncoder, scene: &SceneGpu, lots: &[Lot]) {
        let Some(c) = &self.cible else { return };
        let vide = wgpu::LoadOp::Clear(wgpu::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        });
        let terre = lots
            .iter()
            .rfind(|l| matches!(scene.corps[l.corps].genre, Genre::Terre { .. }))
            .filter(|_| !self.effets.nuages_pleins);
        if let Some(l) = terre {
            let cibles = c.volume.each_ref().map(|view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: vide,
                        store: wgpu::StoreOp::Store,
                    },
                })
            });
            let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("air et nuages"),
                color_attachments: &cibles,
                timestamp_writes: self.chrono.as_ref().and_then(|c| c.marques(0, true, false)),
                ..Default::default()
            });
            let (x, y, largeur, hauteur) = l.rectangle;
            let (x1, y1) = ((x + largeur).div_ceil(2), (y + hauteur).div_ceil(2));
            r.set_scissor_rect(x / 2, y / 2, x1 - x / 2, y1 - y / 2);
            r.set_bind_group(0, &self.g_image, &[]);
            r.set_bind_group(1, &scene.corps[l.corps].groupe, &[]);
            r.set_pipeline(&self.nuager);
            r.draw(0..3, 0..1);
        }
        let mut r = self.passe(e, 0, (terre.is_none(), true), &c.lumiere, vide);
        r.set_bind_group(0, &self.g_image, &[]);
        r.set_bind_group(2, &c.g_volume, &[]);
        for l in lots {
            let c = &scene.corps[l.corps];
            let (x, y, largeur, hauteur) = l.rectangle;
            r.set_scissor_rect(x, y, largeur, hauteur);
            r.set_bind_group(1, &c.groupe, &[]);
            let programmes: &[_] = match c.genre {
                Genre::Etoile { .. } => &[&self.etoile],
                Genre::Roche { .. } => &[&self.roche],
                Genre::Terre { .. } => &[&self.terre_eteindre, &self.terre_ajouter],
            };
            for q in programmes {
                r.set_pipeline(q);
                r.draw(0..3, 0..1);
            }
        }
    }

    fn mesurer(&self, _p: &Peripherique, e: &mut wgpu::CommandEncoder) {
        let Some(c) = &self.cible else { return };
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        q.set_pipeline(&self.compter);
        q.set_bind_group(0, &c.g_compter, &[]);
        q.dispatch_workgroups(c.taille.0.div_ceil(16), c.taille.1.div_ceil(16), 1);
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
        r.set_bind_group(0, &self.g_image, &[]);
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
        let mut r = self.passe(e, 3, (true, true), vers, wgpu::LoadOp::Clear(wgpu::Color::BLACK));
        r.set_pipeline(&self.sortie);
        r.set_bind_group(0, &c.g_sortie, &[]);
        r.draw(0..3, 0..1);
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
            Pret::Relief(r) => Ok((envoyer_relief(p, r), r.bornes())),
            _ => Err(absent(f)),
        };
        let cube = |dossier: &str| {
            let noms = faces(dossier);
            let prets = noms.iter().map(|f| lire(f)).collect::<Result<Vec<_>, _>>()?;
            let mut t = Vec::new();
            for (f, p) in noms.iter().zip(&prets) {
                let Pret::Texture(x) = &**p else {
                    return Err(absent(f));
                };
                t.push(x);
            }
            envoyer(p, &t)
        };
        let mut fines: Vec<Fines> = Vec::new();
        let mut ouvrir = |nom: &Option<String>, nature: Nature| {
            let table = nom.as_ref().and_then(|n| Some((n, archives.tables.get(n)?)));
            match table {
                Some((n, t)) => {
                    let f = Fines::new(p, n, nature, Arc::clone(t), archives.pile);
                    let vues = (f.vue_grille.clone(), f.vue_pile.clone());
                    fines.push(f);
                    (vues, Some(fines.len() - 1))
                }
                None => {
                    let (pile, grille) = absentes(p, nature);
                    ((grille, pile), None)
                }
            }
        };
        let mut corps = Vec::new();
        for c in &scene.corps {
            let mut siennes = [None; 2];
            let reglages = p.tampon(&vec![0; RELATIF_CORPS], wgpu::BufferUsages::UNIFORM);
            let filtre = |s| wgpu::BindingResource::Sampler(s);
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
                    let (vues_couleur, a) = ouvrir(couleur_fine, Nature::Couleur(Codage::Lineaire));
                    let (vues_relief, b) = ouvrir(relief_fin, Nature::Hauteurs);
                    siennes = [a, b];
                    let Pret::Albedo(t, moyenne) = &*lire(couleur)? else {
                        return Err(absent(couleur));
                    };
                    let albedo = noter(envoyer(p, &[t])?);
                    let (carte, bornes) = relief(hauteurs)?;
                    let carte = noter(carte);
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
                            image(&vues_couleur.0),
                            image(&vues_couleur.1),
                            image(&vues_relief.0),
                            image(&vues_relief.1),
                            image(&self.bruit),
                            filtre(&self.repete),
                        ],
                    );
                    let genre = Genre::Roche {
                        albedo: *albedo_geometrique,
                        facteur: albedo_geometrique / moyenne,
                        hauteurs: (bornes.0.into(), bornes.1.into()),
                        penombre,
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
                    luminance_nuit,
                    altitude_nuages,
                    atmosphere,
                } => {
                    let (vues_jour, a) = ouvrir(jour_fin, Nature::Couleur(Codage::Srgb));
                    let (vues_eau, b) = ouvrir(eau_fine, Nature::Grandeur);
                    siennes = [a, b];
                    let tables = Tables::calculer(p, atmosphere, c.figure.demi_grand_axe().0);
                    let cartes = [jour, nuages, nuit, eau]
                        .map(|d| cube(d).map(&mut noter))
                        .into_iter()
                        .collect::<Result<Vec<_>, _>>()?;
                    let carte = noter(relief(hauteurs)?.0);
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
                            image(&vues_jour.0),
                            image(&vues_jour.1),
                            image(&vues_eau.0),
                            image(&vues_eau.1),
                            image(&self.bruit),
                            filtre(&self.repete),
                        ],
                    );
                    let genre = Genre::Terre {
                        atmosphere: *atmosphere,
                        nuages: *altitude_nuages,
                        villes: *luminance_nuit,
                    };
                    (genre, g)
                }
            };
            corps.push(CorpsGpu {
                genre,
                reglages,
                groupe,
                fines: siennes,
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
        })
    }
}

/// Tables des archives de tuiles ouvertes, par nom, et tuiles gardées en mémoire graphique pour chacune.
#[derive(Clone, Debug, Default)]
pub struct Archives {
    pub tables: HashMap<String, Arc<Table>>,
    pub pile: u32,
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
    /// Mémoire graphique des cartes et des étoiles [octets].
    pub fn octets(&self) -> u64 {
        self.octets
    }

    /// Tuiles que ce cliché demande et qui manquent encore. L'hôte les lit et les rend par [`SceneGpu::poser`].
    pub fn demander(&mut self, c: &Cliche, taille: (u32, u32)) -> Vec<DemandeTuile> {
        self.image += 1;
        let proj = Projection::new(c, taille.0.max(1), taille.1.max(1));
        let mut demandes = Vec::new();
        for (i, corps) in self.corps.iter().enumerate().take(c.corps.len()) {
            let vu = &c.corps[i];
            let relief = match corps.genre {
                Genre::Roche { hauteurs, .. } => hauteurs.1.max(0.0),
                _ => 9_000.0,
            };
            if proj.rectangle(vu.vers, vu.rayons.0 + relief).is_none() {
                continue;
            }
            for f in corps.fines.into_iter().flatten() {
                demandes.extend(self.fines[f].demander(vu, &proj, relief, self.image, f));
            }
        }
        demandes
    }

    /// Range une tuile demandée. `None` : illisible.
    pub fn poser(&mut self, p: &Peripherique, carte: usize, cle: Cle, tuile: Option<&Tuile>) {
        let image = self.image;
        if let Some(f) = self.fines.get_mut(carte) {
            f.poser(p, cle, tuile, image);
        }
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
        // Un corps éclipsé n'éclaire plus ses voisins.
        let libre: f64 = (0..self.corps.len())
            .filter(|&k| k != j && k != s && v.voisins[k].scalaire(v.voisins[s]) > 0.0)
            .map(|k| {
                let taille = |k: usize| asin((c.corps[k].rayons.0 / v.voisins[k].norme()).min(1.0));
                photometrie::part_visible(taille(s), taille(k), angle(v.voisins[k], v.voisins[s]))
            })
            .product();
        photometrie::clair(
            eclairement * libre / (d * d),
            albedo,
            air,
            phase,
            v.rayons.0 / vers.norme(),
        )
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
            .filter(|x| x.1[1] > 1e-6);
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
                facteur,
                hauteurs,
                penombre,
                calcule,
                ..
            } => {
                n.extend([1.0 / rayon, hauteurs.0 / rayon, hauteurs.1 / rayon, *facteur]);
                let visible = (hauteurs.1 - hauteurs.0) * points_par_metre > 0.4;
                n.extend([
                    f64::from(u8::from(visible)),
                    0.0,
                    f64::from(u8::from(air.is_some())),
                    vers_soleil,
                ]);
                if let Some((a, r, d)) = air
                    && (d / *calcule - 1.0).abs() > 0.005
                {
                    let t = photometrie::penombre(&a, r, d, taille);
                    let o: Vec<u8> = t.as_flattened().iter().flat_map(|x| x.to_le_bytes()).collect();
                    p.queue.write_buffer(penombre, 0, &o);
                    *calcule = d;
                }
            }
            Genre::Terre { nuages, villes, .. } => {
                // Vent moyen de 7 m/s : pente quadratique de Cox et Munk.
                n.extend([1.0 / rayon, *nuages / rayon, *villes, 0.003 + 0.005_12 * 7.0]);
                n.extend([0.0, 0.0, 0.0, vers_soleil]);
            }
        }
        for f in self.corps[i].fines {
            match f.map(|f| self.fines[f].niveaux()) {
                Some((a, b)) => n.extend([a, b, 1.0, 0.0]),
                None => n.extend([1.0, 0.0, 0.0, 0.0]),
            }
        }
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

    #[test]
    fn etapes_entrelacees_comptees_une_fois() {
        // La deuxième commence pendant la première, la troisième n'a rien à faire, la dernière est normale.
        let d = durees(&[100, 200, 120, 260, 130, 250, 270, 300], 2.0);
        assert_eq!(d.map(|d| d.as_nanos()), [200, 120, 0, 80]);
        assert_eq!(d.iter().sum::<Duration>(), Duration::from_nanos(400));
    }
}
