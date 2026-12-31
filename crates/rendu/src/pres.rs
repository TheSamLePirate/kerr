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
    Lien, Vue, calcul_lie, calcul_regle, disposition, disposition_de, disposition_depuis, groupe,
    groupe_depuis, image, module,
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
/// Images pour la forme, la matière, le vide sûr, puis la lumière.
const ETAPES: [u32; 4] = [16, 1, 2, 8];
/// Étapes qui se servent du brouillon : la lumière n'en a plus besoin.
const BROUILLON: u32 = ETAPES[0] + ETAPES[1] + ETAPES[2];
/// Au-dessus des nuages de cette hauteur [m], le calcul lointain suffit. Vu d'en haut, il montre mieux les bosses et leurs ombres : à
/// 45 km, le ciel s'aplatissait en approchant. Il coûte alors 0,6 ms de plus sur M1 Max.
const PORTEE: f64 = 10.0e3;
const PLAFOND: f64 = 18.0e3;
/// Ils prennent la place du calcul lointain peu à peu, sur cette descente [m]. D'un coup, tout le ciel changeait.
const FONDU: f64 = 8.0e3;
/// Plus haut que cette altitude [m], aucun volume n'est jamais prêt.
pub(crate) const JAMAIS: f64 = PORTEE + PLAFOND + 1.0e3;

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

    /// Part de ces volumes dans l'image, vue de cette altitude [m].
    fn part(&self, altitude: f64) -> f64 {
        let x = ((self.sommet + PORTEE - altitude) / FONDU).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    }

    fn nombres(&self, tranche: u32, part: f64) -> [f64; 20] {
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
            part,
            2.0e-3 * self.metres / f64::from(FORME),
            0.0,
            0.0,
        ]
    }
}

/// Hauteurs [m] entre lesquelles tiennent les nuages des volumes prêts. `version` change avec le contenu de l'un d'eux.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Etendue {
    pub bas: f64,
    pub sommet: f64,
    pub version: u32,
}

/// Un volume et son double.
struct Etage {
    formes: [wgpu::TextureView; 2],
    eclats: [wgpu::TextureView; 2],
    boite: wgpu::Buffer,
    /// Écriture du brouillon de forme, de la matière, puis de la forme et de la lumière de chaque double.
    g_brouillon: wgpu::BindGroup,
    g_matiere: wgpu::BindGroup,
    g_forme: [wgpu::BindGroup; 2],
    g_lumiere: [wgpu::BindGroup; 2],
    /// Niveaux réduits : matière, puis chaque double.
    g_reduire: [Vec<wgpu::BindGroup>; 3],
    suivi: Suivi,
}

pub(crate) struct Pres {
    pub d_lire: wgpu::BindGroupLayout,
    /// `partage`.
    partage: f64,
    etages: [Etage; ETAGES],
    /// Boîtes des volumes lus par l'image.
    boites: wgpu::Buffer,
    /// Selon le double présenté par chaque volume.
    g_lire: Vec<wgpu::BindGroup>,
    sculpter: wgpu::ComputePipeline,
    remplir: wgpu::ComputePipeline,
    vider: wgpu::ComputePipeline,
    eclairer: wgpu::ComputePipeline,
    /// Moyenne de la matière, où une case reste occupée si l'une des siennes l'est, puis de la lumière.
    reduire: [wgpu::ComputePipeline; 2],
    /// Volumes achevés depuis le début.
    version: u32,
}

/// Une étape à encoder pour un volume.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Travail {
    etage: usize,
    etape: u32,
    /// Toutes les étapes d'un seul coup.
    tout: bool,
    repere: Repere,
}

/// Où en est un volume.
#[derive(Clone, Copy, Debug, Default)]
struct Suivi {
    /// Celui de ses deux exemplaires qui se lit.
    avant: usize,
    /// Repère de l'exemplaire lu, puis de celui qui se calcule et sa prochaine étape.
    fait: Option<Repere>,
    en_cours: Option<(Repere, u32)>,
}

