//! Tuiles fines : lesquelles l'image demande, lesquelles sont en mémoire graphique, et où le programme les trouve.
//!
//! Chaque archive a une pile de tuiles de taille fixe et une grille qui, pour chaque case du niveau le plus fin, nomme
//! la meilleure tuile présente et celle qu'elle remplace. La carte de base reste dessous : rien n'attend une tuile.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use kerr_contenu::texture::{Blocs, Codage};
use kerr_contenu::tuiles::{COTE, Cle, GRAND, NIVEAUX, Nature, Table, Tuile};
use kerr_mesures::math::{acos, racine};
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::CorpsVu;

use crate::cartes::copier_niveau;
use crate::geometrie::Projection;
use crate::peripherique::Peripherique;

/// Tuiles en mémoire par archive. Huit bits de la grille les désignent.
const PILE_MAX: u32 = 256;
/// Une carte est trop grossière quand un de ses points dépasse cette taille à l'image.
const GROSSIER: f64 = 0.9;
/// Secondes que met une tuile à remplacer la précédente.
const FONDU: f32 = 0.35;
/// Tuiles demandées en même temps par archive : assez pour occuper les fils, trop peu pour décoder du périmé.
const EN_ROUTE_MAX: usize = 12;

/// Tuile à lire sur le disque.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandeTuile {
    pub archive: String,
    pub nature: Nature,
    /// À rendre avec la tuile.
    pub carte: usize,
    pub cle: Cle,
    /// Position et taille dans le fichier.
    pub place: (u64, u32),
}

#[derive(Clone, Copy, Debug)]
struct Presente {
    couche: u32,
    /// Dernière image qui l'a demandée.
    vue: u64,
    /// De 0, à peine arrivée, à 1.
    fondu: f32,
}

pub(crate) struct Fines {
    archive: String,
    nature: Nature,
    table: Arc<Table>,
    pile: wgpu::Texture,
    pub vue_pile: wgpu::TextureView,
    grille: wgpu::Texture,
    pub vue_grille: wgpu::TextureView,
    presentes: HashMap<Cle, Presente>,
    libres: Vec<u32>,
    en_route: HashSet<Cle>,
    /// Tuiles illisibles : redemandées à chaque image, elles occuperaient les fils pour rien.
    refusees: HashSet<Cle>,
    changee: bool,
}

/// Pile et grille vides, pour une carte sans archive.
pub(crate) fn absentes(p: &Peripherique, nature: Nature) -> (wgpu::TextureView, wgpu::TextureView) {
    let pile = texture(p, 4, 1, 1, format(nature));
    let grille = texture(p, 1, 6, 1, wgpu::TextureFormat::R32Uint);
    (en_pile(&pile), en_pile(&grille))
}

fn format(n: Nature) -> wgpu::TextureFormat {
    match n {
        Nature::Couleur(Codage::Srgb) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        Nature::Couleur(Codage::Lineaire) => wgpu::TextureFormat::Bc7RgbaUnorm,
        Nature::Grandeur => wgpu::TextureFormat::Bc4RUnorm,
        // Un mètre par pas à toute altitude. Un demi-flottant en sauterait huit au sommet de l'Everest.
        Nature::Hauteurs => wgpu::TextureFormat::R16Snorm,
    }
}

