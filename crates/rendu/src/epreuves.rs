//! Petites scènes au résultat connu d'avance. Elles vérifient un adaptateur et son pilote, pas une performance.
//!
//! Chaque épreuve accepte un défaut injecté dans ses entrées. Une épreuve qui ne le voit pas ne prouve rien.

use crate::peripherique::{ErreurGpu, Peripherique};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Echec {
    Gpu(ErreurGpu),
    /// Le GPU a répondu, le résultat est faux.
    Ecart(String),
}

impl From<ErreurGpu> for Echec {
    fn from(e: ErreurGpu) -> Self {
        Self::Gpu(e)
    }
}

type Verdict = Result<(), Echec>;

pub struct Epreuve {
    pub nom: &'static str,
    executer: fn(&Peripherique, bool) -> Verdict,
}

pub const EPREUVES: [Epreuve; 5] = [
    Epreuve {
        nom: "occultation, profondeur inversée",
        executer: occultation,
    },
    Epreuve {
        nom: "calcul indirect, de zéro à plusieurs groupes",
        executer: indirect,
    },
    Epreuve {
        nom: "lecture exacte d'une texture",
        executer: texture,
    },
    Epreuve {
        nom: "profondeur de 10 cm à un million de km",
        executer: profondeur,
    },
    Epreuve {
        nom: "rayons sur la Terre depuis l'orbite",
        executer: rayons,
    },
];

impl Epreuve {
    /// Joue l'épreuve saine, puis avec son défaut injecté.
    pub fn juger(&self, p: &Peripherique) -> Verdict {
        (self.executer)(p, false)?;
        match (self.executer)(p, true) {
            Err(Echec::Ecart(_)) => Ok(()),
            Err(e) => Err(e),
            Ok(()) => Err(Echec::Ecart(
                "épreuve invalide : le défaut injecté n'est pas vu".into(),
            )),
        }
    }
}

fn comparer(ok: bool, detail: impl FnOnce() -> String) -> Verdict {
    if ok { Ok(()) } else { Err(Echec::Ecart(detail())) }
}

fn octets(mots: &[u32]) -> Vec<u8> {
    mots.iter().flat_map(|m| m.to_le_bytes()).collect()
}
fn reels(o: &[u8]) -> Vec<f32> {
    o.as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect()
}

fn lisible(p: &Peripherique, taille: u64) -> wgpu::Buffer {
    p.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lecture"),
        size: taille,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

/// Exécute un noyau : sortie en liaison 0, entrées à la suite. `groupes` passe par un ordre indirect.
fn calculer(
    p: &Peripherique,
    wgsl: &str,
    entrees: &[wgpu::BindingResource],
    sortie: u64,
    groupes: [u32; 3],
) -> Result<Vec<u8>, ErreurGpu> {
    let tampon = p.surveiller(|| {
        let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("épreuve"),
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let pipeline = p
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("épreuve"),
                layout: None,
                module: &module,
                entry_point: Some("principal"),
                compilation_options: Default::default(),
                cache: None,
            });
        let resultat = p.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("résultat"),
            size: sortie,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let indirect = p.tampon(&octets(&groupes), wgpu::BufferUsages::INDIRECT);
        let mut liaisons = vec![wgpu::BindGroupEntry {
            binding: 0,
            resource: resultat.as_entire_binding(),
        }];
        liaisons.extend(entrees.iter().enumerate().map(|(i, r)| wgpu::BindGroupEntry {
            binding: i as u32 + 1,
            resource: r.clone(),
        }));
        let groupe = p.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("épreuve"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &liaisons,
        });
        let lecture = lisible(p, sortie);
        let mut e = p.device.create_command_encoder(&Default::default());
        {
            let mut passe = e.begin_compute_pass(&Default::default());
            passe.set_pipeline(&pipeline);
            passe.set_bind_group(0, &groupe, &[]);
            passe.dispatch_workgroups_indirect(&indirect, 0);
        }
        e.copy_buffer_to_buffer(&resultat, 0, &lecture, 0, sortie);
        p.queue.submit([e.finish()]);
        lecture
    })?;
    p.lire(&tampon)
}

fn stockage(p: &Peripherique, contenu: &[u8]) -> Result<wgpu::Buffer, ErreurGpu> {
    p.surveiller(|| p.tampon(contenu, wgpu::BufferUsages::STORAGE))
}

const COTE: u32 = 64;

