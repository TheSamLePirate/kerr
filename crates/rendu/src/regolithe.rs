//! Sol poudreux inventé sous les relevés, refait au processeur : c'est lui qui dit où la caméra se pose. Mêmes nombres que
//! `regolithe.wgsl`, que l'essai `le_meme_sol_que_le_gpu` compare point par point.

use kerr_mesures::math::{cos, exp, racine, sin};
use kerr_mesures::repere::Vec3;

use crate::bruit::COTE;
use crate::regard::{AXES, Lieu};

const LIEUX: f64 = 65_536.0;
const TAILLES: i32 = 12;
const BLOCS: i32 = 3;

/// Premier canal du bruit, au niveau le plus fin.
pub(crate) struct Regolithe(Vec<i8>);

fn battre(x: u32) -> u32 {
    let mut h = x ^ (x >> 15);
    h = h.wrapping_mul(2_246_822_519);
    h ^= h >> 13;
    h = h.wrapping_mul(3_266_489_917);
    h ^ (h >> 16)
}
fn semer(c: [i32; 2], face: u8, sel: u32) -> [f64; 4] {
    let q = (c[0] as u32).wrapping_mul(1_597_334_677) ^ (c[1] as u32).wrapping_mul(3_812_015_801);
    let a = battre(q ^ (u32::from(face) * 8 + sel * 64 + 7).wrapping_mul(2_798_796_415));
    let b = battre(a);
    [a & 0xffff, a >> 16, b & 0xffff, b >> 16].map(|x| f64::from(x) / 65_535.0)
}
/// Numéro de la maille de côté 2^-k, et place dedans.
fn maille(l: Lieu, k: i32) -> ([i32; 2], [f64; 2]) {
    let mut c = [0; 2];
    let mut dans = [0.0; 2];
    for i in 0..2 {
        let (base, t) = if k <= 0 {
            let m = -k;
            let reste = f64::from(l.base[i] & ((1 << m) - 1)) + l.reste[i];
            (l.base[i] >> m, reste / f64::from(1 << m))
        } else {
            (l.base[i] << k, l.reste[i] * f64::from(1 << k))
        };
        c[i] = base + t.floor() as i32;
        dans[i] = t - t.floor();
    }
    (c, dans)
}
/// 2^k.
fn deux(k: i32) -> f64 {
    let p = f64::from(1u32 << k.unsigned_abs());
    if k < 0 { 1.0 / p } else { p }
}
fn lisse(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn entre(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
/// Puissance 3,5, comme `pow` dans le programme.
fn vieillir(x: f64) -> f64 {
    x * x * x * racine(x)
}

/// Pente du bruit que vaut un dans la carte des pentes, par période. Même nombre dans `regolithe.wgsl`.
const PENTE_MAX: f64 = 32.0;
/// Tranches du bruit dont le sol se sert.
pub(crate) const TRANCHES: usize = 6;

/// Pentes et valeur du bruit aux points de chaque tranche, et leurs réductions, en huit bits signés. Entre deux points, la pente de la courbe
/// lisse est une droite : une lecture ordinaire la rend, à la place de neuf.
pub(crate) fn pentes(bruit: &[i8]) -> Vec<Vec<u8>> {
    let mut points: Vec<[f64; 3]> = Vec::with_capacity(TRANCHES * COTE * COTE);
    for t in 0..TRANCHES {
        let v = |x: usize, y: usize| {
            let i = ((11 * t % COTE) * COTE + y % COTE) * COTE + x % COTE;
            f64::from(bruit[4 * i]) / 127.0
        };
        let c = COTE;
        for y in 0..COTE {
            for x in 0..COTE {
                let doux_y = |x: usize| 0.125 * v(x, y + c - 1) + 0.75 * v(x, y) + 0.125 * v(x, y + 1);
                let doux_x = |y: usize| 0.125 * v(x + c - 1, y) + 0.75 * v(x, y) + 0.125 * v(x + 1, y);
                let k = 0.5 * COTE as f64 / PENTE_MAX;
                points.push([
                    (doux_y(x + 1) - doux_y(x + c - 1)) * k,
                    (doux_x(y + 1) - doux_x(y + c - 1)) * k,
                    0.125 * (doux_y(x + 1) + doux_y(x + c - 1)) + 0.75 * doux_y(x),
                ]);
            }
        }
    }
    let mut cote = COTE;
    let mut niveaux = Vec::new();
    loop {
        niveaux.push(
            points
                .iter()
                .flat_map(|p| {
                    [p[0], p[1], p[2], 0.0]
                        .map(|x| ((x.clamp(-1.0, 1.0) * 127.0).round() as i8).cast_unsigned())
                })
                .collect(),
        );
        if cote == 1 {
            return niveaux;
        }
        let m = cote / 2;
        points = (0..TRANCHES * m * m)
            .map(|i| {
                let (t, y, x) = (i / (m * m), i / m % m, i % m);
                let p = |a: usize, b: usize| points[(t * cote + 2 * y + b) * cote + 2 * x + a];
                std::array::from_fn(|k| 0.25 * (p(0, 0)[k] + p(1, 0)[k] + p(0, 1)[k] + p(1, 1)[k]))
            })
            .collect();
        cote = m;
    }
}

impl Regolithe {
    pub fn new(bruit: &[i8]) -> Self {
        Self(bruit.iter().step_by(4).copied().collect())
    }

    fn bruit(&self, p: [f64; 3]) -> f64 {
        let q = p.map(|x| x * COTE as f64 - 0.5);
        let e = q.map(f64::floor);
        let mut s = 0.0;
        for coin in 0..8 {
            let d = [coin & 1, coin >> 1 & 1, coin >> 2];
            let mut poids = 1.0;
            let mut i = [0; 3];
            for k in 0..3 {
                let f = q[k] - e[k];
                poids *= if d[k] == 1 { f } else { 1.0 - f };
                i[k] = (e[k] as i64 + d[k]).rem_euclid(COTE as i64) as usize;
            }
            s += poids * f64::from(self.0[(i[2] * COTE + i[1]) * COTE + i[0]]) / 127.0;
        }
        s
    }

    /// Le même, agrandi : une courbe à pente continue sur neuf points.
    fn bruit_lisse(&self, p: [f64; 2], tranche: usize) -> f64 {
        let q = p.map(|x| x * COTE as f64);
        let poids = q.map(|x| {
            let u = x - x.floor();
            [
                0.5 * (1.0 - u) * (1.0 - u),
                0.75 - (u - 0.5) * (u - 0.5),
                0.5 * u * u,
            ]
        });
        let rang =
            |axe: usize, k: usize| (q[axe].floor() as i64 + k as i64 - 1).rem_euclid(COTE as i64) as usize;
        let mut s = 0.0;
        for j in 0..3 {
            for i in 0..3 {
                let v = self.0[(tranche % COTE * COTE + rang(1, j)) * COTE + rang(0, i)];
                s += poids[0][i] * poids[1][j] * f64::from(v) / 127.0;
            }
        }
        s
    }

    /// Hauteur ajoutée aux relevés [rad], tout le détail compris. `n` : verticale du lieu. `dernier` : niveau le plus fin des tuiles de
    /// relief.
    pub fn hauteur(&self, l: Lieu, n: Vec3, dernier: u8) -> f64 {
        let [s, t, m] = AXES[usize::from(l.face)];
        let ma = n.scalaire(m);
        let axe = |a: Vec3| (a - n * n.scalaire(a)) * (ma * 2.0 / LIEUX);
        let (x, y) = (axe(s), axe(t));
        let serre = ma * ma * 2.0 / LIEUX;
        let premier = i32::from(dernier) - 8;
        let (sx, sy) = (x * (1.0 / x.norme()), y * (1.0 / y.norme()));
        let (mut h, mut large) = (0.0, [0.0; 3]);
        for i in 0..TAILLES {
            let k = premier + i;
            for (j, l) in (0..).zip(&mut large) {
                if k <= BLOCS + 2 * j {
                    *l = h;
                }
            }
            let echelle = deux(-k);
            let (c, dans) = maille(l, k);
            let g = semer(c, l.face, i as u32);
            let r = entre(0.09, 0.30, g[3] * g[3]);
            let place = |j: usize| (dans[j] - 0.5 - (g[j] - 0.5) * (1.0 - 3.3 * r)) * echelle;
            let rayon = r * serre * echelle;
            let vers = x * place(0) + y * place(1);
            let d = vers.norme();
            let e = 1.0 / d.max(1e-3 * rayon);
            let c1 = (vers.scalaire(sx) * e, vers.scalaire(sy) * e);
            let fois = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
            let c2 = fois(c1, c1);
            let c3 = fois(c2, c1);
            let c5 = fois(c3, c2);
            let (u, v) = (g[0] - 0.5, g[1] - 0.5);
            let lobes = (c3.0 * u + c3.1 * v) * 0.11 + (c5.0 * v - c5.1 * u) * 0.06;
            let q = d / rayon * (1.0 + lobes);
            if q < 1.45 {
                let age = vieillir(g[2]);
                let creux = 0.40 * rayon * entre(0.06, 0.9, age);
                let net = lisse(0.05, 0.5, age);
                let bord = net * 0.20 * exp(-14.0 * (q - 1.02) * (q - 1.02));
                let fin = 1.0 - lisse(1.2, 1.45, q);
                let doux = (1.0 - q * q / 1.9).max(0.0);
                let jeune = if q < 1.0 { (q * q - 1.0).max(-0.92) } else { 0.0 };
                h += creux * (entre(-doux * doux, jeune, net) + bord * fin);
            }
        }
        for i in 0..3 {
            let k = BLOCS + 2 * i;
            let echelle = deux(-k);
            let (c, dans) = maille(l, k);
            let g = semer(c, l.face, 40 + i as u32);
            if g[3] > self.densite(c, i, g[3]) {
                continue;
            }
            let r = entre(0.06, 0.26, g[2] * g[2]);
            let place = |j: usize| (dans[j] - 0.5 - (g[j] - 0.5) * (1.0 - 2.62 * r)) * echelle;
            let rayon = r * serre * echelle;
            let vers = (x * place(0) + y * place(1)) * (1.0 / rayon);
            if vers.scalaire(vers) <= 1.7 {
                let s = semer(c, l.face, 50 + i as u32);
                let b = bloc(vers.scalaire(sx), vers.scalaire(sy), vers.norme(), s);
                let pose = 1.0 - lisse(0.95, 1.3, vers.norme());
                let sous = large[i as usize];
                h = entre(h, sous, pose) + b.max(0.0) * rayon;
                // Un bloc plus petit se pose sur celui-ci, pas au travers.
                for l in &mut large[1..] {
                    *l = entre(*l, sous, pose) + b.max(0.0) * rayon;
                }
            }
        }
        h + self.ondulations(l)
    }

    /// Plus haut bloc qui touche un carré de `demi` tuiles du niveau 16 de part et d'autre d'un lieu [rad]. Une borne : elle ne descend jamais sous
    /// ce que rend `hauteur`.
    pub fn plus_haut_bloc(&self, l: Lieu, demi: f64) -> f64 {
        let mut haut = 0.0;
        for i in 0..3 {
            let k = BLOCS + 2 * i;
            let (c, dans) = maille(l, k);
            let demi = demi * deux(k);
            // Au plus haut : le plus gros rayon, la forme la plus haute, l'arête du dessus comprise.
            let maximum = |r: f64| 1.1 * r * 2.0 / LIEUX * deux(-k);
            if demi > 1.5 {
                haut += maximum(0.26);
                continue;
            }
            let mailles = |j: usize| (dans[j] - demi).floor() as i32..=(dans[j] + demi).floor() as i32;
            haut += mailles(1)
                .flat_map(|y| mailles(0).map(move |x| [x, y]))
                .map(|e| {
                    let c = [c[0] + e[0], c[1] + e[1]];
                    let g = semer(c, l.face, 40 + i as u32);
                    if g[3] > self.densite(c, i, g[3]) {
                        0.0
                    } else {
                        maximum(entre(0.06, 0.26, g[2] * g[2]))
                    }
                })
                .fold(0.0, f64::max);
        }
        haut
    }

    fn densite(&self, c: [i32; 2], i: i32, tire: f64) -> f64 {
        if tire > 0.55 {
            return 0.0;
        }
        let tour = 64 << (BLOCS + 2 * i);
        let p = c.map(|x| (f64::from(x & (tour - 1)) + 0.5) / f64::from(tour) * 3.0);
        let champ = self.bruit([p[0], p[1], 0.71]);
        entre(0.05 + 0.06 * f64::from(i), 0.55, lisse(0.15, 0.7, champ))
    }

    fn ondulations(&self, l: Lieu) -> f64 {
        let mut tours = 1.0 / 64.0;
        let mut h = 0.0;
        for i in 0..6 {
            let place = |j: usize| (f64::from(l.base[j] & 63) + l.reste[j]) * tours;
            let periode = core::f64::consts::FRAC_PI_2 / LIEUX / tours;
            let part = if i > 3 { 0.011 } else { 0.0065 };
            let (x, y) = (place(0), place(1));
            // Une taille sur deux est tournée, comme `tourner`.
            let p = if i % 2 == 0 {
                [x, y]
            } else {
                [x + 0.5 * y, y - 0.5 * x]
            };
            h += self.bruit_lisse(p, 11 * i) * part * periode;
            tours *= 8.0;
        }
        h
    }
}

/// La plus basse de deux facettes, l'arête arrondie.
fn tailler(a: f64, b: f64) -> f64 {
    let e = (0.5 + (a - b) / 0.24).clamp(0.0, 1.0);
    entre(a, b, e) - 0.12 * e * (1.0 - e)
}
/// Hauteur d'un bloc à facettes, en rayons, à `(u, v)` de son centre le long des axes de la face, et à `loin` de lui : ces axes
/// ne font pas un angle droit partout.
fn bloc(u: f64, v: f64, loin: f64, s: [f64; 4]) -> f64 {
    let haut = entre(0.40, 0.95, s[0]);
    let mut h = tailler(
        haut + (u * (s[1] - 0.5) + v * (s[2] - 0.5)) * 0.9,
        haut * 1.05 + (u * (s[3] - 0.5) - v * (s[1] - 0.5)) * 1.3,
    );
    for i in 0..6 {
        let i = f64::from(i);
        let a = (i + 0.8 * (s[3] * (7.0 + 5.0 * i)).fract()) * core::f64::consts::FRAC_PI_3;
        let raide = entre(1.1, 3.0, (s[0] * (11.0 + 3.0 * i)).fract());
        let bord = entre(0.66, 0.95, (s[1] * (13.0 + 7.0 * i)).fract());
        h = tailler(h, raide * (bord - u * cos(a) - v * sin(a)));
    }
    for i in 0..5 {
        let i = f64::from(i);
        let a = (i + 0.7 * (s[2] * (5.0 + 8.0 * i)).fract()) * 1.2566;
        let doux = entre(0.45, 0.95, (s[3] * (9.0 + 4.0 * i)).fract());
        let bord = haut * entre(0.78, 1.10, (s[0] * (17.0 + 5.0 * i)).fract());
        h = tailler(h, bord + doux * (0.32 - u * cos(a) - v * sin(a)));
    }
    tailler(h, 2.5 * (1.15 - loin))
}

#[cfg(all(test, any(target_os = "macos", windows)))]
mod essais {
    use super::*;
    use crate::moteur::{envoyer_volume, signes};
    use crate::peripherique::{Adaptateur, Peripherique};
    use crate::tables::octets;

    /// Lieux tirés au sort près des reliefs, avec leur verticale.
    fn lieux() -> Vec<(Lieu, Vec3)> {
        (0..4000u32)
            .map(|i| {
                let g = semer([i as i32, 17], 3, 9);
                let h = semer([i as i32, 18], 3, 9);
                let face = (i % 6) as u8;
                let place = |x: f64| (x * 65_535.0) as i32;
                let l = Lieu {
                    face,
                    base: [place(g[0]), place(g[1])],
                    reste: [g[2], h[0]],
                };
                let [s, t, m] = AXES[usize::from(face)];
                let st = [0, 1].map(|j| (f64::from(l.base[j]) + l.reste[j]) / LIEUX * 2.0 - 1.0);
                (l, (s * st[0] + t * st[1] + m).unitaire().unwrap())
            })
            .collect()
    }

    /// La caméra se pose sur le sol que dessine le GPU : un quart de millimètre au pire, sauf là où un arrondi change de facette.
    #[test]
    fn le_meme_sol_que_le_gpu() {
        const RAYON: f64 = 1.7374e6;
        let p = Peripherique::ouvrir(Adaptateur::Materiel)
            .or_else(|_| Peripherique::ouvrir(Adaptateur::Logiciel))
            .unwrap();
        let source = [
            include_str!("shaders/constantes.wgsl"),
            include_str!("shaders/corps.wgsl"),
            include_str!("shaders/cartes.wgsl"),
            include_str!("shaders/tuiles.wgsl"),
            include_str!("shaders/relief.wgsl"),
            include_str!("shaders/terrain_liens.wgsl"),
            include_str!("shaders/regolithe.wgsl"),
            "struct Essai { base: vec4i, reste: vec4f, n: vec4f };
            @group(0) @binding(0) var<storage, read> essais: array<Essai>;
            @group(0) @binding(1) var<storage, read_write> hauteurs: array<f32>;
            @compute @workgroup_size(64) fn essayer(@builtin(global_invocation_id) i: vec3u) {
                if i.x >= arrayLength(&essais) { return; }
                let e = essais[i.x];
                hauteurs[i.x] = regolithe(Lieu(u32(e.base.z), e.base.xy, e.reste.xy), e.n.xyz, 1e-12, vec3f(0.0), 0.0, 1.0).hauteur;
            }",
        ]
        .concat();
        let module = p.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("essai du régolithe"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let programme = p
            .device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("essai du régolithe"),
                layout: None,
                module: &module,
                entry_point: Some("essayer"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            });
        let lieux = lieux();
        let mut entree = Vec::new();
        for (l, n) in &lieux {
            entree.extend(
                [l.base[0], l.base[1], l.face.into(), 0]
                    .iter()
                    .flat_map(|x| x.to_le_bytes()),
            );
            entree.extend(octets(&[l.reste[0], l.reste[1], 0.0, 0.0, n.x, n.y, n.z, 0.0]));
        }
        // Troisième archive : niveaux 1 à 5, présente.
        let mut corps = vec![0.0; crate::moteur::RELATIF_CORPS / 4];
        corps[68..71].copy_from_slice(&[1.0, 5.0, 1.0]);
        let bruit = crate::bruit::niveaux();
        let carte = crate::moteur::envoyer_pile(&p, "pentes", (COTE, TRANCHES), &pentes(&bruit[0]));
        let cote = COTE;
        let vue = envoyer_volume(
            &p,
            "bruit",
            (cote, cote),
            wgpu::TextureFormat::Rgba8Snorm,
            &signes(&bruit),
        );
        let filtre = p.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let entree = p.tampon(&entree, wgpu::BufferUsages::STORAGE);
        let sortie = p.tampon(
            &vec![0; lieux.len() * 4],
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        );
        let corps = p.tampon(&octets(&corps), wgpu::BufferUsages::UNIFORM);
        let groupe = |rang, liens: Vec<(u32, wgpu::BindingResource<'_>)>| {
            let entries: Vec<_> = liens
                .into_iter()
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            p.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &programme.get_bind_group_layout(rang),
                entries: &entries,
            })
        };
        let g0 = groupe(
            0,
            vec![(0, entree.as_entire_binding()), (1, sortie.as_entire_binding())],
        );
        let g1 = groupe(
            1,
            vec![
                (0, corps.as_entire_binding()),
                (7, wgpu::BindingResource::TextureView(&vue)),
                (8, wgpu::BindingResource::Sampler(&filtre)),
                (9, wgpu::BindingResource::TextureView(&carte)),
            ],
        );
        let mut e = p
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            q.set_pipeline(&programme);
            q.set_bind_group(0, &g0, &[]);
            q.set_bind_group(1, &g1, &[]);
            q.dispatch_workgroups(lieux.len().div_ceil(64) as u32, 1, 1);
        }
        let copie = p.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: sortie.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        e.copy_buffer_to_buffer(&sortie, 0, &copie, 0, sortie.size());
        p.queue.submit([e.finish()]);
        let lus = p.lire(&copie).unwrap();
        let sol = Regolithe::new(&bruit[0]);
        let mut ecarts: Vec<f64> = lus
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&lieux)
            .map(|(o, (l, n))| (f64::from(f32::from_le_bytes(*o)) - sol.hauteur(*l, *n, 5)).abs() * RAYON)
            .collect();
        ecarts.sort_by(f64::total_cmp);
        let part = |x: f64| ecarts[((ecarts.len() - 1) as f64 * x) as usize];
        println!(
            "écart au GPU : médian {:.6} m, 99 % {:.6}, pire {:.4}",
            part(0.5),
            part(0.99),
            part(1.0)
        );
        assert!(part(0.99) < 0.02 && part(1.0) < 0.10);
    }

    /// Des trous et des bosses de la bonne taille, sans marche entre deux points voisins.
    #[test]
    fn un_sol_plausible() {
        const RAYON: f64 = 1.7374e6;
        let sol = Regolithe::new(&crate::bruit::niveaux()[0]);
        let mut hauteurs = Vec::new();
        for (l, n) in lieux().into_iter().take(400) {
            let ici = |x: f64, y: f64| {
                let l = Lieu {
                    reste: [l.reste[0] + x, l.reste[1] + y],
                    ..l
                };
                sol.hauteur(l, n, 5) * RAYON
            };
            // Dix mètres dans chaque sens, à pas d'un centimètre : un flanc de bloc y monte de trois, et de quelques-uns de
            // plus au bord d'un cratère qu'il recouvre.
            let pas = 0.01 / 53.0;
            for (x, y) in [(pas, 0.0), (0.0, pas)] {
                let ligne: Vec<f64> = (0..1000)
                    .map(|i| ici(f64::from(i) * x, f64::from(i) * y))
                    .collect();
                for (i, v) in ligne.windows(2).enumerate() {
                    assert!((v[1] - v[0]).abs() < 0.08, "{l:?} à {i} cm, {x} : {v:?}");
                }
            }
            hauteurs.push(ici(0.0, 0.0));
        }
        hauteurs.sort_by(f64::total_cmp);
        let (bas, haut) = (hauteurs[0], hauteurs[399]);
        println!("de {bas:.1} à {haut:.1} m, médiane {:.2}", hauteurs[200]);
        assert!((-45.0..-3.0).contains(&bas) && (1.0..30.0).contains(&haut));
    }
}
