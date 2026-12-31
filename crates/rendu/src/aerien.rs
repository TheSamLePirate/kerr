//! Air autour de la caméra, calculé une fois par image dans un petit volume. Voir `shaders/aerien.wgsl`.

use core::f64::consts::{FRAC_PI_2, PI};

use kerr_mesures::math::{acos, asin, atan2};
use kerr_mesures::repere::Vec3;

use crate::geometrie::Rayons;
use crate::moteur::{Lien, calcul_lie, disposition_de, groupe_de, image, module};
use crate::ombrage::Ombrage;
use crate::peripherique::Peripherique;
use crate::tables::octets;

/// Mêmes nombres que dans `aerien_lire.wgsl`.
const AZIMUTS: u32 = 128;
const HAUTEURS: u32 = 96;
const PROFONDEURS: u32 = 96;
/// Au-delà, en rayons, la planète est assez petite pour que chaque point fasse son propre trajet.
const PLUS_LOIN: f64 = 3.0;
/// Altitudes entre lesquelles l'ombre des nuages dans l'air s'efface, en rayons : 300 et 800 km pour la Terre.
const OMBRE_VISIBLE: [f64; 2] = [0.047, 0.125];
/// Points relevés sur chaque côté de l'image.
const RELEVES: u32 = 24;

/// Part du ciel et du sol que le volume couvre : tout ce que l'image montre, et rien de plus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Champ {
    haut: Vec3,
    devant: Vec3,
    cote: Vec3,
    /// Demi-ouverture en azimut.
    ouverture: f64,
    /// Étendues sous l'horizon et au-dessus de lui.
    dessous: f64,
    dessus: f64,
    /// Distance à l'horizon et distance au centre.
    horizon: f64,
    rayon: f64,
}

impl Champ {
    /// `sommet` : rayon du haut de l'air. `None` : trop loin, ou sous le sol.
    pub fn new(r: &Rayons, (l, h): (f64, f64), sommet: f64) -> Option<Self> {
        let haut = r.o.unitaire()?;
        let rayon = r.o.norme().max(1.0 + 1e-7);
        if rayon > PLUS_LOIN {
            return None;
        }
        let horizon = (rayon * rayon - 1.0).sqrt();
        let bas = -atan2(horizon, 1.0);
        let vers = |x: f64, y: f64| r.d[0] + r.d[1] * (x - r.reference.0) + r.d[2] * (y - r.reference.1);
        let milieu = vers(l * 0.5, h * 0.5).unitaire()?;
        let a_plat = |v: Vec3| (v - haut * haut.scalaire(v)).unitaire();
        let devant = a_plat(milieu)
            .or_else(|| a_plat(Vec3::new(1.0, 0.0, 0.0)))
            .or_else(|| a_plat(Vec3::new(0.0, 1.0, 0.0)))?;
        let cote = haut.vectoriel(devant);
        // Le tour de l'image : les extrêmes y sont, sauf si l'image contient la verticale.
        let n = f64::from(RELEVES);
        let tour = (0..4 * RELEVES).map(|i| {
            let k = f64::from(i % RELEVES) / n;
            match i / RELEVES {
                0 => (k * l, 0.0),
                1 => (l, k * h),
                2 => (l - k * l, h),
                _ => (0.0, h - k * h),
            }
        });
        let (mut minimum, mut maximum, mut large) = (FRAC_PI_2, -FRAC_PI_2, 0.0_f64);
        for (x, y) in tour.chain([(l * 0.5, h * 0.5)]) {
            let d = vers(x, y).unitaire()?;
            let e = asin(haut.scalaire(d).clamp(-1.0, 1.0));
            minimum = minimum.min(e);
            maximum = maximum.max(e);
            large = large.max(atan2(cote.scalaire(d), devant.scalaire(d)).abs());
        }
        // Un azimut loin de l'avant : la verticale est dans l'image, ou tout près de son bord.
        if large > FRAC_PI_2 {
            large = PI;
            if haut.scalaire(milieu) > 0.0 {
                maximum = FRAC_PI_2;
            } else {
                minimum = -FRAC_PI_2;
            }
        }
        // Depuis l'espace, l'air s'arrête à son sommet.
        let fin = if rayon > sommet {
            -acos(sommet / rayon)
        } else {
            FRAC_PI_2
        };
        // Les relevés passent à côté des extrêmes de très peu.
        let marge = 1.02;
        Some(Self {
            haut,
            devant,
            cote,
            ouverture: (large * marge).clamp(1e-4, PI),
            dessous: ((bas - minimum) * marge).clamp(1e-4, FRAC_PI_2 + bas),
            dessus: ((maximum.min(fin) - bas) * marge).clamp(1e-4, fin - bas),
            horizon,
            rayon,
        })
    }

