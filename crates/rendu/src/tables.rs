//! Tables d'une atmosphère, calculées une fois sur le GPU.

use kerr_contenu::scene::Atmosphere;

use crate::peripherique::Peripherique;

pub(crate) const AIR: &str = include_str!("shaders/air.wgsl");

/// Coefficients ramenés au rayon du corps, dans l'ordre de `air.wgsl`.
pub(crate) fn coefficients(a: &Atmosphere, rayon: f64) -> Vec<u8> {
    let m = a.molecules.map(|x| x * rayon);
    let o = a.ozone.map(|x| x * rayon);
    octets(&[
        m[0],
        m[1],
        m[2],
        rayon / a.hauteur_molecules,
        o[0],
        o[1],
        o[2],
        a.altitude_ozone / rayon,
        a.aerosols_diffusion * rayon,
        (a.aerosols_diffusion + a.aerosols_absorption) * rayon,
        rayon / a.hauteur_aerosols,
        a.asymetrie,
        1.0 + a.sommet / rayon,
        rayon / a.demi_epaisseur_ozone,
        0.0,
        0.0,
    ])
}

pub(crate) fn octets(v: &[f64]) -> Vec<u8> {
    v.iter().flat_map(|&x| (x as f32).to_le_bytes()).collect()
}

pub(crate) struct Tables {
    pub air: wgpu::Buffer,
    pub transmission: wgpu::TextureView,
    pub diffusion: wgpu::TextureView,
    pub ciel: wgpu::TextureView,
}

pub(crate) fn lisse(p: &Peripherique) -> wgpu::Sampler {
    p.device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

impl Tables {
    pub fn calculer(p: &Peripherique, a: &Atmosphere, rayon: f64) -> Self {
        let source = [
            include_str!("shaders/constantes.wgsl"),
            AIR,
            include_str!("shaders/tables.wgsl"),
        ]
        .concat();
        let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tables de l'air"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let air = p.tampon(&coefficients(a, rayon), wgpu::BufferUsages::UNIFORM);
        let filtre = lisse(p);
        let table = |l, h| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("table de l'air"),
                    size: wgpu::Extent3d {
                        width: l,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let (transmission, diffusion, ciel) = (table(256, 64), table(32, 32), table(72, 16));
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let mut calculer = |entree: &str,
                            sortie: &wgpu::TextureView,
                            lues: &[(u32, &wgpu::TextureView)],
                            (l, h): (u32, u32)| {
            let programme = p
                .device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entree),
                    layout: None,
                    module: &module,
                    entry_point: Some(entree),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                });
            let mut entrees = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: air.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(sortie),
                },
            ];
            for (n, v) in lues {
                entrees.push(wgpu::BindGroupEntry {
                    binding: *n,
                    resource: wgpu::BindingResource::TextureView(v),
                });
            }
            if !lues.is_empty() {
                entrees.push(wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&filtre),
                });
            }
            let groupe = p.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &programme.get_bind_group_layout(0),
                entries: &entrees,
            });
            let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            c.set_pipeline(&programme);
            c.set_bind_group(0, &groupe, &[]);
            c.dispatch_workgroups(l / 8, h / 8, 1);
        };
        calculer("calculer_transmission", &transmission, &[], (256, 64));
        calculer("calculer_diffusion", &diffusion, &[(2, &transmission)], (32, 32));
        calculer(
            "calculer_ciel",
            &ciel,
            &[(2, &transmission), (3, &diffusion)],
            (72, 16),
        );
        p.queue.submit([e.finish()]);
        Self {
            air,
            transmission,
            diffusion,
            ciel,
        }
    }
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod essais {
    use super::*;
    use crate::cartes::depuis_demi;
    use crate::peripherique::Adaptateur;
    use kerr_mesures::math::racine;

    /// Transmission d'une colonne d'air jusqu'au sommet, intégrée finement en double précision. Référence des essais.
    fn transmission_exacte(a: &Atmosphere, rayon: f64, hauteur: f64, mu: f64) -> [f64; 3] {
        use kerr_mesures::math::{exp, racine};
        let r = rayon + hauteur;
        let s = -r * mu + racine(r * r * (mu * mu - 1.0) + (rayon + a.sommet) * (rayon + a.sommet));
        const N: usize = 20_000;
        let mut epaisseur = [0.0; 3];
        for i in 0..N {
            let x = s * (i as f64 + 0.5) / N as f64;
            let h = racine(x * x + 2.0 * r * mu * x + r * r) - rayon;
            let o = (1.0 - (h - a.altitude_ozone).abs() / a.demi_epaisseur_ozone).max(0.0);
            for (c, e) in epaisseur.iter_mut().enumerate() {
                *e += a.molecules[c] * exp(-h / a.hauteur_molecules)
                    + (a.aerosols_diffusion + a.aerosols_absorption) * exp(-h / a.hauteur_aerosols)
                    + a.ozone[c] * o;
            }
        }
        epaisseur.map(|e| exp(-e * s / N as f64))
    }

    /// Chaque case de la table contre l'intégrale. L'écart vient de l'intégration sur GPU et du demi-flottant.
    #[test]
    fn transmission_conforme_a_l_integrale() {
        let p = Peripherique::ouvrir(Adaptateur::Materiel)
            .or_else(|_| Peripherique::ouvrir(Adaptateur::Logiciel))
            .unwrap();
        let air = Atmosphere {
            sommet: 1e5,
            molecules: [5.802e-6, 13.558e-6, 33.1e-6],
            hauteur_molecules: 8e3,
            aerosols_diffusion: 3.996e-6,
            aerosols_absorption: 0.444e-6,
            hauteur_aerosols: 1.2e3,
            asymetrie: 0.8,
            ozone: [0.65e-6, 1.881e-6, 0.085e-6],
            altitude_ozone: 2.5e4,
            demi_epaisseur_ozone: 1.5e4,
        };
        let rayon = 6.378e6;
        let t = Tables::calculer(&p, &air, rayon);
        let o = p.lire_image(t.transmission.texture()).unwrap();
        let sommet = 1.0 + air.sommet / rayon;
        let grand = racine(sommet * sommet - 1.0);
        let (mut pire, mut sans_ozone) = (0f64, 0f64);
        for y in (0..64).step_by(7) {
            for x in (1..256).step_by(17) {
                let rho = grand * f64::from(y) / 63.0;
                let r = racine(rho * rho + 1.0);
                let d = (sommet - r) + f64::from(x) / 255.0 * (rho + grand - (sommet - r));
                let mu = ((grand * grand - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0);
                let ecart = |a: &Atmosphere| {
                    let e = transmission_exacte(a, rayon, (r - 1.0) * rayon, mu);
                    (0..3)
                        .map(|c| {
                            let i = ((y * 256 + x) * 8 + c * 2) as usize;
                            let v = depuis_demi(u16::from_le_bytes([o[i], o[i + 1]]));
                            (f64::from(v) - e[c as usize]).abs()
                        })
                        .fold(0.0, f64::max)
                };
                pire = pire.max(ecart(&air));
                sans_ozone = sans_ozone.max(ecart(&Atmosphere {
                    ozone: [0.0; 3],
                    ..air
                }));
            }
        }
        assert!(pire < 2e-3, "{pire}");
        // Témoin : l'ozone oublié est vu.
        assert!(sans_ozone > 0.05, "{sans_ozone}");
    }
}
