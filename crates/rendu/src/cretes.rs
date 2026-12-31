//! Carrés de l'image qui bordent une crête : les seuls où dessiner un second sol, celui qu'elle laisse voir derrière elle.

use crate::moteur::{Lien, disposition, groupe, image, module};
use crate::peripherique::Peripherique;

/// Points par côté d'un carré. Le même dans `cretes.wgsl` et `terre.wgsl`.
const CARRE: u32 = 8;

pub(crate) struct Tri {
    d: wgpu::BindGroupLayout,
    trier: wgpu::ComputePipeline,
}

/// Carrés d'une taille d'image.
pub(crate) struct Cretes {
    /// Deux nombres de seize bits par carré : colonne et ligne.
    pub liste: wgpu::Buffer,
    /// Ce que lit `draw_indirect` : six sommets par carré, et leur nombre.
    pub appel: wgpu::Buffer,
    groupe: wgpu::BindGroup,
    carres: (u32, u32),
}

impl Tri {
    pub fn new(p: &Peripherique) -> Self {
        let d = disposition(
            p,
            "crêtes",
            wgpu::ShaderStages::COMPUTE,
            &[Lien::Prises, Lien::Calcule, Lien::Calcule],
        );
        let m = module(p, "cretes", &[include_str!("shaders/cretes.wgsl")]);
        let layout = p.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&d)],
            immediate_size: 0,
        });
        let trier = p
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("trier les crêtes"),
                layout: Some(&layout),
                module: &m,
                entry_point: Some("trier"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
        Self { d, trier }
    }

    pub fn pour(&self, p: &Peripherique, taille: (u32, u32), sol: &wgpu::TextureView) -> Cretes {
        let carres = (taille.0.div_ceil(CARRE), taille.1.div_ceil(CARRE));
        let liste = p.tampon(
            &vec![0; 4 * carres.0 as usize * carres.1 as usize],
            wgpu::BufferUsages::STORAGE,
        );
        let appel = p.tampon(
            &[6u32, 0, 0, 0].map(u32::to_le_bytes).concat(),
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT,
        );
        let groupe = groupe(
            p,
            &self.d,
            &[image(sol), appel.as_entire_binding(), liste.as_entire_binding()],
        );
        Cretes {
            liste,
            appel,
            groupe,
            carres,
        }
    }

    /// À faire dès que le sol en triangles est dessiné.
    pub fn trier(&self, e: &mut wgpu::CommandEncoder, c: &Cretes) {
        e.clear_buffer(&c.appel, 4, Some(4));
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
        q.set_pipeline(&self.trier);
        q.set_bind_group(0, &c.groupe, &[]);
        q.dispatch_workgroups(c.carres.0, c.carres.1, 1);
    }
}