    /// Distance à l'horizon, en rayons.
    pub fn horizon(&self) -> f64 {
        self.horizon
    }

    /// Distance au centre, en rayons.
    pub fn rayon(&self) -> f64 {
        self.rayon
    }

    /// Part de l'ombre des nuages dans l'air, selon l'altitude : elle s'efface avant que la nappe lointaine, qui n'en fait
    /// pas, ne prenne la place du volume.
    fn pres(&self) -> f64 {
        let [bas, haut] = OMBRE_VISIBLE;
        ((haut - (self.rayon - 1.0)) / (haut - bas)).clamp(0.0, 1.0)
    }

    fn octets(&self, ombres: bool) -> Vec<u8> {
        let v = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        octets(
            [
                v(self.haut, -atan2(self.horizon, 1.0)),
                v(self.devant, self.ouverture),
                v(self.cote, if ombres { 1.0 + self.pres() } else { 1.0 }),
                [self.dessous, self.dessus, self.horizon, self.rayon],
            ]
            .as_flattened(),
        )
    }
}

pub(crate) struct Aerien {
    /// Lumière de l'air, brume de la première source sans sa phase, part qui passe.
    pub vues: [wgpu::TextureView; 3],
    pub champ: wgpu::Buffer,
    /// Selon le double de la carte d'ombre à lire.
    ecrire: [wgpu::BindGroup; 2],
    cuire: wgpu::ComputePipeline,
}

impl Aerien {
    pub fn new(
        p: &Peripherique,
        terre: &str,
        d_terre: &wgpu::BindGroupLayout,
        [d_lueur, d_pres]: [&wgpu::BindGroupLayout; 2],
        ombrage: &Ombrage,
    ) -> Self {
        let vues = ["air", "brume", "passage"].map(|nom| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(nom),
                    size: wgpu::Extent3d {
                        width: AZIMUTS,
                        height: HAUTEURS,
                        depth_or_array_layers: PROFONDEURS,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D3,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        });
        // Zéros : volume pas prêt, chaque point fait son trajet.
        let champ = p.tampon(&[0; 64], wgpu::BufferUsages::UNIFORM);
        let e = Lien::EcritureFine;
        let d = disposition_de(
            p,
            "air",
            wgpu::ShaderStages::COMPUTE,
            &[
                (8, e),
                (9, e),
                (10, e),
                (11, Lien::Uniforme),
                (16, Lien::Volume),
                (17, Lien::Volume),
                (18, Lien::Uniforme),
                (19, Lien::Volume),
            ],
        );
        let m = module(p, "air", &[terre, include_str!("shaders/aerien.wgsl")]);
        let [a, b, c] = vues.each_ref().map(image);
        Self {
            ecrire: ombrage.vues().map(|[pres, loin, large]| {
                let (pres, loin) = (image(pres), image(loin));
                let liens = [
                    (8, a.clone()),
                    (9, b.clone()),
                    (10, c.clone()),
                    (11, champ.as_entire_binding()),
                    (16, pres),
                    (17, loin),
                    (18, ombrage.boite.as_entire_binding()),
                    (19, image(large)),
                ];
                groupe_de(p, &d, &liens)
            }),
            cuire: calcul_lie(
                p,
                &m,
                "cuire_air",
                &[Some(&d), Some(d_terre), Some(d_lueur), Some(d_pres)],
            ),
            vues,
            champ,
        }
    }

