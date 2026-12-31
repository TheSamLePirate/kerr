//! Nuages proches : trois volumes emboîtés autour de la caméra gardent leur forme et leur lumière. L'image, l'ombre au sol
//! et la lumière elle-même les relisent, au lieu de refaire chacune le même calcul. Au-delà, le grand cache de `lueur.rs`.
//!
//! Une forme est une distance au bord : elle se lit bien entre deux cases, et dit de combien avancer dans l'air clair. Les
//! bourgeons plus fins que les cases s'ajoutent à la lecture. Démarche de Nubis³ (Guerrilla, SIGGRAPH 2023).
//!
//! Chaque volume se calcule en quelques images dans un double, puis prend la place du précédent. Après une coupe, d'un
//! seul coup. Il ne se refait que si la caméra s'écarte, si l'astre tourne ou si les nuages changent d'altitude.

use kerr_mesures::math::cos;
use kerr_mesures::repere::Vec3;

use crate::bornes::{self, Niveau};
use crate::moteur::{
    Lien, Vue, calcul_lie, disposition, disposition_depuis, groupe, groupe_depuis, image, module,
};
use crate::peripherique::Peripherique;
use crate::tables::octets;

/// Volumes emboîtés.
const ETAGES: usize = 3;
/// Cases d'une forme, puis de la lumière.
const FORME: u32 = 192;
const COTE: u32 = 128;
const TRANCHES: u32 = 64;
const NIVEAUX: u32 = 5;
/// Demi-côtés [m] : cases de forme de 42, 146 et 500 mètres.
const DEMIS: [f64; ETAGES] = [4.0e3, 14.0e3, 48.0e3];
/// Images pour la forme, la matière, puis la lumière.
const ETAPES: [u32; 3] = [16, 1, 8];
/// Au-dessus des nuages de cette hauteur [m], le grand cache suffit.
const PORTEE: f64 = 45.0e3;
const PLAFOND: f64 = 18.0e3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Repere {
    haut: Vec3,
    astre: Vec3,
    /// Demi-côté [rad].
    demi: f64,
    /// Demi-côté [m].
    metres: f64,
    /// Altitudes du volume [m].
    bas: f64,
    sommet: f64,
}
impl Repere {
    /// `o` : caméra en espace unité. Rien à éclairer : pas de nuage alentour, ou caméra trop haute.
    fn new(vue: Vue, rayon: f64, demi: f64, nuages: &[Niveau]) -> Option<Self> {
        let o = vue.o;
        let haut = o.unitaire()?;
        let (base, sommet) = bornes::autour(nuages, haut, 1.5 * demi / rayon)?;
        let (bas, sommet) = (
            (f64::from(base) / 255.0 * PLAFOND - 800.0).max(0.0),
            f64::from(sommet) / 255.0 * PLAFOND + 450.0,
        );
        ((o.norme() - 1.0) * rayon < sommet + PORTEE).then_some(Self {
            haut,
            astre: vue.astre(),
            demi: demi / rayon,
            metres: demi,
            bas,
            sommet,
        })
    }

    fn vaut(&self, autre: &Self) -> bool {
        (self.haut - autre.haut).norme() < 0.16 * self.demi
            && self.astre.scalaire(autre.astre) > cos(0.004)
            && (self.bas - autre.bas).abs() < 300.0
            && (self.sommet - autre.sommet).abs() < 600.0
    }

    fn nombres(&self, tranche: u32, pret: bool) -> [f64; 20] {
        let h = self.haut;
        let est = Vec3::new(-h.y, h.x, 0.0)
            .unitaire()
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        let nord = h.vectoriel(est);
        let s = self.astre;
        [
            est.x,
            est.y,
            est.z,
            self.demi,
            nord.x,
            nord.y,
            nord.z,
            self.bas,
            h.x,
            h.y,
            h.z,
            self.sommet,
            s.x,
            s.y,
            s.z,
            f64::from(tranche),
            f64::from(u8::from(pret)),
            2.0e-3 * self.metres / f64::from(FORME),
            0.0,
            0.0,
        ]
    }
}

