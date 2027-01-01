//! Prendre l'image montrée à l'écran, à la taille d'un film, sans jamais attendre la carte graphique.
//!
//! Quatre tampons tournent. La carte y dépose l'image réduite ; qui filme la lit quand elle est arrivée, puis rend le tampon en le lâchant.
//! S'ils sont tous pris, l'image manque au film : le jeu, lui, ne ralentit pas.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use crate::peripherique::Peripherique;

const TAMPONS: usize = 4;
/// Ce que l'encodeur attend : bleu, vert, rouge, alpha.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// Une image arrivée en mémoire. La lâcher rend son tampon.
pub struct ImageDeFilm {
    tampon: Option<wgpu::Buffer>,
    rendre: Sender<wgpu::Buffer>,
    arrivee: bool,
    /// Octets d'une rangée, points et bourrage.
    pub pas: usize,
    /// Depuis le début du film.
    pub instant: Duration,
}

impl ImageDeFilm {
    /// Rien si la carte n'a pas pu la rendre.
    pub fn lire<R>(&self, f: impl FnOnce(&[u8]) -> R) -> Option<R> {
        let t = self.tampon.as_ref().filter(|_| self.arrivee)?;
        let vue = t.slice(..).get_mapped_range().ok()?;
        Some(f(&vue))
    }
}

impl Drop for ImageDeFilm {
    fn drop(&mut self) {
        if let Some(t) = self.tampon.take() {
            t.unmap();
            // Plus personne ne filme : le tampon disparaît.
            let _ = self.rendre.send(t);
        }
    }
}

pub struct Camera {
    ecran: wgpu::Texture,
    film: wgpu::Texture,
    vue: wgpu::TextureView,
    programme: wgpu::RenderPipeline,
    groupe: wgpu::BindGroup,
    pas: u32,
    libres: Receiver<wgpu::Buffer>,
    rendre: Sender<wgpu::Buffer>,
    vers: Sender<ImageDeFilm>,
}

/// Taille du film pour cet écran : sa forme, `hauteur` points au plus, et des nombres pairs.
pub fn taille((l, h): (u32, u32), hauteur: u32) -> (u32, u32) {
    let pair = |v: f64| ((v / 2.0).round() as u32 * 2).max(16);
    let part = (f64::from(hauteur) / f64::from(h.max(1))).min(1.0);
    (pair(f64::from(l) * part), pair(f64::from(h) * part))
}

impl Camera {
    /// `ecran` : une image comme celles qu'il faudra prendre, qui se laisse copier. Les images arrivées partent par `vers`.
    pub fn new(
        p: &Peripherique,
        ecran: &wgpu::Texture,
        taille: (u32, u32),
        vers: Sender<ImageDeFilm>,
    ) -> Result<Self, String> {
        if !ecran.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return Err("cet écran ne se laisse pas filmer".into());
        }
        let texture = |(width, height), format, usage| {
            p.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("film"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let copie = texture(
            (ecran.width(), ecran.height()),
            ecran.format(),
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let film = texture(
            taille,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let m = crate::moteur::module(p, "film", &[include_str!("shaders/film.wgsl")]);
        let programme = p.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("film"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("couvrir"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("reduire"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("LARGEUR", f64::from(taille.0)), ("HAUTEUR", f64::from(taille.1))],
                    ..Default::default()
                },
                targets: &[Some(FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let groupe = crate::moteur::groupe(
            p,
            &programme.get_bind_group_layout(0),
            &[
                crate::moteur::image(&copie.create_view(&wgpu::TextureViewDescriptor::default())),
                wgpu::BindingResource::Sampler(&crate::tables::lisse(p)),
            ],
        );
        let pas = (4 * taille.0).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let (rendre, libres) = channel();
        for _ in 0..TAMPONS {
            let t = p.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("film"),
                size: u64::from(pas) * u64::from(taille.1),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let _ = rendre.send(t);
        }
        Ok(Self {
            vue: film.create_view(&wgpu::TextureViewDescriptor::default()),
            ecran: copie,
            film,
            programme,
            groupe,
            pas,
            libres,
            rendre,
            vers,
        })
    }

    /// L'écran a-t-il encore la même forme ?
    pub fn convient(&self, ecran: &wgpu::Texture) -> bool {
        ecran.size() == self.ecran.size() && ecran.format() == self.ecran.format()
    }

    /// Prend cette image, déjà dessinée mais pas encore montrée. Faux : tous les tampons sont pris, elle manque au film.
    pub fn prendre(&self, p: &Peripherique, ecran: &wgpu::Texture, instant: Duration) -> bool {
        let Ok(tampon) = self.libres.try_recv() else {
            return false;
        };
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        e.copy_texture_to_texture(ecran.as_image_copy(), self.ecran.as_image_copy(), ecran.size());
        {
            let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("film"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.vue,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            r.set_pipeline(&self.programme);
            r.set_bind_group(0, &self.groupe, &[]);
            r.draw(0..3, 0..1);
        }
        e.copy_texture_to_buffer(
            self.film.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &tampon,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.pas),
                    rows_per_image: None,
                },
            },
            self.film.size(),
        );
        let mut image = ImageDeFilm {
            tampon: Some(tampon.clone()),
            rendre: self.rendre.clone(),
            arrivee: false,
            pas: self.pas as usize,
            instant,
        };
        let vers = self.vers.clone();
        e.map_buffer_on_submit(&tampon, wgpu::MapMode::Read, .., move |r| {
            image.arrivee = r.is_ok();
            let _ = vers.send(image);
        });
        p.queue.submit([e.finish()]);
        true
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_film_garde_la_forme_de_l_ecran() {
        for (ecran, voulue) in [
            ((3600, 2038), (1908, 1080)),
            ((1920, 1080), (1920, 1080)),
            ((1281, 721), (1282, 722)),
            ((640, 480), (640, 480)),
            ((5120, 1440), (3840, 1080)),
            ((1, 1), (16, 16)),
        ] {
            assert_eq!(taille(ecran, 1080), voulue);
        }
    }
}