/// Étapes de cette image pour chaque volume, d'après celui que la vue demande.
fn prevoir(suivis: &mut [Suivi; ETAGES], voulus: [Option<Repere>; ETAGES], coupe: bool) -> Vec<Travail> {
    let fin = ETAPES.iter().sum::<u32>();
    let mut travaux = Vec::new();
    for (i, (s, voulu)) in suivis.iter_mut().zip(voulus).enumerate() {
        if let Some((r, etape)) = s.en_cours
            && etape == fin
        {
            s.avant = 1 - s.avant;
            s.fait = Some(r);
            s.en_cours = None;
        }
        match voulu {
            None => (s.fait, s.en_cours) = (None, None),
            Some(v) if coupe || s.fait.is_none() => {
                (s.fait, s.en_cours) = (Some(v), None);
                travaux.push(Travail {
                    etage: i,
                    etape: 0,
                    tout: true,
                    repere: v,
                });
            }
            Some(_) => {}
        }
    }
    if !travaux.is_empty() {
        // Un volume calculé d'un coup a pris le brouillon, commun à tous : celui qui s'en servait encore repart.
        for (_, etape) in suivis.iter_mut().filter_map(|s| s.en_cours.as_mut()) {
            if *etape < BROUILLON {
                *etape = 0;
            }
        }
        return travaux;
    }
    // Un volume commencé se finit avant qu'un autre ne commence.
    let occupe = suivis.iter().position(|s| s.en_cours.is_some());
    for (i, (s, voulu)) in suivis.iter_mut().zip(voulus).enumerate() {
        if occupe.is_some_and(|o| o != i) {
            continue;
        }
        if s.en_cours.is_none()
            && let Some(v) = voulu
            && !s.fait.is_some_and(|f| f.vaut(&v))
        {
            s.en_cours = Some((v, 0));
        }
        if let Some((r, etape)) = &mut s.en_cours {
            travaux.push(Travail {
                etage: i,
                etape: *etape,
                tout: false,
                repere: *r,
            });
            *etape += 1;
            break;
        }
    }
    travaux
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

struct Dispositions {
    brouillon: wgpu::BindGroupLayout,
    ecrire: wgpu::BindGroupLayout,
    vider: wgpu::BindGroupLayout,
    reduire: wgpu::BindGroupLayout,
}

fn texture(p: &Peripherique, format: wgpu::TextureFormat, cote: u32, niveaux: u32) -> wgpu::Texture {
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
}
fn forme(p: &Peripherique) -> wgpu::Texture {
    texture(p, wgpu::TextureFormat::Rgba16Float, FORME, 1)
}
fn entiere(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Etage {
    fn new(p: &Peripherique, d: &Dispositions, brouillon: &wgpu::TextureView) -> Self {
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
        let formes = [(); 2].map(|()| entiere(&forme(p)));
        let lumieres = [(); 3].map(|()| texture(p, wgpu::TextureFormat::Rgba8Unorm, COTE, NIVEAUX));
        let boite = p.tampon(&[0; 80], wgpu::BufferUsages::UNIFORM);
        let ecrire = |vers: &wgpu::Texture, lu: &wgpu::TextureView| {
            let vers = &niveaux(vers)[0];
            groupe_depuis(
                p,
                &d.ecrire,
                1,
                &[boite.as_entire_binding(), image(vers), image(lu)],
            )
        };
        let [matiere, a, b] = &lumieres;
        Self {
            g_brouillon: groupe(p, &d.brouillon, &[image(brouillon), boite.as_entire_binding()]),
            g_matiere: ecrire(matiere, brouillon),
            g_forme: formes.each_ref().map(|f| {
                // La liaison 2 ne sert pas ici : `vider` n'écrit que la forme.
                p.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("vide sûr"),
                    layout: &d.vider,
                    entries: &[
                        (0, image(f)),
                        (1, boite.as_entire_binding()),
                        (3, image(&entiere(matiere))),
                        (4, image(brouillon)),
                    ]
                    .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }),
                })
            }),
            g_lumiere: [a, b].map(|t| ecrire(t, &entiere(matiere))),
            g_reduire: lumieres.each_ref().map(|t| {
                niveaux(t)
                    .windows(2)
                    .map(|v| groupe(p, &d.reduire, &[image(&v[1]), image(&v[0])]))
                    .collect()
            }),
            eclats: [entiere(a), entiere(b)],
            formes,
            boite,
            suivi: Suivi::default(),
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
        let d = Dispositions {
            brouillon: disposition(p, "forme proche", calcul, &[Lien::EcritureFine, Lien::Uniforme]),
            ecrire: disposition_depuis(
                p,
                "proche écrit",
                calcul,
                1,
                &[Lien::Uniforme, Lien::Ecriture, Lien::Volume],
            ),
            vider: disposition_de(
                p,
                "vide sûr",
                calcul,
                &[
                    (0, Lien::EcritureFine),
                    (1, Lien::Uniforme),
                    (3, Lien::Volume),
                    (4, Lien::Volume),
                ],
            ),
            reduire: disposition(p, "proche réduit", calcul, &[Lien::Ecriture, Lien::Volume]),
        };
        let m = module(p, "proche", &[terre, include_str!("shaders/pres.wgsl")]);
        let r = module(p, "proche réduit", &[include_str!("shaders/reduire.wgsl")]);
        // Un seul volume se calcule à la fois : le brouillon sert à tous. `prevoir` y veille.
        let brouillon = entiere(&forme(p));
        let etages: [Etage; ETAGES] = [(); ETAGES].map(|()| Etage::new(p, &d, &brouillon));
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
            sculpter: calcul_lie(p, &m, "sculpter_pres", &liens(&d.brouillon)),
            remplir: calcul_lie(p, &m, "remplir", &liens(&d.ecrire)),
            vider: calcul_lie(p, &m, "vider", &liens(&d.vider)),
            eclairer: calcul_lie(p, &m, "eclairer_pres", &liens(&d.ecrire)),
            reduire: [1.0, 0.0]
                .map(|plein| calcul_regle(p, &r, "reduire", &[Some(&d.reduire)], &[("PLEIN", plein)])),
            d_lire,
            version: 0,
            partage: 0.0,
            etages,
            boites,
            g_lire,
        }
    }

    /// Mémoire graphique [octets] : deux formes par volume et un brouillon, puis trois lumières et leurs niveaux réduits.
    pub fn octets() -> u64 {
        let etages = ETAGES as u64;
        let formes = (2 * etages + 1) * 8 * u64::from(FORME * FORME * TRANCHES);
        let lumieres: u64 = (0..NIVEAUX)
            .map(|n| 4 * u64::from((COTE >> n).pow(2) * (TRANCHES >> n)))
            .sum();
        formes + 3 * etages * lumieres
    }

    pub fn lire(&self) -> &wgpu::BindGroup {
        let choix: usize = self
            .etages
            .iter()
            .enumerate()
            .map(|(i, e)| e.suivi.avant << i)
            .sum();
        &self.g_lire[choix]
    }

    /// Combien l'image mêle ces volumes au calcul lointain, d'après l'altitude : zéro quand l'un des deux fait tout, un à parts égales.
    /// Chaque point tire alors au sort celui qu'il montre.
    pub fn partage(&self) -> f64 {
        self.partage
    }

    /// Où sont les nuages des volumes prêts, s'il y en a.
    pub fn etendue(&self) -> Option<Etendue> {
        let prets = || self.etages.iter().filter_map(|e| e.suivi.fait);
        let bas = prets().map(|r| r.bas).reduce(f64::min)?;
        let sommet = prets().map(|r| r.sommet).fold(bas, f64::max);
        Some(Etendue {
            bas,
            sommet,
            version: self.version,
        })
    }

    /// Ce qu'il faut calculer pour cette vue. `coupe` : tout, tout de suite. Sinon un volume à la fois, le fin d'abord.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        vue: Option<(Vue, f64, &[Niveau])>,
        coupe: bool,
    ) -> Vec<Travail> {
        let voulus = DEMIS.map(|demi| vue.and_then(|(v, rayon, nuages)| Repere::new(v, rayon, demi, nuages)));
        let mut suivis = self.etages.each_ref().map(|e| e.suivi);
        let travaux = prevoir(&mut suivis, voulus, coupe);
        let altitude = vue.map_or(0.0, |(v, rayon, _)| (v.o.norme() - 1.0) * rayon);
        let mut nombres = Vec::with_capacity(20 * ETAGES);
        self.partage = 0.0;
        for (e, suivi) in self.etages.iter_mut().zip(suivis) {
            self.version += u32::from(e.suivi.fait != suivi.fait);
            e.suivi = suivi;
            let part = suivi.fait.map_or(0.0, |r| r.part(altitude));
            self.partage = self.partage.max(4.0 * part * (1.0 - part));
            nombres.extend(suivi.fait.map_or([0.0; 20], |r| r.nombres(0, part)));
        }
        for t in &travaux {
            let premiere = if t.tout { 0 } else { passe_de(t.etape).1 };
            p.queue.write_buffer(
                &self.etages[t.etage].boite,
                0,
                &octets(&t.repere.nombres(premiere, 1.0)),
            );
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
        mut marques: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        for t in travaux {
            let etage = &self.etages[t.etage];
            let double = if t.tout {
                etage.suivi.avant
            } else {
                1 - etage.suivi.avant
            };
            let passes = if t.tout {
                (0..ETAPES.len()).map(|i| (i, TRANCHES, true)).collect()
            } else {
                let (i, _, tranches, finit) = passe_de(t.etape);
                vec![(i, tranches, finit)]
            };
            for (genre, tranches, finit) in passes {
                let mut q = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("nuages proches"),
                    timestamp_writes: marques.take(),
                });
                let (programme, g, cote, reduits) = match genre {
                    0 => (&self.sculpter, &etage.g_brouillon, FORME, &[][..]),
                    1 => (&self.remplir, &etage.g_matiere, COTE, &etage.g_reduire[0][..]),
                    2 => (&self.vider, &etage.g_forme[double], FORME, &[][..]),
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
                    q.set_pipeline(&self.reduire[usize::from(genre != 1)]);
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

    /// Le brouillon, tranche par tranche : à quel volume et à quel repère appartient ce qu'il contient.
    fn jouer(travaux: &[Travail], brouillon: &mut [Option<(usize, Repere)>]) -> Result<(), Travail> {
        for t in travaux {
            let a_lui = Some((t.etage, t.repere));
            if t.tout {
                brouillon.fill(a_lui);
                continue;
            }
            let (passe, premiere, nombre, _) = passe_de(t.etape);
            match passe {
                0 => brouillon[premiere as usize..][..nombre as usize].fill(a_lui),
                // La matière lit tout, le vide sûr sa part.
                1 if brouillon.iter().any(|b| *b != a_lui) => return Err(*t),
                2 if brouillon[premiere as usize..][..nombre as usize]
                    .iter()
                    .any(|b| *b != a_lui) =>
                {
                    return Err(*t);
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Ces volumes entrent dans l'image par rien, et finissent par la faire seuls. Prêts d'un coup, ils changeaient tout le ciel à la fois.
    #[test]
    fn les_volumes_proches_entrent_peu_a_peu() {
        const RAYON: f64 = 6.378e6;
        let nuages: [Niveau; 1] = [vec![vec![[200, 60]; 64]; 6]];
        let a = |altitude: f64| {
            let vue = Vue {
                o: Vec3::new(1.0 + altitude / RAYON, 0.0, 0.0),
                soleil: Vec3::new(1.0, 0.0, 0.0),
                second: None,
            };
            Repere::new(vue, RAYON, DEMIS[2], &nuages).map_or(0.0, |r| r.part(altitude))
        };
        let mut avant = a(80.0e3);
        assert_eq!(avant, 0.0);
        // Un centième du chemin par image : une descente rapide.
        for i in (0..8_000).rev() {
            let ici = a(f64::from(i) * 10.0);
            assert!((ici - avant).abs() < 0.01, "{} m : {avant} puis {ici}", i * 10);
            avant = ici;
        }
        assert_eq!((a(JAMAIS), avant), (0.0, 1.0));
    }

    /// Un nuage peut entrer à portée du petit volume pendant que le grand se calcule sur vingt-sept images. Chacun ne lit
    /// jamais que son propre brouillon, quel que soit l'instant.
    #[test]
    fn un_volume_ne_lit_que_son_brouillon() {
        let repere = |i: usize, x: f64| {
            let haut = Vec3::new(1.0, x, 0.0).unitaire().unwrap();
            Repere {
                haut,
                astre: Vec3::new(0.0, 0.6, 0.8),
                demi: DEMIS[i] / 6.378e6,
                metres: DEMIS[i],
                bas: 500.0,
                sommet: 9000.0,
            }
        };
        // La caméra part assez loin pour que le grand volume se recalcule, puis le petit apparaît `quand` images après.
        for quand in 0..40 {
            for perdu in [false, true] {
                let mut suivis = [Suivi::default(); ETAGES];
                let mut brouillon = vec![None; TRANCHES as usize];
                let depart = [None, None, Some(repere(2, 0.0))];
                jouer(&prevoir(&mut suivis, depart, false), &mut brouillon).unwrap();
                let mut calcules = 0;
                for image in 0..200 {
                    let petit = (image >= quand && !(perdu && image % 3 == 0)).then(|| repere(0, 0.01));
                    let travaux = prevoir(&mut suivis, [petit, None, Some(repere(2, 0.01))], false);
                    calcules += travaux.iter().filter(|t| t.etage == 2).count();
                    jouer(&travaux, &mut brouillon)
                        .unwrap_or_else(|t| panic!("petit volume à l'image {quand} : {t:?}"));
                }
                // Tant que le petit clignote, il reprend le brouillon sans cesse : le grand attend, mais ne ment pas.
                assert!(
                    perdu || suivis[2].fait == Some(repere(2, 0.01)),
                    "{quand} : {calcules}"
                );
            }
        }
    }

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
