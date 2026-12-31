//! Exposition locale : clarté moyenne autour de chaque point, sans déborder des contours. Voir `shaders/locale.wgsl`.

use crate::moteur::{Lien, calcul_lie, disposition, groupe, image, module};
use crate::peripherique::Peripherique;

/// Mêmes nombres que dans `locale.wgsl`.
const COLONNES: u32 = 32;
const RANGEES: u32 = 18;
const ETAGES: u32 = 24;
const ECART: u32 = 4;

pub(crate) struct Locale {
    liens: wgpu::BindGroupLayout,
    ranger: wgpu::ComputePipeline,
    etaler: wgpu::ComputePipeline,
    cases: wgpu::Buffer,
    pub vue: wgpu::TextureView,
}

impl Locale {
    pub fn new(p: &Peripherique) -> Self {
        let m = module(p, "locale", &[include_str!("shaders/locale.wgsl")]);
        let liens = disposition(
            p,
            "locale",
            wgpu::ShaderStages::COMPUTE,
            &[Lien::Image, Lien::Calcule, Lien::EcritureFine],
        );
        let taille = wgpu::Extent3d {
            width: COLONNES,
            height: RANGEES,
            depth_or_array_layers: ETAGES,
        };
        let vue = p
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("clartes"),
                size: taille,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let cases = p.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("clartes"),
            size: u64::from(COLONNES * RANGEES * ETAGES) * 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            ranger: calcul_lie(p, &m, "ranger_clartes", &[Some(&liens)]),
            etaler: calcul_lie(p, &m, "etaler_clartes", &[Some(&liens)]),
            liens,
            cases,
            vue,
        }
    }

    pub fn groupe(&self, p: &Peripherique, lumiere: &wgpu::TextureView) -> wgpu::BindGroup {
        groupe(
            p,
            &self.liens,
            &[image(lumiere), self.cases.as_entire_binding(), image(&self.vue)],
        )
    }

    pub fn mesurer(&self, e: &mut wgpu::CommandEncoder, g: &wgpu::BindGroup, taille: (u32, u32)) {
        e.clear_buffer(&self.cases, 0, None);
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        q.set_bind_group(0, g, &[]);
        q.set_pipeline(&self.ranger);
        let groupes = |n: u32| n.div_ceil(8 * ECART);
        q.dispatch_workgroups(groupes(taille.0), groupes(taille.1), 1);
        q.set_pipeline(&self.etaler);
        q.dispatch_workgroups(COLONNES.div_ceil(4), RANGEES.div_ceil(4), ETAGES.div_ceil(4));
    }
}