fn texture(
    p: &Peripherique,
    cote: usize,
    couches: u32,
    niveaux: usize,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    p.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("tuiles"),
        size: wgpu::Extent3d {
            width: cote as u32,
            height: cote as u32,
            depth_or_array_layers: couches,
        },
        mip_level_count: niveaux as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn octets_de(t: &wgpu::Texture) -> u64 {
    let (l, h) = t.format().block_dimensions();
    let bloc = u64::from(t.format().block_copy_size(None).unwrap_or(0));
    let blocs: u64 = (0..t.mip_level_count())
        .map(|n| {
            u64::from((t.width() >> n).max(1).div_ceil(l)) * u64::from((t.height() >> n).max(1).div_ceil(h))
        })
        .sum();
    blocs * bloc * u64::from(t.depth_or_array_layers())
}

fn en_pile(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// Direction du centre d'une tuile et plus grand angle qui l'en sépare d'un coin.
fn etendue(c: Cle) -> (Vec3, f64) {
    let pas = 2.0 / f64::from(1u32 << c.niveau);
    let coin = |x: f64, y: f64| {
        let s = (f64::from(c.colonne) + x) * pas - 1.0;
        let t = (f64::from(c.ligne) + y) * pas - 1.0;
        let v = match c.face {
            0 => Vec3::new(1.0, -t, -s),
            1 => Vec3::new(-1.0, -t, s),
            2 => Vec3::new(s, 1.0, t),
            3 => Vec3::new(s, -1.0, -t),
            4 => Vec3::new(s, -t, 1.0),
            _ => Vec3::new(-s, -t, -1.0),
        };
        v * (1.0 / v.norme())
    };
    let centre = coin(0.5, 0.5);
    let angle = [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)]
        .iter()
        .map(|&(x, y)| acos(centre.scalaire(coin(x, y)).clamp(-1.0, 1.0)))
        .fold(0.0, f64::max);
    (centre, angle)
}

/// Ce que l'image peut montrer d'un corps, en rayons de ce corps.
struct Regard {
    camera: Vec3,
    /// Axes de la caméra dans ceux du corps.
    droite: Vec3,
    haut: Vec3,
    avant: Vec3,
    /// Demi-largeur et demi-hauteur de l'image à une distance d'un.
    demi: (f64, f64),
    focale: f64,
    /// Angle au centre entre le point survolé et le dernier lieu visible, relief compris.
    horizon: f64,
}

impl Regard {
    fn new(vu: &CorpsVu, p: &Projection, relief: f64) -> Option<Self> {
        let r = vu.rayons.0;
        let camera = vu.axes.appliquer(-vu.vers) * (1.0 / r);
        let d = camera.norme();
        if d <= 1.0 {
            return None;
        }
        let [droite, haut, arriere] = p.axes.0.map(|a| vu.axes.appliquer(a));
        Some(Self {
            camera,
            droite,
            haut,
            avant: -arriere,
            demi: (p.largeur * 0.5 / p.focale, p.hauteur * 0.5 / p.focale),
            focale: p.focale,
            horizon: acos(1.0 / d) + acos(1.0 / (1.0 + relief / r)),
        })
    }

    /// Taille à l'image d'un point de cette tuile, au plus près. `None` : tuile hors de vue.
    fn point(&self, c: Cle) -> Option<f64> {
        let (centre, angle) = etendue(c);
        let d = self.camera.norme();
        // Un quart de degré : écart entre la normale au sol et la direction depuis le centre.
        let marge = angle + 0.005;
        let au_centre = acos((centre.scalaire(self.camera) / d).clamp(-1.0, 1.0));
        if au_centre > self.horizon + marge {
            return None;
        }
        let v = centre - self.camera;
        let rayon = 2.0 * kerr_mesures::math::sin((marge * 0.5).min(1.5));
        let z = v.scalaire(self.avant);
        let dehors = |axe: Vec3, demi: f64| {
            let x = v.scalaire(axe).abs();
            // Distance au plan du bord de l'image.
            (x - demi * z) / racine(1.0 + demi * demi) > rayon
        };
        if z < -rayon || dehors(self.droite, self.demi.0) || dehors(self.haut, self.demi.1) {
            return None;
        }
        let distance = (v.norme() - rayon).max(d - 1.0);
        let maille = core::f64::consts::FRAC_PI_2 / (COTE as f64 * f64::from(1u32 << c.niveau));
        Some(maille / distance * self.focale)
    }
}

/// Tuiles que cette image devrait avoir, des plus larges aux plus fines, les plus grossières à l'écran d'abord.
/// Jamais plus que la pile n'en tient : une tuile demandée doit pouvoir rester, ou elle serait relue sans fin.
fn voulues(vu: &CorpsVu, p: &Projection, relief: f64, t: &Table, pile: usize) -> Vec<Cle> {
    let Some(r) = Regard::new(vu, p, relief) else {
        return Vec::new();
    };
    let mut a_voir: Vec<Cle> = (0..6)
        .map(|face| Cle {
            niveau: 0,
            face,
            ligne: 0,
            colonne: 0,
        })
        .collect();
    let mut trouvees = Vec::new();
    while let Some(c) = a_voir.pop() {
        let Some(point) = r.point(c) else { continue };
        // Une tuile absente peut avoir des filles présentes : un îlot dans une mer unie.
        if t.place(c).is_some() {
            trouvees.push((c, point));
        }
        if point <= GROSSIER || c.niveau >= t.dernier() {
            continue;
        }
        for k in 0..4 {
            a_voir.push(Cle {
                niveau: c.niveau + 1,
                face: c.face,
                ligne: c.ligne * 2 + k / 2,
                colonne: c.colonne * 2 + k % 2,
            });
        }
    }
    trouvees.sort_by(|a, b| a.0.niveau.cmp(&b.0.niveau).then(b.1.total_cmp(&a.1)));
    trouvees.truncate(pile);
    trouvees.into_iter().map(|t| t.0).collect()
}

impl Fines {
    /// `pile` : tuiles gardées en mémoire graphique.
    pub fn new(p: &Peripherique, archive: &str, nature: Nature, table: Arc<Table>, pile: u32) -> Self {
        let pile = pile.min(PILE_MAX);
        let t = texture(p, GRAND, pile, NIVEAUX, format(nature));
        let grille = texture(p, 1 << table.dernier(), 6, 1, wgpu::TextureFormat::R32Uint);
        Self {
            archive: archive.to_owned(),
            nature,
            vue_pile: en_pile(&t),
            pile: t,
            vue_grille: en_pile(&grille),
            grille,
            table,
            presentes: HashMap::new(),
            libres: (0..pile).rev().collect(),
            en_route: HashSet::new(),
            refusees: HashSet::new(),
            changee: true,
        }
    }

    /// Premier et dernier niveaux de l'archive, pour le programme.
    pub fn niveaux(&self) -> (f64, f64) {
        (self.table.premier().into(), self.table.dernier().into())
    }

    /// Mémoire graphique de la pile et de la grille. Le format le dit lui-même : une liste à la main avait sous-compté les
    /// hauteurs de moitié quand il a changé.
    pub fn octets(&self) -> u64 {
        octets_de(&self.pile) + octets_de(&self.grille)
    }

    /// Note ce que l'image demande et rend ce qu'il faut lire.
    pub fn demander(
        &mut self,
        vu: &CorpsVu,
        p: &Projection,
        relief: f64,
        image: u64,
        carte: usize,
    ) -> Vec<DemandeTuile> {
        let mut demandes = Vec::new();
        let pile = self.pile.depth_or_array_layers() as usize;
        for c in voulues(vu, p, relief, &self.table, pile) {
            if let Some(t) = self.presentes.get_mut(&c) {
                t.vue = image;
            } else if self.en_route.len() < EN_ROUTE_MAX
                && !self.en_route.contains(&c)
                && !self.refusees.contains(&c)
                && let Some(place) = self.table.place(c)
            {
                self.en_route.insert(c);
                demandes.push(DemandeTuile {
                    archive: self.archive.clone(),
                    nature: self.nature,
                    carte,
                    cle: c,
                    place,
                });
            }
        }
        demandes
    }

    /// Une couche libre, ou celle de la tuile oubliée depuis le plus longtemps.
    fn couche(&mut self, image: u64) -> Option<u32> {
        if let Some(c) = self.libres.pop() {
            return Some(c);
        }
        let (cle, t) = self
            .presentes
            .iter()
            .filter(|(_, t)| t.vue < image)
            .min_by_key(|(c, t)| (t.vue, std::cmp::Reverse(c.niveau), **c))
            .map(|(c, t)| (*c, *t))?;
        self.presentes.remove(&cle);
        Some(t.couche)
    }

    /// Une demande n'a pas pu partir : elle sera refaite.
    pub fn abandonner(&mut self, cle: Cle) {
        self.en_route.remove(&cle);
    }

    /// Range une tuile lue. `None` : illisible, elle ne sera pas redemandée.
    pub fn poser(&mut self, p: &Peripherique, cle: Cle, tuile: Option<&Tuile>, image: u64) {
        self.en_route.remove(&cle);
        let Some(tuile) = tuile else {
            self.refusees.insert(cle);
            return;
        };
        let Some(couche) = self.couche(image) else { return };
        match tuile {
            Tuile::Texture(t) => {
                for (n, o) in t.niveaux.iter().enumerate() {
                    let cote = (GRAND >> n).next_multiple_of(4);
                    let ligne = cote / 4 * if t.blocs == Blocs::Bc7 { 16 } else { 8 };
                    copier_niveau(
                        p,
                        &self.pile,
                        (n, couche as usize),
                        (cote, cote),
                        (ligne, cote / 4),
                        o,
                    );
                }
            }
            Tuile::Hauteurs(h) => {
                let mut niveau = h.clone();
                for n in 0..NIVEAUX {
                    let cote = GRAND >> n;
                    if n > 0 {
                        niveau = reduire(&niveau, cote * 2);
                    }
                    let o: Vec<u8> = niveau
                        .iter()
                        .flat_map(|&m| m.max(-i16::MAX).to_le_bytes())
                        .collect();
                    copier_niveau(
                        p,
                        &self.pile,
                        (n, couche as usize),
                        (cote, cote),
                        (cote * 2, cote),
                        &o,
                    );
                }
            }
        }
        self.presentes.insert(
            cle,
            Presente {
                couche,
                vue: image,
                fondu: 0.0,
            },
        );
        self.changee = true;
    }

    /// Avance les fondus et met la grille à jour si quelque chose a changé.
    pub fn avancer(&mut self, p: &Peripherique, dt: f32, coupe: bool) {
        for t in self.presentes.values_mut().filter(|t| t.fondu < 1.0) {
            t.fondu = if coupe {
                1.0
            } else {
                (t.fondu + dt / FONDU).min(1.0)
            };
            self.changee = true;
        }
        if !self.changee {
            return;
        }
        self.changee = false;
        let cote = 1usize << self.table.dernier();
        let mut cases = Vec::with_capacity(6 * cote * cote * 4);
        for face in 0..6 {
            for ligne in 0..cote as u16 {
                for colonne in 0..cote as u16 {
                    let c = Cle {
                        niveau: self.table.dernier(),
                        face,
                        ligne,
                        colonne,
                    };
                    cases.extend(self.case(c).to_le_bytes());
                }
            }
        }
        p.queue.write_texture(
            self.grille.as_image_copy(),
            &cases,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(cote as u32 * 4),
                rows_per_image: Some(cote as u32),
            },
            self.grille.size(),
        );
    }

    /// Meilleure tuile présente au-dessus d'une case, celle d'avant, et la part de la première.
    ///
    /// Bits 0 à 7 et 8 à 11 : couche et niveau. 12 à 19 et 20 à 23 : celle d'avant, niveau 15 s'il n'y en a pas.
    /// 24 à 30 : part. 31 : présente.
    fn case(&self, c: Cle) -> u32 {
        let mut trouvees = std::iter::successors(Some(c), |c| c.mere())
            .take_while(|c| c.niveau >= self.table.premier())
            .filter_map(|c| self.presentes.get(&c).map(|t| (c, t)));
        let Some((a, t)) = trouvees.next() else { return 0 };
        let mot = |c: Cle, t: &Presente| t.couche | u32::from(c.niveau) << 8;
        let avant = trouvees.next().map_or(15 << 8, |(c, t)| mot(c, t));
        mot(a, t) | avant << 12 | ((t.fondu * 127.0 + 0.5) as u32) << 24 | 1 << 31
    }
}

