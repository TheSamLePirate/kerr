//! Tuiles fines : lesquelles l'image demande, lesquelles sont en mémoire graphique, et où le programme les trouve.
//!
//! Chaque carte a une pile de tuiles de taille fixe, nourrie par plusieurs archives : la Terre entière, puis des lieux plus
//! fins. Un index par hachage dit au programme quelle tuile est là et laquelle elle remplace. Il pèse vingt kilo-octets,
//! que la Terre s'arrête à 300 mètres ou à 30 centimètres. La carte de base reste dessous : rien n'attend une tuile.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use kerr_contenu::texture::{Blocs, Codage};
use kerr_contenu::tuiles::{COTE, Cle, GRAND, NIVEAUX, Nature, Table, Tuile};
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::CorpsVu;

use crate::cartes::copier_niveau;
use crate::geometrie::Projection;
use crate::peripherique::Peripherique;
use crate::regard::{Altitudes, Regard};
use crate::terrain::Visibles;

/// Tuiles en mémoire par carte. Neuf bits de l'index les désignent.
pub(crate) const PILE_MAX: u32 = 512;
/// Niveau à partir duquel une archive de couleur montre un lieu au mètre. Du sol, une seule vue y demande plus de trois cents tuiles :
/// elle en garde deux fois plus que les autres.
const NIVEAU_D_UN_LIEU: u8 = 14;
/// Une carte est trop grossière quand un de ses points dépasse cette taille à l'image.
const GROSSIER: f64 = 0.9;
/// Secondes que met une tuile à remplacer la précédente.
const FONDU: f32 = 0.3;
/// Les mêmes quand une plus fine attend derrière elle. En tournant, quatre niveaux arrivent à la fois : à 0,3 s chacun, le dernier
/// paraissait quand le lieu quittait déjà l'image.
const FONDU_PRESSE: f32 = 0.1;
/// Horizons cuits par image, au plus : 1,8 ms chacun sur Mac mini M1. Le reste attend : une tuile ne se montre qu'une fois le sien
/// prêt. Un tour sur soi-même au sol en demande une centaine.
const CUISSONS: usize = 3;
/// Le Soleil a tourné de tant : l'horizon se recuit [rad]. `horizon.wgsl` compte une fois et demie plus.
const TOURNE: f64 = 0.02;
/// Tuiles demandées en même temps par carte : assez pour occuper les fils, trop peu pour décoder du périmé.
const EN_ROUTE_MAX: usize = 12;
/// Cases de l'index. Huit fois plus que de tuiles : une recherche tombe juste du premier coup, ou presque.
const CASES: usize = 4096;
/// Cases essayées à la suite par `chercher` dans `tuiles.wgsl`.
const ESSAIS: usize = 16;
/// Taille d'un index : couches, puis cases.
const OCTETS_INDEX: usize = PILE_MAX as usize * 16 + CASES * 8;
/// Cartes d'un corps : couleur, eau, relief.
pub(crate) const CARTES: usize = 3;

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
    /// Dans l'index, donc visible.
    publiee: bool,
    /// De 0, à peine arrivée, à 1.
    fondu: f32,
    /// Celle qui était à l'écran quand elle a paru, et qu'elle remplace peu à peu. Une intermédiaire arrivée en même temps n'y était
    /// pas encore.
    avant: Option<Cle>,
    /// Direction du Soleil, axes du corps, pour laquelle l'horizon est cuit. Sans elle, la tuile reste cachée.
    cuite: Option<Vec3>,
    /// Hauteur d'une valeur nulle, et mètres par unité.
    echelle: (f32, f32),
}

/// Racine de l'horizon, rapportée au plus haut gardé (`HORIZON_MAX` dans `relief.wgsl`), puis part de ciel.
pub(crate) const HORIZON: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Unorm;

/// Index des tuiles d'un corps, une partie par carte.
pub(crate) fn index_vide(p: &Peripherique) -> wgpu::Buffer {
    p.tampon(&[0; CARTES * OCTETS_INDEX], wgpu::BufferUsages::STORAGE)
}