/// Un volume et son double.
struct Etage {
    formes: [wgpu::TextureView; 2],
    eclats: [wgpu::TextureView; 2],
    boite: wgpu::Buffer,
    /// Écriture de la forme, de la matière puis de la lumière de chaque double.
    g_forme: [wgpu::BindGroup; 2],
    g_matiere: [wgpu::BindGroup; 2],
    g_lumiere: [wgpu::BindGroup; 2],
    /// Niveaux réduits : matière, puis chaque double.
    g_reduire: [Vec<wgpu::BindGroup>; 3],
    avant: usize,
    fait: Option<Repere>,
    en_cours: Option<(Repere, u32)>,
}

pub(crate) struct Pres {
    pub d_lire: wgpu::BindGroupLayout,
    etages: [Etage; ETAGES],
    /// Boîtes des volumes lus par l'image.
    boites: wgpu::Buffer,
    /// Selon le double présenté par chaque volume.
    g_lire: Vec<wgpu::BindGroup>,
    sculpter: wgpu::ComputePipeline,
    remplir: wgpu::ComputePipeline,
    eclairer: wgpu::ComputePipeline,
    reduire: wgpu::ComputePipeline,
}

/// Une étape à encoder pour un volume.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Travail {
    etage: usize,
    etape: u32,
    /// Toutes les étapes d'un seul coup.
    tout: bool,
}

/// Passe et part de ses tranches qui correspondent à une étape : (passe, première, nombre, dernière part).
fn passe_de(etape: u32) -> (usize, u32, u32, bool) {
    let mut debut = 0;
    for (i, n) in ETAPES.into_iter().enumerate() {
        if etape < debut + n {
            let tranches = TRANCHES / n;
            return (i, (etape - debut) * tranches, tranches, etape + 1 == debut + n);
        }
        debut += n;
    }
    unreachable!("étape au-delà de la dernière")
}

