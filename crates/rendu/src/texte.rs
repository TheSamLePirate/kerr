//! Texte de l'interface : un atlas rempli à la demande, une page par image.
//!
//! Chaque signe est dessiné à sa taille finale, posé sur des points entiers. Rien n'est agrandi.

use std::collections::HashMap;

use fontdue::{Font, FontSettings};

use crate::peripherique::{ErreurGpu, Peripherique};

/// Côté de l'atlas. Plein, il repart de zéro à l'image suivante.
const COTE: u32 = 1024;
const TAILLE_SIGNE: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Police {
    Texte,
    /// Chiffres et lettres de même largeur, pour les valeurs qui changent.
    Chasse,
}

/// Couleur sRGB et opacité.
pub type Couleur = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Signe {
    place: [f32; 4],
    source: [f32; 4],
    couleur: Couleur,
}

#[derive(Clone, Copy, Debug)]
struct Case {
    x: u32,
    y: u32,
    largeur: u32,
    hauteur: u32,
    /// Du point d'écriture au coin haut gauche.
    decalage: (f32, f32),
}

/// Mots et aplats d'une image, dans l'ordre où ils se recouvrent.
#[derive(Clone, Debug, Default)]
pub struct Page {
    mots: Vec<Mot>,
}

#[derive(Clone, Debug)]
enum Mot {
    Texte {
        police: Police,
        corps: f32,
        x: f32,
        y: f32,
        texte: String,
        couleur: Couleur,
    },
    Aplat {
        place: [f32; 4],
        couleur: Couleur,
    },
}

impl Page {
    /// `y` est la ligne d'écriture. Les tailles sont en points de l'image.
    pub fn ecrire(
        &mut self,
        police: Police,
        corps: f32,
        (x, y): (f32, f32),
        texte: impl Into<String>,
        couleur: Couleur,
    ) {
        self.mots.push(Mot::Texte {
            police,
            corps,
            x,
            y,
            texte: texte.into(),
            couleur,
        });
    }
    /// Rectangle plein : x, y, largeur, hauteur.
    pub fn remplir(&mut self, place: [f32; 4], couleur: Couleur) {
        self.mots.push(Mot::Aplat { place, couleur });
    }
}

pub struct Plume {
    polices: [Font; 2],
    cases: HashMap<(Police, char, u32), Option<Case>>,
    /// Rangée en cours de l'atlas : abscisse libre, haut et hauteur.
    rangee: (u32, u32, u32),
    atlas: wgpu::Texture,
    programme: wgpu::RenderPipeline,
    groupe: wgpu::BindGroup,
    taille: wgpu::Buffer,
    signes: wgpu::Buffer,
}

impl Plume {
    pub fn new(
        p: &Peripherique,
        format: wgpu::TextureFormat,
        texte: &[u8],
        chasse: &[u8],
    ) -> Result<Self, ErreurGpu> {
        let police = |o: &[u8]| {
            Font::from_bytes(o, FontSettings::default())
                .map_err(|e| ErreurGpu::Validation(format!("police : {e}")))
        };
        let polices = [police(texte)?, police(chasse)?];
        p.surveiller(|| Self::creer(p, format, polices))
    }