/// Images avant de redemander une tuile illisible, doublées à chaque échec : de deux secondes à une minute.
const REPRISE: u64 = 120;

/// Une archive ouverte : son nom et sa table.
pub(crate) type Archive = (String, Arc<Table>);

pub(crate) struct Fines {
    archives: Vec<Archive>,
    nature: Nature,
    pile: wgpu::Texture,
    pub vue_pile: wgpu::TextureView,
    index: wgpu::Buffer,
    /// Partie de l'index qui est la sienne.
    rang: usize,
    presentes: HashMap<Cle, Presente>,
    libres: Vec<u32>,
    en_route: HashSet<Cle>,
    /// Tuiles illisibles : combien de fois, et l'image d'où les redemander. À chaque image, elles occuperaient les fils pour rien ;
    /// jamais, une erreur de disque passagère laisserait un trou jusqu'à la fin de la partie.
    refusees: HashMap<Cle, (u32, u64)>,
    changee: bool,
    /// Fois où l'index a été récrit.
    pub revision: u64,
    /// Tuiles que la dernière image voulait, de la plus large à la plus fine. La mémoire n'en tient peut-être pas autant.
    voulues: Vec<Cle>,
    /// Un bout du sol visible n'a de tuile à aucun niveau.
    nue: bool,
    /// Horizon vers le Soleil de chaque tuile de relief, dans les mêmes couches.
    horizons: Option<wgpu::Texture>,
}

/// Pile vide, pour une carte sans archive.
pub(crate) fn pile_absente(p: &Peripherique, nature: Nature) -> wgpu::TextureView {
    en_pile(&texture(p, 4, 1, 1, format(nature)))
}

fn format(n: Nature) -> wgpu::TextureFormat {
    match n {
        Nature::Couleur(Codage::Srgb) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        Nature::Couleur(Codage::Lineaire) => wgpu::TextureFormat::Bc7RgbaUnorm,
        Nature::Grandeur => wgpu::TextureFormat::Bc4RUnorm,
        // Chaque tuile a sa base et son pas. Un demi-flottant sauterait huit mètres au sommet de l'Everest.
        Nature::Hauteurs => wgpu::TextureFormat::R16Snorm,
    }
}