    /// Mémoire graphique [octets].
    pub fn octets() -> u64 {
        3 * 8 * u64::from(AZIMUTS * HAUTEURS * PROFONDEURS)
    }

    /// À écrire avant les passes qui lisent le volume. `None` : il ne sert pas à cette image, chaque point fait son trajet avec
    /// `finesse` fois plus de pas. `ombres` : les nuages en font dans l'air.
    pub fn regler(&self, p: &Peripherique, champ: Option<Champ>, finesse: u32, ombres: bool) {
        let mut seul = [0.0; 16];
        seul[11] = -f64::from(finesse);
        let o = champ.map_or_else(|| octets(&seul), |c| c.octets(ombres));
        p.queue.write_buffer(&self.champ, 0, &o);
    }

    pub fn cuire(
        &self,
        e: &mut wgpu::CommandEncoder,
        terre: &wgpu::BindGroup,
        [lueur, pres]: [&wgpu::BindGroup; 2],
        ombrage: &Ombrage,
        marques: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("air"),
            timestamp_writes: marques,
        });
        q.set_pipeline(&self.cuire);
        q.set_bind_group(1, terre, &[]);
        q.set_bind_group(2, lueur, &[]);
        q.set_bind_group(3, pres, &[]);
        q.set_bind_group(0, &self.ecrire[ombrage.avant()], &[]);
        q.dispatch_workgroups(AZIMUTS / 8, HAUTEURS / 8, 1);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::geometrie::Projection;
    use kerr_mesures::math::{cos, sin, tan};
    use kerr_mesures::repere::Matrice3;
    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig { cases: 500, failure_persistence: None, ..ProptestConfig::default() })]

        /// Tout ce que l'image montre de la planète et de son air est dans le volume, du ras du sol à l'orbite, tête en bas
        /// ou la verticale en pleine image.
        #[test]
        fn le_champ_couvre_l_image(
            altitude in -3.0f64..3.8, tangage in -1.6f64..1.6, roulis in -3.1f64..3.1, demi in 0.02f64..1.0,
            points in prop::collection::vec((0.0f64..1920.0, 0.0f64..1080.0), 60),
        ) {
            const RAYON: f64 = 6.378e6;
            let haut = kerr_mesures::math::exp(altitude * core::f64::consts::LN_10) * 1000.0;
            let p = Projection {
                largeur: 1920.0,
                hauteur: 1080.0,
                focale: 540.0 / tan(demi),
                axes: Matrice3::autour_z(roulis).apres(&Matrice3::autour_x(tangage)),
            };
            let vers = Vec3::new(sin(0.3), -cos(0.3), 0.0) * (RAYON + haut);
            let r = Rayons::new(&p, vers, &Matrice3::IDENTITE, (RAYON, RAYON));
            let sommet = 1.0 + 1.0e5 / RAYON;
            let c = Champ::new(&r, (1920.0, 1080.0), sommet).unwrap();
            for (x, y) in points {
                let d = (r.d[0] + r.d[1] * (x - r.reference.0) + r.d[2] * (y - r.reference.1)).unitaire().unwrap();
                let o = r.o;
                let b = o.vectoriel(d).norme();
                if b > sommet || (o.norme() > sommet && o.scalaire(d) > 0.0) {
                    continue;
                }
                let e = atan2(o.scalaire(d), b) + atan2(c.horizon, 1.0);
                let a = atan2(c.cote.scalaire(d), c.devant.scalaire(d)).abs();
                prop_assert!(-c.dessous - 1e-9 <= e && e <= c.dessus + 1e-9, "hauteur {e} hors de {c:?}");
                // Au zénith et au nadir, tous les azimuts se valent.
                prop_assert!(a <= c.ouverture + 1e-9, "azimut {a} hors de {c:?}");
            }
        }
    }
}