    fn creer(p: &Peripherique, format: wgpu::TextureFormat, polices: [Font; 2]) -> Self {
        let atlas = p.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("atlas"),
            size: wgpu::Extent3d {
                width: COTE,
                height: COTE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("texte"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/texte.wgsl").into()),
        });
        let attributs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let programme = p.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("texte"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("poser"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: TAILLE_SIGNE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributs,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("remplir"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let taille = p.tampon(&[0; 16], wgpu::BufferUsages::UNIFORM);
        let groupe = p.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &programme.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: taille.as_entire_binding(),
                },
            ],
        });
        Self {
            polices,
            cases: HashMap::new(),
            rangee: (0, 0, 0),
            atlas,
            programme,
            groupe,
            taille,
            signes: p.tampon(&[0; TAILLE_SIGNE * 256], wgpu::BufferUsages::VERTEX),
        }
    }

    fn police(&self, p: Police) -> &Font {
        &self.polices[p as usize]
    }

    /// Largeur d'un texte [points].
    pub fn largeur(&self, police: Police, corps: f32, texte: &str) -> f32 {
        let f = self.police(police);
        texte
            .chars()
            .map(|c| f.metrics(c, corps).advance_width.round())
            .sum()
    }

    /// Place du signe dans l'atlas. `None` : signe vide, comme l'espace, ou atlas plein.
    fn case(&mut self, p: &Peripherique, police: Police, c: char, corps: f32) -> Option<Case> {
        let cle = (police, c, corps.to_bits());
        if let Some(x) = self.cases.get(&cle) {
            return *x;
        }
        let (m, points) = self.police(police).rasterize(c, corps);
        let (l, h) = (m.width as u32, m.height as u32);
        if l == 0 || h == 0 {
            self.cases.insert(cle, None);
            return None;
        }
        if self.rangee.0 + l + 1 > COTE {
            self.rangee = (0, self.rangee.1 + self.rangee.2 + 1, 0);
        }
        if self.rangee.1 + h > COTE || l > COTE {
            return None;
        }
        let case = Case {
            x: self.rangee.0,
            y: self.rangee.1,
            largeur: l,
            hauteur: h,
            decalage: (m.xmin as f32, -(m.ymin as f32) - h as f32),
        };
        p.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: case.x,
                    y: case.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &points,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(l),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: l,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.rangee.0 += l + 1;
        self.rangee.2 = self.rangee.2.max(h);
        self.cases.insert(cle, Some(case));
        Some(case)
    }

    /// Pose la page sur une image déjà terminée.
    pub fn poser(
        &mut self,
        p: &Peripherique,
        page: &Page,
        vers: &wgpu::TextureView,
        taille: (u32, u32),
    ) -> Result<(), ErreurGpu> {
        p.surveiller(|| {
            if self.rangee.1 > COTE * 3 / 4 {
                self.cases.clear();
                self.rangee = (0, 0, 0);
            }
            let mut signes = Vec::new();
            for m in &page.mots {
                self.composer(p, m, &mut signes);
            }
            if signes.is_empty() {
                return;
            }
            let octets: Vec<u8> = signes
                .iter()
                .flat_map(|s| [s.place, s.source, s.couleur])
                .flatten()
                .flat_map(f32::to_le_bytes)
                .collect();
            if self.signes.size() < octets.len() as u64 {
                self.signes = p.tampon(
                    &vec![0; octets.len().next_power_of_two()],
                    wgpu::BufferUsages::VERTEX,
                );
            }
            p.queue.write_buffer(&self.signes, 0, &octets);
            let t = [taille.0 as f32, taille.1 as f32, 0.0, 0.0];
            p.queue
                .write_buffer(&self.taille, 0, &t.map(f32::to_le_bytes).concat());
            let mut e = p
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("texte"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: vers,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                r.set_pipeline(&self.programme);
                r.set_bind_group(0, &self.groupe, &[]);
                r.set_vertex_buffer(0, self.signes.slice(..));
                r.draw(0..4, 0..signes.len() as u32);
            }
            p.queue.submit([e.finish()]);
        })
    }

    fn composer(&mut self, p: &Peripherique, m: &Mot, signes: &mut Vec<Signe>) {
        match m {
            Mot::Aplat { place, couleur } => signes.push(Signe {
                place: *place,
                source: [0.0; 4],
                couleur: *couleur,
            }),
            Mot::Texte {
                police,
                corps,
                x,
                y,
                texte,
                couleur,
            } => {
                let (mut x, y) = (x.round(), y.round());
                // Toutes les ombres d'abord : celle d'une lettre ne passe pas sur sa voisine.
                let (mut ombres, mut lettres) = (Vec::new(), Vec::new());
                for c in texte.chars() {
                    if let Some(k) = self.case(p, *police, c, *corps) {
                        let signe = |(dx, dy): (f32, f32), couleur: Couleur| Signe {
                            place: [
                                x + k.decalage.0 + dx,
                                y + k.decalage.1 + dy,
                                k.largeur as f32,
                                k.hauteur as f32,
                            ],
                            source: [k.x as f32, k.y as f32, k.largeur as f32, k.hauteur as f32],
                            couleur,
                        };
                        // Un liseré sombre : le texte se lit aussi sur un nuage en plein soleil.
                        let d = (*corps / 20.0).round().max(1.0);
                        for ecart in [
                            (-d, 0.0),
                            (d, 0.0),
                            (0.0, -d),
                            (0.0, d),
                            (d, d),
                            (-d, d),
                            (d, -d),
                            (-d, -d),
                        ] {
                            ombres.push(signe(ecart, [0.0, 0.0, 0.0, 0.5 * couleur[3]]));
                        }
                        lettres.push(signe((0.0, 0.0), *couleur));
                    }
                    x += self.police(*police).metrics(c, *corps).advance_width.round();
                }
                signes.append(&mut ombres);
                signes.append(&mut lettres);
            }
        }
    }
}