/// Un rectangle proche couvre la moitié gauche, un plan lointain dessiné après lui couvre tout.
fn occultation(p: &Peripherique, defaut: bool) -> Verdict {
    const WGSL: &str = "
struct S { @builtin(position) p: vec4f, @location(0) @interpolate(flat) i: u32 }
@vertex fn sommet(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> S {
    let coin = vec2f(f32(v & 1u), f32(v >> 1u));
    // Instance 0 : proche (profondeur inversée 0,8), moitié gauche. Instance 1 : loin (0,2), tout l'écran.
    let droite = select(1.0, 0.0, i == 0u);
    let p = vec4f(mix(-1.0, droite, coin.x), mix(-1.0, 1.0, coin.y), select(0.2, 0.8, i == 0u), 1.0);
    return S(p, i);
}
@fragment fn couleur(s: S) -> @location(0) vec4f {
    return select(vec4f(0.0, 1.0, 0.0, 1.0), vec4f(1.0, 0.0, 0.0, 1.0), s.i == 0u);
}";
    let tampon = p.surveiller(|| {
        let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("occultation"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        });
        let cible = |format, usage| {
            p.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("cible"),
                size: wgpu::Extent3d {
                    width: COTE,
                    height: COTE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let couleur = cible(wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::COPY_SRC);
        let fond = cible(wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::empty());
        let compare = if defaut {
            wgpu::CompareFunction::Always
        } else {
            wgpu::CompareFunction::Greater
        };
        let pipeline = p.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("occultation"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("sommet"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("couleur"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let lecture = lisible(p, u64::from(COTE * COTE * 4));
        let (vue, vue_fond) = (
            couleur.create_view(&Default::default()),
            fond.create_view(&Default::default()),
        );
        let mut e = p.device.create_command_encoder(&Default::default());
        {
            let mut passe = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("occultation"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &vue,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                // Profondeur inversée : l'infini vaut 0.
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &vue_fond,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            passe.set_pipeline(&pipeline);
            passe.draw(0..4, 0..2);
        }
        e.copy_texture_to_buffer(
            couleur.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &lecture,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(COTE * 4),
                    rows_per_image: None,
                },
            },
            couleur.size(),
        );
        p.queue.submit([e.finish()]);
        lecture
    })?;
    let image = p.lire(&tampon)?;
    for (i, pixel) in image.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (i as u32 % COTE, i as u32 / COTE);
        let attendu = if x < COTE / 2 {
            [255, 0, 0, 255]
        } else {
            [0, 255, 0, 255]
        };
        comparer(*pixel == attendu, || {
            format!("pixel ({x}, {y}) : {pixel:?} au lieu de {attendu:?}")
        })?;
    }
    Ok(())
}

fn indirect(p: &Peripherique, defaut: bool) -> Verdict {
    const WGSL: &str = "
@group(0) @binding(0) var<storage, read_write> compte: atomic<u32>;
@compute @workgroup_size(8) fn principal() { atomicAdd(&compte, 1u); }";
    for (groupes, attendu) in [([0, 1, 1], 0), ([3, 0, 5], 0), ([1, 1, 1], 8), ([3, 2, 4], 192)] {
        let groupes = if defaut && attendu == 192 {
            [3, 2, 3]
        } else {
            groupes
        };
        let r = calculer(p, WGSL, &[], 4, groupes)?;
        let n = u32::from_le_bytes([r[0], r[1], r[2], r[3]]);
        comparer(n == attendu, || {
            format!("{groupes:?} groupes : {n} invocations au lieu de {attendu}")
        })?;
    }
    Ok(())
}

fn texture(p: &Peripherique, defaut: bool) -> Verdict {
    const WGSL: &str = "
@group(0) @binding(0) var<storage, read_write> sortie: array<u32>;
@group(0) @binding(1) var image: texture_2d<f32>;
@compute @workgroup_size(8, 4) fn principal(@builtin(global_invocation_id) i: vec3u) {
    sortie[i.y * 8u + i.x] = pack4x8unorm(textureLoad(image, i.xy, 0));
}";
    // Chaque texel est différent : une inversion d'axe ou de canal se voit.
    let attendu: Vec<u8> = (0..128u32).map(|i| (i * 7 % 256) as u8).collect();
    let mut contenu = attendu.clone();
    if defaut {
        contenu[77] ^= 1;
    }
    let vue = p.surveiller(|| {
        let d = wgpu::TextureDescriptor {
            label: Some("mire"),
            size: wgpu::Extent3d {
                width: 8,
                height: 4,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        };
        let t = p.device.create_texture(&d);
        let rangees = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(32),
            rows_per_image: None,
        };
        p.queue
            .write_texture(t.as_image_copy(), &contenu, rangees, d.size);
        t.create_view(&Default::default())
    })?;
    let lu = calculer(
        p,
        WGSL,
        &[wgpu::BindingResource::TextureView(&vue)],
        128,
        [1, 1, 1],
    )?;
    let premier = lu.iter().zip(&attendu).position(|(a, b)| a != b);
    comparer(premier.is_none(), || {
        format!("octet {premier:?} de la texture différent")
    })
}

/// Profondeur inversée à plan lointain infini, relue en distance.
fn profondeur(p: &Peripherique, defaut: bool) -> Verdict {
    const WGSL: &str = "
@group(0) @binding(0) var<storage, read_write> sortie: array<f32>;
@group(0) @binding(1) var<storage, read> distances: array<f32>;
@group(0) @binding(2) var<storage, read> proche: f32;
@compute @workgroup_size(64) fn principal(@builtin(global_invocation_id) i: vec3u) {
    sortie[i.x] = proche / (proche / distances[i.x]);
}";
    // Dix décades, de 10 cm à 10⁹ m.
    let d: Vec<f32> = (0..1024)
        .map(|i| 0.1 * (1.0 + (i % 100) as f32 / 11.0) * 10f32.powi(i / 100))
        .collect();
    let entree = stockage(p, &d.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>())?;
    let proche = stockage(p, &0.05f32.to_le_bytes())?;
    let r = reels(&calculer(
        p,
        WGSL,
        &[entree.as_entire_binding(), proche.as_entire_binding()],
        4096,
        [16, 1, 1],
    )?);
    for (lu, voulu) in r.iter().zip(&d) {
        let voulu = if defaut { voulu * 1.000_01 } else { *voulu };
        // Deux divisions à 2,5 ulp chacune selon WGSL, plus l'arrondi des opérandes.
        comparer((lu - voulu).abs() <= 8.0 * f32::EPSILON * voulu, || {
            format!("{lu} m au lieu de {voulu} m")
        })?;
    }
    Ok(())
}

/// 4 096 rayons depuis 400 km d'altitude, comparés à un calcul en double précision sur le processeur.
fn rayons(p: &Peripherique, defaut: bool) -> Verdict {
    const WGSL: &str = "
@group(0) @binding(0) var<storage, read_write> sortie: array<f32>;
// Rayon de la sphère et altitude de l'œil [m].
@group(0) @binding(1) var<storage, read> scene: vec2f;
@compute @workgroup_size(8, 8) fn principal(@builtin(global_invocation_id) i: vec3u) {
    let d = normalize(vec3f((vec2f(i.xy) + 0.5) / 32.0 - 1.0, -0.3));
    let R = scene.x;
    let h = scene.y;
    // Le centre est loin : c = |o|² - R² s'écrit h (2R + h), sans soustraire deux grands nombres.
    let b = d.z * (R + h);
    let c = h * (2.0 * R + h);
    let delta = b * b - c;
    sortie[i.y * 64u + i.x] = select(c / (-b + sqrt(max(delta, 0.0))), -1.0, delta < 0.0 || b > 0.0);
}";
    let (rayon, h) = (6_378_137f64, 400_000f64);
    let scene: Vec<u8> = [rayon as f32, h as f32]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect();
    let entree = stockage(p, &scene)?;
    let r = reels(&calculer(
        p,
        WGSL,
        &[entree.as_entire_binding()],
        16_384,
        [8, 8, 1],
    )?);
    let rayon = if defaut { rayon + 1_000.0 } else { rayon };
    let mut touches = 0;
    for (i, lu) in r.iter().enumerate() {
        let axe = |n: usize| (n as f64 + 0.5) / 32.0 - 1.0;
        let d = [axe(i % 64), axe(i / 64), -0.3];
        let b = d[2] / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * (rayon + h);
        let c = h * (2.0 * rayon + h);
        let delta = b * b - c;
        // Au ras du limbe, un bit décide entre le sol et le ciel : ces rayons ne jugent pas l'adaptateur.
        if delta.abs() < 1e-4 * c {
            continue;
        }
        let voulu = if delta < 0.0 {
            -1.0
        } else {
            c / (-b + delta.sqrt())
        };
        touches += usize::from(voulu > 0.0);
        let ecart = (f64::from(*lu) - voulu).abs();
        comparer(ecart <= 2e-5 * voulu.abs(), || {
            format!("rayon {i} : {lu} m au lieu de {voulu:.1} m")
        })?;
    }
    comparer((500..4000).contains(&touches), || {
        format!("{touches} rayons au sol : scène mal cadrée")
    })
}

/// Un shader invalide est une erreur rendue, et le périphérique sert encore.
pub fn shader_invalide(p: &Peripherique) -> Verdict {
    let r = calculer(
        p,
        "@compute @workgroup_size(1) fn principal() { inconnue(); }",
        &[],
        4,
        [1, 1, 1],
    );
    comparer(matches!(r, Err(ErreurGpu::Validation(_))), || {
        format!("shader invalide accepté : {r:?}")
    })?;
    indirect(p, false)
}

/// Le périphérique tombe : l'appelant l'apprend, puis en rouvre un qui fonctionne.
pub fn perte_et_reprise(
    p: Peripherique,
    rouvrir: impl FnOnce() -> Result<Peripherique, ErreurGpu>,
) -> Verdict {
    p.provoquer_perte();
    let r = indirect(&p, false);
    comparer(matches!(r, Err(Echec::Gpu(ErreurGpu::Perdu(_)))), || {
        format!("perte non signalée : {r:?}")
    })?;
    drop(p);
    indirect(&rouvrir()?, false)
}