fn reduire(m: &[i16], cote: usize) -> Vec<i16> {
    let v = |x: usize, y: usize| i32::from(m[y * cote + x]);
    (0..cote * cote / 4)
        .map(|i| {
            let (x, y) = (i % (cote / 2) * 2, i / (cote / 2) * 2);
            ((v(x, y) + v(x + 1, y) + v(x, y + 1) + v(x + 1, y + 1) + 2).div_euclid(4)) as i16
        })
        .collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_mesures::repere::Matrice3;
    use proptest::prelude::*;

    /// Archive dont toutes les tuiles existent, aux niveaux 3 et 4.
    fn table() -> Table {
        let n = 6 * (64 + 256);
        let mut o = b"KTUI".to_vec();
        for m in [1, 512, 8, 3, 2u32] {
            o.extend(m.to_le_bytes());
        }
        let debut = (24 + n * 12) as u64;
        for i in 0..n as u64 {
            o.extend((debut + i).to_le_bytes());
            o.extend(1u32.to_le_bytes());
        }
        o.resize(o.len() + n, 0);
        Table::lire("x", &o[..], o.len() as u64).unwrap()
    }
    fn vue(altitude: f64, focale: f64) -> (CorpsVu, Projection) {
        // À l'aplomb de la longitude 0, le regard vers le centre.
        let vers = Vec3::new(0.0, 0.0, -(1.7374e6 + altitude));
        let axes = Matrice3([
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ]);
        let vu = CorpsVu {
            vers,
            axes,
            rayons: (1.7374e6, 1.7374e6),
            voisins: Vec::new(),
        };
        let p = Projection {
            largeur: 1920.0,
            hauteur: 1080.0,
            focale,
            axes: Matrice3::IDENTITE,
        };
        (vu, p)
    }

    #[test]
    fn la_finesse_suit_la_distance() {
        let t = table();
        let finesses = |altitude: f64, focale: f64| {
            let (vu, p) = vue(altitude, focale);
            let v = voulues(&vu, &p, 1e4, &t, 256);
            (
                v.iter().filter(|c| c.niveau == 3).count(),
                v.iter().filter(|c| c.niveau == 4).count(),
            )
        };
        // De loin, la carte de base suffit. De près, les deux niveaux, en nombre borné.
        assert_eq!(finesses(2.0e7, 1000.0), (0, 0));
        let (a, b) = finesses(1.0e5, 1000.0);
        assert!((1..20).contains(&a) && (1..40).contains(&b), "{a} {b}");
        // À la loupe depuis loin : peu de tuiles, toutes au plus fin.
        let (a, b) = finesses(2.0e7, 1.0e5);
        assert!((1..10).contains(&a) && (1..20).contains(&b), "{a} {b}");
    }

    /// Une pile trop petite garde d'abord les tuiles larges, toujours les mêmes pour une même vue.
    #[test]
    fn jamais_plus_que_la_pile() {
        let (t, (vu, p)) = (table(), vue(1.0e5, 1000.0));
        let tout = voulues(&vu, &p, 1e4, &t, 256);
        assert!(tout.len() > 8);
        assert_eq!(voulues(&vu, &p, 1e4, &t, 8), tout[..8]);
        assert!(tout.is_sorted_by_key(|c| c.niveau));
    }

    #[test]
    fn hauteurs_reduites() {
        assert_eq!(
            reduire(&[1, 2, 3, 4, -5, -6, -7, -9, 1, 1, 0, 0, 1, 1, 0, 2], 4),
            [-2, -2, 1, 1]
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 400, failure_persistence: None, ..ProptestConfig::default() })]

        /// Tout lieu visible à l'image a sa tuile, si sa carte y est trop grossière.
        #[test]
        fn rien_de_visible_n_est_oublie(
            altitude in 1.0e5f64..5.0e6, focale in 500.0f64..2.0e4,
            tourne in prop::array::uniform3(-3.0f64..3.0), vise in (-0.6f64..0.6, -0.6f64..0.6),
            points in prop::collection::vec((0.0f64..1920.0, 0.0f64..1080.0), 24),
        ) {
            let t = table();
            let (mut vu, mut p) = vue(altitude, focale);
            let q = Matrice3::autour_x(tourne[0]).apres(&Matrice3::autour_y(tourne[1])).apres(&Matrice3::autour_z(tourne[2]));
            vu.axes = q.apres(&vu.axes);
            p.axes = Matrice3::autour_x(vise.0).apres(&Matrice3::autour_y(vise.1));
            let liste = voulues(&vu, &p, 1e4, &t, 256);
            let r = vu.rayons.0;
            for (x, y) in points {
                let d = p.axes.transposee().appliquer(Vec3::new((x - 960.0) / focale, (540.0 - y) / focale, -1.0)).unitaire().unwrap();
                let (b, c) = (d.scalaire(vu.vers), vu.vers.scalaire(vu.vers) - r * r);
                if b <= 0.0 || b * b < c { continue }
                let distance = b - (b * b - c).sqrt();
                let lieu = vu.axes.appliquer(d * distance - vu.vers).unitaire().unwrap();
                // Taille à l'image d'un point de la carte de base, de niveau 2.
                let point = core::f64::consts::FRAC_PI_2 / 2048.0 * r / distance * focale;
                if point > 1.0 {
                    let present = liste.iter().filter(|c| c.niveau == 3).any(|c| {
                        let (centre, angle) = etendue(*c);
                        acos(centre.scalaire(lieu).clamp(-1.0, 1.0)) <= angle + 1e-9
                    });
                    prop_assert!(present, "{lieu:?} à {distance}, point {point}");
                }
            }
        }
    }

    #[test]
    fn etendue_des_tuiles() {
        let racine_face = Cle {
            niveau: 0,
            face: 4,
            ligne: 0,
            colonne: 0,
        };
        let (c, a) = etendue(racine_face);
        assert!(
            (c - Vec3::new(0.0, 0.0, 1.0)).norme() < 1e-15 && (a - acos(1.0 / 3f64.sqrt())).abs() < 1e-12
        );
    }
}