impl Etage {
    fn new(p: &Peripherique, d: [&wgpu::BindGroupLayout; 3], d_reduire: &wgpu::BindGroupLayout) -> Self {
        let texture = |format, cote, niveaux| {
            p.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("nuages proches"),
                size: wgpu::Extent3d {
                    width: cote,
                    height: cote,
                    depth_or_array_layers: TRANCHES,
                },
                mip_level_count: niveaux,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let entiere = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let niveaux = |t: &wgpu::Texture| -> Vec<_> {
            (0..NIVEAUX)
                .map(|n| {
                    t.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: n,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect()
        };
        let formes = [(); 2].map(|()| entiere(&texture(wgpu::TextureFormat::Rgba16Float, FORME, 1)));
        let lumieres = [(); 3].map(|()| texture(wgpu::TextureFormat::Rgba8Unorm, COTE, NIVEAUX));
        let boite = p.tampon(&[0; 80], wgpu::BufferUsages::UNIFORM);
        let ecrire = |quoi: usize, vers: &wgpu::Texture, lu: &wgpu::TextureView| {
            let vers = &niveaux(vers)[0];
            groupe_depuis(
                p,
                d[quoi],
                1,
                &[boite.as_entire_binding(), image(vers), image(lu)],
            )
        };
        let [matiere, a, b] = &lumieres;
        Self {
            g_forme: formes
                .each_ref()
                .map(|f| groupe(p, d[0], &[image(f), boite.as_entire_binding()])),
            g_matiere: formes.each_ref().map(|f| ecrire(1, matiere, f)),
            g_lumiere: [a, b].map(|t| ecrire(2, t, &entiere(matiere))),
            g_reduire: lumieres.each_ref().map(|t| {
                niveaux(t)
                    .windows(2)
                    .map(|v| groupe(p, d_reduire, &[image(&v[1]), image(&v[0])]))
                    .collect()
            }),
            eclats: [entiere(a), entiere(b)],
            formes,
            boite,
            avant: 0,
            fait: None,
            en_cours: None,
        }
    }
}

impl Pres {
    pub fn new(
        p: &Peripherique,
        terre: &str,
        d_terre: &wgpu::BindGroupLayout,
        d_lueur: &wgpu::BindGroupLayout,
    ) -> Self {
        let etapes = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
        let calcul = wgpu::ShaderStages::COMPUTE;
        let mut lus = vec![Lien::Volume; 2 * ETAGES];
        lus.push(Lien::Uniforme);
        let d_lire = disposition_depuis(p, "proche", etapes, 8, &lus);
        let d_forme = disposition(p, "forme proche", calcul, &[Lien::EcritureFine, Lien::Uniforme]);
        let d_ecrire = disposition_depuis(
            p,
            "proche écrit",
            calcul,
            1,
            &[Lien::Uniforme, Lien::Ecriture, Lien::Volume],
        );
        let d_reduire = disposition(p, "proche réduit", calcul, &[Lien::Ecriture, Lien::Volume]);
        let m = module(p, "proche", &[terre, include_str!("shaders/pres.wgsl")]);
        let r = module(p, "proche réduit", &[include_str!("shaders/reduire.wgsl")]);
        let etages: [Etage; ETAGES] =
            [(); ETAGES].map(|()| Etage::new(p, [&d_forme, &d_ecrire, &d_ecrire], &d_reduire));
        let boites = p.tampon(&[0; 80 * ETAGES], wgpu::BufferUsages::UNIFORM);
        let g_lire = (0..1usize << ETAGES)
            .map(|choix| {
                let double = |i: usize| choix >> i & 1;
                let mut lus: Vec<_> = etages
                    .iter()
                    .enumerate()
                    .map(|(i, e)| image(&e.formes[double(i)]))
                    .collect();
                lus.extend(
                    etages
                        .iter()
                        .enumerate()
                        .map(|(i, e)| image(&e.eclats[double(i)])),
                );
                lus.push(boites.as_entire_binding());
                groupe_depuis(p, &d_lire, 8, &lus)
            })
            .collect();
        let liens = |d| [None, Some(d_terre), Some(d_lueur), Some(d)];
        Self {
            sculpter: calcul_lie(p, &m, "sculpter_pres", &liens(&d_forme)),
            remplir: calcul_lie(p, &m, "remplir", &liens(&d_ecrire)),
            eclairer: calcul_lie(p, &m, "eclairer_pres", &liens(&d_ecrire)),
            reduire: calcul_lie(p, &r, "reduire", &[Some(&d_reduire)]),
            d_lire,
            etages,
            boites,
            g_lire,
        }
    }

    pub fn lire(&self) -> &wgpu::BindGroup {
        let choix: usize = self.etages.iter().enumerate().map(|(i, e)| e.avant << i).sum();
        &self.g_lire[choix]
    }

    /// Ce qu'il faut calculer pour cette vue. `coupe` : tout, tout de suite. Sinon un volume à la fois, le fin d'abord.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        vue: Option<(Vue, f64, &[Niveau])>,
        coupe: bool,
    ) -> Vec<Travail> {
        let mut travaux = Vec::new();
        let fin = ETAPES.iter().sum::<u32>();
        let mut nombres = Vec::with_capacity(20 * ETAGES);
        // Un volume commencé se finit avant qu'un autre ne commence.
        let occupe = self
            .etages
            .iter()
            .position(|e| e.en_cours.is_some_and(|c| c.1 < fin));
        for (i, e) in self.etages.iter_mut().enumerate() {
            let voulu = vue.and_then(|(v, rayon, nuages)| Repere::new(v, rayon, DEMIS[i], nuages));
            if let Some((r, etape)) = e.en_cours
                && etape == fin
            {
                e.avant = 1 - e.avant;
                e.fait = Some(r);
                e.en_cours = None;
            }
            match voulu {
                None => (e.fait, e.en_cours) = (None, None),
                Some(v) if coupe || e.fait.is_none() => {
                    e.fait = Some(v);
                    e.en_cours = None;
                    p.queue.write_buffer(&e.boite, 0, &octets(&v.nombres(0, true)));
                    travaux.push(Travail {
                        etage: i,
                        etape: 0,
                        tout: true,
                    });
                }
                Some(v) if occupe.is_none_or(|o| o == i) && travaux.is_empty() => {
                    if e.en_cours.is_none() && !e.fait.is_some_and(|f| f.vaut(&v)) {
                        e.en_cours = Some((v, 0));
                    }
                    if let Some((r, etape)) = e.en_cours {
                        let (_, premiere, ..) = passe_de(etape);
                        p.queue
                            .write_buffer(&e.boite, 0, &octets(&r.nombres(premiere, true)));
                        travaux.push(Travail {
                            etage: i,
                            etape,
                            tout: false,
                        });
                        e.en_cours = Some((r, etape + 1));
                    }
                }
                Some(_) => {}
            }
            nombres.extend(e.fait.map_or([0.0; 20], |r| r.nombres(0, true)));
        }
        p.queue.write_buffer(&self.boites, 0, &octets(&nombres));
        travaux
    }

    pub fn cuire(
        &self,
        e: &mut wgpu::CommandEncoder,
        terre: &wgpu::BindGroup,
        lueur: &wgpu::BindGroup,
        travaux: &[Travail],
    ) {
        for t in travaux {
            let etage = &self.etages[t.etage];
            let double = if t.tout { etage.avant } else { 1 - etage.avant };
            let passes = if t.tout {
                vec![(0, TRANCHES, true), (1, TRANCHES, true), (2, TRANCHES, true)]
            } else {
                let (i, _, tranches, finit) = passe_de(t.etape);
                vec![(i, tranches, finit)]
            };
            for (genre, tranches, finit) in passes {
                let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("nuages proches"),
                    timestamp_writes: None,
                });
                let (programme, g, cote, reduits) = match genre {
                    0 => (&self.sculpter, &etage.g_forme[double], FORME, &[][..]),
                    1 => (
                        &self.remplir,
                        &etage.g_matiere[double],
                        COTE,
                        &etage.g_reduire[0][..],
                    ),
                    _ => (
                        &self.eclairer,
                        &etage.g_lumiere[double],
                        COTE,
                        &etage.g_reduire[1 + double][..],
                    ),
                };
                q.set_pipeline(programme);
                q.set_bind_group(1, terre, &[]);
                q.set_bind_group(2, lueur, &[]);
                q.set_bind_group(3, g, &[]);
                q.dispatch_workgroups(cote / 8, cote / 8, tranches);
                if finit && !reduits.is_empty() {
                    q.set_pipeline(&self.reduire);
                    for (n, g) in reduits.iter().enumerate() {
                        let c = (COTE >> (n + 1)).div_ceil(8);
                        q.set_bind_group(0, g, &[]);
                        q.dispatch_workgroups(c, c, TRANCHES >> (n + 1));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn le_volume_suit_la_camera_et_se_tait_trop_haut() {
        // Partout des nuages de 1 à 3 km.
        let nuages: Vec<Niveau> = [64, 32, 16, 8].map(|c| vec![vec![[42, 14]; c * c]; 6]).to_vec();
        let r = 6.378e6;
        let lune = Vec3::new(1.0, 0.0, 0.0);
        let vue_de = |o| Vue {
            o,
            soleil: Vec3::new(0.0, 0.6, 0.8),
            second: Some(lune),
        };
        let vue =
            |x: f64, h: f64| Repere::new(vue_de(Vec3::new(1.0 + h / r, x / r, 0.0)), r, DEMIS[0], &nuages);
        let ici = vue(0.0, 100.0).unwrap();
        assert!(
            ici.bas < 200.0 && (3300.0..3600.0).contains(&ici.sommet),
            "{ici:?}"
        );
        assert!(ici.vaut(&vue(300.0, 900.0).unwrap()));
        assert!(!ici.vaut(&vue(1500.0, 100.0).unwrap()));
        assert!(vue(0.0, 60.0e3).is_none());
        // Soleil couché, la Lune éclaire le volume.
        let nuit = vue_de(Vec3::new(0.0, -0.6, -0.8));
        assert_eq!(nuit.astre(), lune);
        assert_eq!(vue_de(lune).astre(), Vec3::new(0.0, 0.6, 0.8));
        let clair: Vec<Niveau> = [64, 32, 16, 8].map(|c| vec![vec![[0, 255]; c * c]; 6]).to_vec();
        assert!(Repere::new(vue_de(Vec3::new(1.0, 0.0, 0.0)), r, DEMIS[0], &clair).is_none());
    }
}