/// Horizons vides, pour un relief sans archive.
pub(crate) fn sans_horizons(p: &Peripherique) -> wgpu::TextureView {
    en_pile(&texture(p, 4, 1, 1, HORIZON))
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
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | if format == HORIZON {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            } else {
                wgpu::TextureUsages::COPY_DST
            },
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

/// Tuiles que cette image devrait avoir, des plus larges aux plus fines, les plus grossières à l'écran d'abord.
/// `sol` : celles sous la caméra comptent aussi, vues ou non. Jamais plus que la pile n'en tient : une tuile demandée doit pouvoir rester, ou elle serait relue sans fin.
///
/// Puis les places visibles sans aucune tuile : le sol y vient de la carte de base. Une archive n'écrit pas la mer unie, un lieu fin ne
/// couvre pas la Terre, et de très loin aucune tuile ne sert.
fn voulues(r: &Regard, altitudes: &Altitudes, archives: &[Archive], sol: bool) -> (Vec<Cle>, Vec<Cle>) {
    let premier = archives.iter().map(|a| a.1.premier()).min().unwrap_or(0);
    let mut nues = Vec::new();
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
        let bornes = altitudes.bornes(c);
        let sous = || (sol && r.sous(c)).then(|| (r.hauteur - bornes.1).max(0.0));
        let Some(distance) = r.distance(&r.tuile(c), bornes).or_else(sous) else {
            continue;
        };
        let maille = core::f64::consts::FRAC_PI_2 * r.rayons.0 / (COTE as f64 * f64::from(1u32 << c.niveau));
        let point = maille / distance.max(0.5) * r.focale;
        let presente = archives.iter().any(|a| a.1.place(c).is_some());
        if presente {
            trouvees.push((c, point));
        }
        // Une tuile absente peut avoir des filles présentes : un îlot dans une mer unie.
        let fin = point <= GROSSIER || !archives.iter().any(|a| a.1.continue_sous(c));
        if !presente && (c.niveau == premier || c.niveau < premier && fin) {
            nues.push(c);
        }
        if fin {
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
    (trouvees.into_iter().map(|t| t.0).collect(), nues)
}

/// Premier niveau des archives qui commencent après la fin de la plus large. Zéro : aucune.
fn lieux(niveaux: impl Iterator<Item = (u8, u8)> + Clone) -> u8 {
    let entiere = niveaux.clone().min().map_or(0, |n| n.1);
    niveaux.map(|n| n.0).filter(|&n| n > entiere).min().unwrap_or(0)
}

/// Case où commence la recherche d'une tuile. Même calcul que `chercher` dans `tuiles.wgsl`.
fn hacher(cle: u32, bas: u32) -> usize {
    let h = cle.wrapping_mul(2_654_435_761) ^ bas.wrapping_mul(2_246_822_519);
    (h ^ (h >> 15)) as usize % CASES
}

/// Horizon d'une tuile cuit sans ce qui l'entoure : une plus large manquait. Aucune direction du Soleil ne lui ressemble.
const A_REFAIRE: Vec3 = Vec3::NUL;

/// Mélange deux nombres en un seul, assez pour que deux suites différentes ne se confondent pas.
pub(crate) fn melanger(a: u64, b: u64) -> u64 {
    let x = (a.rotate_left(23) ^ b).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^ x >> 29
}

impl Fines {
    /// `pile` : tuiles gardées en mémoire graphique. `rang` : la partie de l'index qu'elle écrit.
    pub fn new(
        p: &Peripherique,
        archives: Vec<Archive>,
        nature: Nature,
        pile: u32,
        (index, rang): (&wgpu::Buffer, usize),
    ) -> Self {
        let lieu = archives.iter().any(|a| a.1.dernier() >= NIVEAU_D_UN_LIEU);
        let double = lieu && matches!(nature, Nature::Couleur(_));
        let pile = if double { 2 * pile } else { pile }.min(PILE_MAX);
        let t = texture(p, GRAND, pile, NIVEAUX, format(nature));
        Self {
            archives,
            nature,
            vue_pile: en_pile(&t),
            pile: t,
            index: index.clone(),
            rang,
            presentes: HashMap::new(),
            libres: (0..pile).rev().collect(),
            en_route: HashSet::new(),
            refusees: HashMap::new(),
            changee: true,
            revision: 0,
            voulues: Vec::new(),
            nue: true,
            horizons: None,
        }
    }

    /// Donne aussi à chaque tuile de relief son horizon vers le Soleil, et rend de quoi le lire.
    pub fn avec_horizons(&mut self, p: &Peripherique) -> wgpu::TextureView {
        let t = texture(p, GRAND, self.pile.depth_or_array_layers(), NIVEAUX, HORIZON);
        let vue = en_pile(&t);
        self.horizons = Some(t);
        vue
    }

    /// Tuile visible la plus fine au-dessus de celle-ci.
    fn dessous(&self, c: Cle) -> Option<(Cle, &Presente)> {
        std::iter::successors(c.mere(), |c| c.mere())
            .find_map(|m| self.presentes.get(&m).filter(|t| t.publiee).map(|t| (m, t)))
    }

    /// Ce que lit un lieu qui voudrait cette tuile, en un nombre : la plus fine qui soit là, son fondu et celle qu'elle remplace. Il change si, et seulement
    /// si, la hauteur lue change. Même choix que `placer` dans `tuiles.wgsl`. Zéro : la carte de base.
    pub fn lecture(&self, voulue: Cle) -> u64 {
        let numero = |c: Cle| {
            1 << 40
                | u64::from(c.niveau) << 35
                | u64::from(c.face) << 32
                | u64::from(c.ligne) << 16
                | u64::from(c.colonne)
        };
        let la = self.presentes.get(&voulue).filter(|t| t.publiee);
        let Some((cle, t)) = la.map(|t| (voulue, t)).or_else(|| self.dessous(voulue)) else {
            return 0;
        };
        let lu = numero(cle);
        if t.fondu >= 1.0 {
            return lu;
        }
        let avant = self.remplacee(cle, t).map_or(0, |(c, _)| numero(c));
        melanger(melanger(lu, avant), t.fondu.to_bits().into())
    }

    /// Tuile dont celle-ci prend peu à peu la place : ce qui était à l'écran quand elle a paru. Si la mémoire l'a chassée entre-temps,
    /// la plus fine qui reste au-dessus.
    fn remplacee(&self, c: Cle, t: &Presente) -> Option<(Cle, &Presente)> {
        t.avant
            .and_then(|m| Some((m, self.presentes.get(&m).filter(|t| t.publiee)?)))
            .or_else(|| self.dessous(c))
    }

    /// Vrai si une tuile peut paraître : celle qu'elle remplace a fini de le faire. Sinon l'image sauterait d'un coup de
    /// l'une à l'autre.
    fn peut_paraitre(&self, c: Cle) -> bool {
        self.dessous(c).is_none_or(|(_, t)| t.fondu >= 1.0)
    }

    /// Tuiles dont l'horizon est à cuire dans cette image, les nouvelles d'abord. `soleil` : axes du corps. Rend leur couche, et
    /// si elles arrivent : leur part de ciel est alors à cuire aussi.
    pub fn a_cuire(&mut self, soleil: Vec3, tout: bool) -> Vec<(Cle, u32, bool)> {
        if self.horizons.is_none() {
            return Vec::new();
        }
        let image = self.presentes.values().map(|t| t.vue).max().unwrap_or(0);
        let mut liste: Vec<(f64, Cle)> = self
            .presentes
            .iter()
            .filter_map(|(c, t)| {
                let ecart = t.cuite.map_or(f64::INFINITY, |b| (soleil - b).norme());
                let utile = match t.cuite {
                    None => tout || t.vue == image && self.peut_paraitre(*c),
                    Some(_) => t.vue == image,
                };
                (ecart > TOURNE && utile).then_some((ecart, *c))
            })
            .collect();
        liste.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        liste.truncate(if tout { usize::MAX } else { CUISSONS });
        let mut faites = Vec::with_capacity(liste.len());
        for (_, c) in liste {
            if let Some(t) = self.presentes.get_mut(&c) {
                let neuve = t.cuite.replace(soleil).is_none_or(|b| b == A_REFAIRE);
                faites.push((c, t.couche, neuve));
            }
        }
        faites
    }

    /// Une couche et un niveau de réduction des horizons, pour y dessiner.
    pub fn vue_horizon(&self, couche: u32, niveau: u32) -> Option<wgpu::TextureView> {
        let h = self.horizons.as_ref()?;
        Some(h.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: couche,
            array_layer_count: Some(1),
            base_mip_level: niveau,
            mip_level_count: Some(1),
            ..Default::default()
        }))
    }

    /// Premier et dernier niveaux de ses archives, pour le programme.
    pub fn niveaux(&self) -> (f64, f64) {
        let tables = || self.archives.iter().map(|a| &a.1);
        (
            tables().map(|t| t.premier()).min().unwrap_or(1).into(),
            tables().map(|t| t.dernier()).max().unwrap_or(1).into(),
        )
    }

    /// Premier niveau des lieux posés sur une carte entière, pour le programme. Zéro : il n'y en a pas.
    pub fn lieux(&self) -> f64 {
        lieux(self.archives.iter().map(|a| (a.1.premier(), a.1.dernier()))).into()
    }

    /// Niveaux de détail qui manquent en moyenne là où l'image en veut le plus : 0, tout est net ; 1, deux fois trop flou. Un
    /// fondu en cours compte pour ce qui lui reste.
    pub fn retard(&self) -> f64 {
        let meres: HashSet<Cle> = self.voulues.iter().filter_map(|c| c.mere()).collect();
        let (mut somme, mut nombre) = (0.0, 0);
        for c in self.voulues.iter().filter(|c| !meres.contains(c)) {
            let montree = std::iter::successors(Some(*c), |c| c.mere())
                .find_map(|m| self.presentes.get(&m).filter(|t| t.publiee).map(|t| (m, t)));
            somme += montree.map_or(f64::from(c.niveau), |(m, t)| {
                let avant = t.avant.map_or(0, |a| a.niveau);
                f64::from(c.niveau - m.niveau) + f64::from(1.0 - t.fondu) * f64::from(m.niveau - avant)
            });
            nombre += 1;
        }
        somme / f64::from(nombre.max(1))
    }

    /// Vrai si tout le sol de l'image a sa tuile, aussi large soit-elle, et parue en entier : plus rien à chercher sur la carte de base.
    pub fn partout(&self) -> bool {
        let Some(premier) = self.voulues.first().map(|c| c.niveau) else {
            return false;
        };
        let mut larges = self.voulues.iter().take_while(|c| c.niveau == premier);
        !self.nue && larges.all(|c| self.presentes.get(c).is_some_and(|t| t.publiee && t.fondu >= 1.0))
    }

    /// Vrai si une tuile prend en ce moment la place d'une autre.
    pub fn en_fondu(&self) -> bool {
        self.presentes.values().any(|t| t.publiee && t.fondu < 1.0)
    }

    /// Niveau le plus fin en mémoire.
    pub fn present(&self) -> Option<u8> {
        self.presentes
            .iter()
            .filter(|(_, t)| t.publiee)
            .map(|(c, _)| c.niveau)
            .max()
    }

    /// Mémoire graphique de la pile et des horizons. Le format le dit lui-même : une liste à la main avait sous-compté les
    /// hauteurs de moitié quand il a changé.
    pub fn octets(&self) -> u64 {
        octets_de(&self.pile) + OCTETS_INDEX as u64 + self.horizons.as_ref().map_or(0, octets_de)
    }

    /// Note ce que l'image demande et rend ce qu'il faut lire.
    pub fn demander(
        &mut self,
        vu: &CorpsVu,
        p: &Projection,
        altitudes: &Altitudes,
        visibles: Option<&Visibles>,
        image: u64,
        carte: usize,
    ) -> Vec<DemandeTuile> {
        let mut demandes = Vec::new();
        let Some(r) = Regard::new(vu, p, altitudes) else {
            return demandes;
        };
        let pile = self.pile.depth_or_array_layers() as usize;
        let (voulues, nues) = voulues(&r, altitudes, &self.archives, self.nature == Nature::Hauteurs);
        self.voulues = voulues;
        if let Some(v) = visibles {
            self.voulues.retain(|c| v.contient(*c));
        }
        self.nue = nues.iter().any(|c| visibles.is_none_or(|v| v.contient(*c)));
        for &c in self.voulues.iter().take(pile) {
            if let Some(t) = self.presentes.get_mut(&c) {
                t.vue = image;
            } else if self.en_route.len() < EN_ROUTE_MAX
                && !self.en_route.contains(&c)
                && self.refusees.get(&c).is_none_or(|r| r.1 <= image)
                && let Some((nom, place)) = self.archives.iter().find_map(|a| Some((&a.0, a.1.place(c)?)))
            {
                self.en_route.insert(c);
                demandes.push(DemandeTuile {
                    archive: nom.clone(),
                    nature: self.nature,
                    carte,
                    cle: c,
                    place,
                });
            }
        }
        demandes
    }

    /// Demande de relire une tuile déjà sur le GPU, pour la connaître aussi du côté du processeur.
    pub fn relire(&mut self, cle: Cle, carte: usize) -> Option<DemandeTuile> {
        if self.en_route.len() >= EN_ROUTE_MAX || self.en_route.contains(&cle) {
            return None;
        }
        let (archive, place) = self
            .archives
            .iter()
            .find_map(|a| Some((a.0.clone(), a.1.place(cle)?)))?;
        self.en_route.insert(cle);
        Some(DemandeTuile {
            archive,
            nature: self.nature,
            carte,
            cle,
            place,
        })
    }

    /// Une couche libre, ou celle de la tuile oubliée depuis le plus longtemps, et cette tuile.
    fn couche(&mut self, image: u64) -> Option<(u32, Option<Cle>)> {
        if let Some(c) = self.libres.pop() {
            return Some((c, None));
        }
        let (cle, t) = self
            .presentes
            .iter()
            .filter(|(_, t)| t.vue < image)
            .min_by_key(|(c, t)| (t.vue, std::cmp::Reverse(c.niveau), **c))
            .map(|(c, t)| (*c, *t))?;
        self.presentes.remove(&cle);
        self.changee = true;
        Some((t.couche, Some(cle)))
    }

    /// Une demande n'a pas pu partir : elle sera refaite.
    pub fn abandonner(&mut self, cle: Cle) {
        self.en_route.remove(&cle);
    }

    /// Range une tuile lue. `None` : illisible, elle sera redemandée plus tard, de plus en plus rarement. Rend vrai si elle a trouvé sa place, et la tuile
    /// qui l'a cédée.
    pub fn poser(
        &mut self,
        p: &Peripherique,
        cle: Cle,
        tuile: Option<&Tuile>,
        image: u64,
    ) -> (bool, Option<Cle>) {
        self.en_route.remove(&cle);
        let Some(tuile) = tuile else {
            let fois = self.refusees.get(&cle).map_or(0, |r| r.0);
            self.refusees
                .insert(cle, (fois + 1, image + (REPRISE << fois.min(5))));
            return (false, None);
        };
        self.refusees.remove(&cle);
        if self.presentes.contains_key(&cle) {
            return (false, None);
        }
        let Some((couche, partie)) = self.couche(image) else {
            return (false, None);
        };
        let mut echelle = (0.0, 1.0);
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
                // Le GPU lit des nombres de −1 à 1.
                echelle = (h.base, h.pas * f32::from(i16::MAX));
                let mut niveau = h.valeurs.clone();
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
                publiee: false,
                fondu: 0.0,
                avant: None,
                cuite: None,
                echelle,
            },
        );
        self.changee = true;
        (true, partie)
    }

    /// Fait paraître les tuiles prêtes, avance les fondus, et récrit l'index si quelque chose a changé.
    pub fn avancer(&mut self, p: &Peripherique, dt: f32, coupe: bool) {
        let attendues: HashSet<Cle> = self
            .presentes
            .iter()
            .filter(|(_, t)| !t.publiee)
            .filter_map(|(c, _)| self.dessous(*c).map(|d| d.0))
            .collect();
        for (c, t) in self
            .presentes
            .iter_mut()
            .filter(|(_, t)| t.publiee && t.fondu < 1.0)
        {
            let duree = if attendues.contains(c) {
                FONDU_PRESSE
            } else {
                FONDU
            };
            t.fondu = (t.fondu + dt / duree).min(1.0);
            self.changee = true;
        }
        let pretes: Vec<(Cle, Option<Cle>)> = self
            .presentes
            .iter()
            .filter(|(c, t)| {
                !t.publiee
                    && (t.cuite.is_some() || self.horizons.is_none())
                    && (coupe || self.peut_paraitre(**c))
            })
            .map(|(c, _)| (*c, self.dessous(*c).map(|d| d.0)))
            .collect();
        self.changee |= !pretes.is_empty() || coupe;
        for t in self.presentes.values_mut().filter(|t| t.publiee && coupe) {
            t.fondu = 1.0;
        }
        // D'ordinaire, les plus larges arrivent d'abord. En retard, une tuile change le relief lointain de celles qu'elle contient.
        let arrivees: HashSet<Cle> = pretes.iter().map(|p| p.0).collect();
        for (c, t) in self.presentes.iter_mut().filter(|(_, t)| t.publiee) {
            if std::iter::successors(c.mere(), |c| c.mere()).any(|m| arrivees.contains(&m)) {
                t.cuite = t.cuite.map(|_| A_REFAIRE);
            }
        }
        for (c, avant) in pretes {
            if let Some(t) = self.presentes.get_mut(&c) {
                t.avant = avant;
                t.publiee = true;
                t.fondu = if coupe { 1.0 } else { 0.0 };
            }
        }
        if self.changee {
            self.changee = false;
            self.revision += 1;
            p.queue
                .write_buffer(&self.index, (self.rang * OCTETS_INDEX) as u64, &self.ecrire());
        }
    }

    /// Par couche : fondu, base et pas des hauteurs, zéro. Puis les cases : colonne et ligne ; niveau (5 bits), face (3), couche
    /// (9), couche (9) et niveau (4) de la tuile d'avant, un bit si elle existe, un bit vrai pour une tuile.
    ///
    /// La carte graphique cherche la plus fine par moitiés : il lui faut une case à chaque niveau, du premier à la plus fine. Un niveau
    /// peut manquer, parce qu'aucune archive ne l'a ou qu'il n'est pas encore lu. Sa case a le dernier bit faux, et dit quelle tuile
    /// plus large lire à la place.
    fn ecrire(&self) -> Vec<u8> {
        let mut couches = vec![[0f32; 4]; PILE_MAX as usize];
        let mut cases = vec![[0u32; 2]; CASES];
        let avant = |plus_large: Option<(Cle, &Presente)>| {
            plus_large.map_or(0, |(m, t)| 1 << 30 | u32::from(m.niveau) << 26 | t.couche << 17)
        };
        let mut poser = |c: Cle, reste: u32| {
            let cle = u32::from(c.colonne) | u32::from(c.ligne) << 16;
            let bas = u32::from(c.niveau) | u32::from(c.face) << 5;
            let debut = hacher(cle, bas);
            // Une pile entière tient toujours : l'essai `une_pile_pleine_se_retrouve` le montre.
            if let Some(i) = (debut..debut + ESSAIS)
                .map(|i| i % CASES)
                .find(|&i| cases[i][1] == 0)
            {
                cases[i] = [cle, reste | bas];
            }
        };
        let premier = self.niveaux().0 as u8;
        let mut creuses = HashSet::new();
        for (c, t) in self.presentes.iter().filter(|(_, t)| t.publiee) {
            couches[t.couche as usize] = [t.fondu, t.echelle.0, t.echelle.1, 0.0];
            poser(*c, 1 << 31 | avant(self.remplacee(*c, t)) | t.couche << 8);
            creuses.extend(
                std::iter::successors(c.mere(), |c| c.mere())
                    .take_while(|m| m.niveau >= premier)
                    .filter(|m| self.presentes.get(m).is_none_or(|t| !t.publiee)),
            );
        }
        for c in creuses {
            poser(c, avant(self.dessous(c)));
        }
        let mut o = Vec::with_capacity(OCTETS_INDEX);
        o.extend(couches.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
        o.extend(cases.as_flattened().iter().flat_map(|v| v.to_le_bytes()));
        o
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
    use crate::regard::direction;
    use kerr_mesures::math::acos;
    use kerr_mesures::repere::Matrice3;
    use proptest::prelude::*;

    /// Archive dont toutes les tuiles existent, aux niveaux 3 et 4.
    fn table() -> Vec<Archive> {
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
        let t = Table::lire("x", &o[..], o.len() as u64).unwrap();
        vec![("x".into(), Arc::new(t))]
    }
    fn tuiles(vu: &CorpsVu, p: &Projection, t: &[Archive]) -> Vec<Cle> {
        let a = Altitudes::new((0.0, 1.0e4), true);
        voulues(&Regard::new(vu, p, &a).unwrap(), &a, t, false).0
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
            let v = tuiles(&vu, &p, &t);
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

    /// Une pile trop petite prend les premières : les plus larges, et toujours les mêmes pour une même vue.
    #[test]
    fn les_plus_larges_d_abord() {
        let (t, (vu, p)) = (table(), vue(4.0e5, 1000.0));
        let tout = tuiles(&vu, &p, &t);
        assert!(tout.len() > 8, "{} tuiles", tout.len());
        assert_eq!(tuiles(&vu, &p, &t), tout);
        assert!(tout.is_sorted_by_key(|c| c.niveau));
    }

    #[test]
    fn un_lieu_commence_apres_la_terre() {
        let lieux = |n: &[(u8, u8)]| lieux(n.iter().copied());
        assert_eq!(lieux(&[(7, 16), (4, 5), (8, 16)]), 7);
        assert_eq!(lieux(&[(4, 6), (7, 16)]), 7);
        // Seule, avec un lieu qui la recouvre, ou absente.
        assert_eq!(
            (lieux(&[(4, 6)]), lieux(&[(3, 6), (5, 16)]), lieux(&[])),
            (0, 0, 0)
        );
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
            let liste = tuiles(&vu, &p, &t);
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
                        contient(*c, lieu)
                    });
                    prop_assert!(present, "{lieu:?} à {distance}, point {point}");
                }
            }
        }
    }

    fn contient(c: Cle, lieu: Vec3) -> bool {
        let pas = 2.0 / f64::from(1u32 << c.niveau);
        let d = |x: f64, y: f64| {
            direction(
                c.face,
                (f64::from(c.colonne) + x) * pas - 1.0,
                (f64::from(c.ligne) + y) * pas - 1.0,
            )
        };
        let centre = d(0.5, 0.5);
        let angle = [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)]
            .map(|(x, y)| acos(centre.scalaire(d(x, y)).clamp(-1.0, 1.0)))
            .into_iter()
            .fold(0.0, f64::max);
        acos(centre.scalaire(lieu).clamp(-1.0, 1.0)) <= angle + 1e-9
    }

    /// La recherche du GPU, refaite ici, retrouve chaque tuile d'une pile pleine et n'en invente aucune.
    #[test]
    fn une_pile_pleine_se_retrouve() {
        let mut x = 1u32;
        let mut hasard = || {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            x >> 8
        };
        for _ in 0..200 {
            // Des voisines, comme en vrai : le cas le plus dur pour un hachage.
            let (niveau, l, c) = (hasard() % 14 + 3, hasard(), hasard());
            let cles: HashSet<(u32, u32)> = (0..PILE_MAX)
                .map(|i| {
                    let n = niveau - (i / 128).min(niveau - 3);
                    let place = |v: u32, d: u32| ((v >> 4) + d) % (1 << n);
                    (
                        place(c, i % 8) | place(l, i / 8 % 16) << 16,
                        n | (hasard() % 2) << 5,
                    )
                })
                .collect();
            let mut cases = vec![(0, 0); CASES];
            for &(cle, bas) in &cles {
                let d = hacher(cle, bas);
                let i = (d..d + ESSAIS).map(|i| i % CASES).find(|&i| cases[i].1 == 0);
                cases[i.expect("aucune case libre")] = (cle, bas);
            }
            let chercher = |cle, bas| {
                let d = hacher(cle, bas);
                (d..d + ESSAIS)
                    .map(|i| cases[i % CASES])
                    .take_while(|c| c.1 != 0)
                    .any(|c| c == (cle, bas))
            };
            assert!(cles.iter().all(|&(cle, bas)| chercher(cle, bas)));
            assert!(!chercher(0xffff_ffff, 3));
        }
    }
}
