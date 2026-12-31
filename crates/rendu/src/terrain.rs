//! Sol de la Terre en triangles : quelles parcelles dessiner, et avec quelle finesse.
//!
//! Chaque face du cube se découpe en quatre, encore et encore, tant que ses mailles sont trop grandes à l'image. Une
//! parcelle ne dépend que de la distance : elle glisse vers la forme du niveau plus large avant de lui céder la place, donc
//! rien ne saute (Strugar, « Continuous Distance-Dependent Level of Detail », 2009). Elle s'arrête plus tôt là où des mailles
//! plus fines ne montreraient rien : une plaine, un lac (Ulrich, « Rendering Massive Terrains using Chunked Level of Detail
//! Control », 2002). Une jupe ferme alors la fente d'une fraction de point entre deux voisines trop différentes. Le relief se
//! lit dans les tuiles, sur le GPU. Ce fichier ne connaît que l'ellipsoïde et ce que chaque niveau ajoute.

use std::collections::{HashMap, HashSet};

use kerr_contenu::tuiles::{Cle, NIVEAU_MAX};
use kerr_mesures::math::racine;
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::CorpsVu;

use crate::geometrie::Projection;
use crate::hauteurs::Hauteurs;
use crate::moteur::{Dessin, Lien, disposition, groupe, image, module, programme};
use crate::peripherique::{ErreurGpu, Peripherique};
use crate::programmes::{Executer, creer_tous};
use crate::regard::{Altitudes, Lieu, Regard, SousCamera, direction, sur_l_ellipsoide};
use crate::tables::octets;
use crate::tuiles::Fines;

/// Mailles par côté de parcelle. Même nombre dans `terrain.wgsl` et `hauteurs.wgsl`.
pub(crate) const MAILLES: u32 = 32;
/// Taille visée d'une maille à l'image [points].
const MAILLE_VUE: f64 = 4.0;
/// Portée d'un niveau, en côtés de parcelle. Plus court, deux voisines pourraient différer de deux niveaux, ou changer de forme à leur
/// bord commun. Une parcelle mesure jusqu'à 1,2 fois sa taille moyenne : à six, un cas sur mille le montrait, à sept un sur
/// soixante-quinze mille.
const RAPPORT_MIN: f64 = 7.5;
/// Relief qu'une parcelle peut ignorer, à l'image [points]. Une borne : elle additionne les plus grands écarts de chaque niveau.
/// Vallée de Chamonix, contre tout le détail : un point sur dix mille change, et un quart des triangles en moins.
const ERREUR: f64 = 1.0;
/// Ce qu'une maille ignore du sol inventé, en part de son côté : un cratère de deux mailles, creux d'un dixième.
const INVENTE: f64 = 0.12;
/// Dernier niveau de parcelle qui montre une forme de plus : des mailles de 2,6 cm sur la Lune. Plus fin, la lumière s'en charge.
const INVENTE_FIN: u8 = 22;
/// Azimuts où l'on suit l'horizon que font les parcelles proches.
const AZIMUTS: usize = 2048;
/// Niveaux trop larges pour que seize points les décrivent.
const PREMIER: u8 = 3;
/// Une parcelle a seize mailles par tuile de relief et par point : ce niveau de plus suffit à montrer chaque point.
const SOUS_LA_TUILE: u8 = 4;
/// Relief le plus bas et le plus haut de la Terre [m]. La mer Morte et l'Everest.
pub(crate) const RELIEF: (f64, f64) = (-450.0, 8_900.0);
/// Le relief se dessine quand le plus haut sommet dépasse cette taille à l'image [points].
const RELIEF_VISIBLE: f64 = 0.35;
const PLAN_PROCHE: f64 = 0.5;
const OCTETS: usize = 16 * 16;
/// Deux triangles par maille, et la jupe.
const INDICES: u32 = 6 * MAILLES * (MAILLES + 4);
/// Prises par point d'image : les crêtes se dessinent sans escalier.
pub(crate) const PRISES: u32 = 4;
pub(crate) const DISTANCE: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Parcelle {
    pub niveau: u8,
    pub face: u8,
    pub ligne: u32,
    pub colonne: u32,
    /// Ellipsoïde, depuis la caméra, dans les axes du corps [m].
    points: [Vec3; 16],
    portee: f64,
    /// Hauteurs entre lesquelles son sol se trouve [m].
    bornes: (f64, f64),
}

/// Côté d'une parcelle au milieu de sa face, là où il est le plus grand [m].
fn cote(rayon: f64, niveau: u8) -> f64 {
    2.0 * rayon / f64::from(1u32 << niveau)
}

/// Côté d'une maille ici, face à celui du milieu de sa face : il tombe à moins de la moitié vers un coin du cube. Sans cela, on y dessinerait
/// jusqu'à cinq fois trop de triangles. Le même des deux côtés d'une arête. Même calcul dans `terrain.wgsl`.
fn etroitesse(n: Vec3) -> f64 {
    let m = n.x.abs().max(n.y.abs()).max(n.z.abs());
    m * racine(m)
}

/// Sol détaillé sous les relevés. Leurs hauteurs extrêmes, connues par cases de plusieurs kilomètres, ne disent rien d'une parcelle
/// d'un mètre : on la croirait à côté de la caméra, et visible, où qu'elle soit.
pub(crate) struct Invente<'a> {
    pub sonder: &'a Sonder<'a>,
    pub memoire: &'a mut Memoire,
    /// Hauteurs que cette image peut encore calculer.
    pub reste: usize,
}
/// Hauteurs du milieu des parcelles déjà vues : d'une image à l'autre, presque toutes reviennent.
pub(crate) type Memoire = HashMap<(u8, u8, u32, u32), (f64, f64)>;
/// Hauteur exacte d'un lieu [m], tout détail compris, et celle du plus haut bloc à moins de tant de tuiles du niveau 16. `None` : inconnue.
pub(crate) type Sonder<'a> = dyn Fn(Lieu, Vec3, f64) -> Option<(f64, f64)> + 'a;
const MEMOIRE_MAX: usize = 50_000;
/// Hauteurs calculées par image, au plus : une à deux millisecondes. Au-delà, une parcelle garde les bornes de sa mère, plus larges.
const HAUTEURS_PAR_IMAGE: usize = 1200;
/// Parcelles dessinées au plus.
pub(crate) const PARCELLES_MAX: usize = 12_288;

impl Invente<'_> {
    /// Hauteurs possibles d'une parcelle de côté `c` [m] : son milieu, une pente de 45° et les blocs qui s'y trouvent.
    fn bornes(&mut self, (niveau, face, ligne, colonne): (u8, u8, u32, u32), c: f64) -> Option<(f64, f64)> {
        if self.memoire.len() > MEMOIRE_MAX {
            self.memoire.clear();
        }
        let cle = (niveau, face, ligne, colonne);
        let (h, bloc) = match self.memoire.get(&cle) {
            Some(h) => *h,
            None => {
                self.reste = self.reste.checked_sub(1)?;
                let cote = cote_en_lieux(niveau);
                let milieu = [colonne, ligne].map(|x| (f64::from(x) + 0.5) * cote);
                let l = Lieu {
                    face,
                    base: milieu.map(|x| x as i32),
                    reste: milieu.map(|x| x - x.floor()),
                };
                let st = milieu.map(|x| x / 32_768.0 - 1.0);
                let h = (self.sonder)(l, direction(face, st[0], st[1]), 0.5 * cote)?;
                self.memoire.insert(cle, h);
                h
            }
        };
        let marge = 0.71 * c + bloc;
        Some((h - marge, h + marge))
    }
}

struct Choix<'a> {
    regard: &'a Regard,
    altitudes: &'a Altitudes,
    /// Portée d'un niveau, en côtés de parcelle.
    rapport: f64,
    /// Relief ignoré admis, à un mètre de la caméra [m].
    tolere: f64,
    reference: f64,
    dernier: u8,
    invente: Option<Invente<'a>>,
    sortie: &'a mut Vec<Parcelle>,
}

impl Choix<'_> {
    /// `mere` : hauteurs possibles de la parcelle qui contient celle-ci [m].
    fn descendre(&mut self, (niveau, face, ligne, colonne): (u8, u8, u32, u32), mere: (f64, f64)) {
        let pas = 2.0 / f64::from(1u32 << niveau);
        let mut points = [Vec3::NUL; 16];
        let mut proche = f64::INFINITY;
        let mut etroit = 0.0f64;
        let c = cote(self.regard.rayons.0, niveau);
        for (k, p) in points.iter_mut().enumerate() {
            let s = (f64::from(colonne) + (k % 4) as f64 / 3.0) * pas - 1.0;
            let t = (f64::from(ligne) + (k / 4) as f64 / 3.0) * pas - 1.0;
            let n = direction(face, s, t);
            *p = sur_l_ellipsoide(self.regard.rayons, n) - self.regard.camera;
            let e = etroitesse(n);
            // Comptée en mailles d'ici.
            proche = proche.min((*p + n * self.reference).norme() / e);
            etroit = etroit.max(e);
        }
        let mut assez = false;
        let mut bornes = mere;
        if niveau >= PREMIER {
            let (cle, sous) = lieu(niveau, face, ligne, colonne);
            // Celles de la mère valent aussi ici.
            let (bas, haut) = self.altitudes.bornes(cle);
            bornes = (bas.max(mere.0), haut.min(mere.1));
            // Un niveau sur deux suffit : entre-temps, la mère sert.
            let exactes = self
                .invente
                .as_mut()
                .filter(|_| niveau % 2 == 0 && c < bornes.1 - bornes.0)
                .and_then(|i| i.bornes((niveau, face, ligne, colonne), etroit * c));
            if let Some((bas, haut)) = exactes {
                bornes = (bas.max(bornes.0), haut.min(bornes.1));
            }
            // Deux mesures en désaccord d'un rien ne font pas une parcelle vide.
            bornes.1 = bornes.1.max(bornes.0);
            let Some(distance) = self.regard.distance(&points, bornes) else {
                return;
            };
            // La corde d'une maille passe sous la sphère.
            let maille = etroit * c / f64::from(MAILLES);
            let ignore = self.altitudes.ignore(cle, sous)
                + if self.invente.is_some() {
                    INVENTE * maille
                } else {
                    0.0
                }
                + maille * maille / (4.0 * self.regard.rayons.0);
            assez = ignore < self.tolere * distance;
        }
        // Aucun lieu de la parcelle n'est à plus d'un quart de côté d'un des seize points.
        let proche = proche - 0.25 * c;
        if niveau < PREMIER || (!assez && niveau < self.dernier && proche < self.rapport * 0.5 * c) {
            for k in 0..4 {
                self.descendre((niveau + 1, face, ligne * 2 + k / 2, colonne * 2 + k % 2), bornes);
            }
            return;
        }
        // Le premier niveau n'a pas de plus large à rejoindre.
        let portee = if niveau == PREMIER {
            f64::from(f32::MAX)
        } else {
            self.rapport * c
        };
        self.sortie.push(Parcelle {
            niveau,
            face,
            ligne,
            colonne,
            points,
            portee,
            bornes,
        });
    }
}

/// Tuile du lieu d'une parcelle, et de combien de niveaux elle lit les siennes plus large que lui.
fn lieu(niveau: u8, face: u8, ligne: u32, colonne: u32) -> (Cle, u8) {
    // Plus fin que les tuiles : la dernière qui la contient.
    let k = niveau.saturating_sub(NIVEAU_MAX as u8);
    let cle = Cle {
        niveau: niveau - k,
        face,
        ligne: (ligne >> k) as u16,
        colonne: (colonne >> k) as u16,
    };
    (cle, SOUS_LA_TUILE.saturating_sub(k))
}

/// Parcelles que cette image montre. Vide si le relief ne s'y verrait pas : la sphère suffit alors.
///
/// `dernier` : niveau le plus fin des parcelles. `erreur` : relief ignoré admis [points]. Rend la hauteur du sol sous la caméra [m].
pub(crate) fn choisir(
    vu: &CorpsVu,
    p: &Projection,
    altitudes: &Altitudes,
    (dernier, erreur): (u8, f64),
    invente: Option<Invente<'_>>,
    sortie: &mut Vec<Parcelle>,
) -> f64 {
    sortie.clear();
    let Some(regard) = Regard::new(vu, p, altitudes) else {
        return 0.0;
    };
    if altitudes.partout.1 * p.focale / regard.hauteur.max(1.0) < RELIEF_VISIBLE {
        return 0.0;
    }
    let reference = altitudes.sous(SousCamera::new(regard.camera, regard.rayons).verticale);
    let mut c = Choix {
        regard: &regard,
        altitudes,
        tolere: erreur / p.focale,
        rapport: (p.focale / (f64::from(MAILLES) * MAILLE_VUE)).max(RAPPORT_MIN),
        reference,
        dernier,
        invente,
        sortie,
    };
    for face in 0..6 {
        c.descendre((0, face, 0, 0), altitudes.partout);
    }
    cacher(&regard, sortie);
    reference
}

/// Lieux que l'image montre, d'après ses parcelles.
pub(crate) struct Visibles {
    parcelles: HashSet<(u8, u8, u32, u32)>,
    /// Tout ce qui contient une parcelle, elle comprise.
    dessus: HashSet<(u8, u8, u32, u32)>,
}
impl Visibles {
    /// Vrai si l'image montre un bout de cette tuile.
    pub fn contient(&self, c: Cle) -> bool {
        let cle = |c: Cle| (c.niveau, c.face, c.ligne.into(), c.colonne.into());
        self.dessus.contains(&cle(c))
            || std::iter::successors(c.mere(), |c| c.mere()).any(|m| self.parcelles.contains(&cle(m)))
    }
}

/// `None` : le relief ne se verrait pas, rien n'en cache un autre.
pub(crate) fn visibles(vu: &CorpsVu, p: &Projection, altitudes: &Altitudes, dernier: u8) -> Option<Visibles> {
    let mut parcelles = Vec::new();
    choisir(
        vu,
        p,
        altitudes,
        (sous_les_tuiles(dernier), ERREUR),
        None,
        &mut parcelles,
    );
    if parcelles.is_empty() {
        return None;
    }
    let mut v = Visibles {
        parcelles: HashSet::with_capacity(parcelles.len()),
        dessus: HashSet::with_capacity(2 * parcelles.len()),
    };
    for q in &parcelles {
        let mut c = (q.niveau, q.face, q.ligne, q.colonne);
        v.parcelles.insert(c);
        while v.dessus.insert(c) && c.0 > 0 {
            c = (c.0 - 1, c.1, c.2 / 2, c.3 / 2);
        }
    }
    Some(v)
}

/// Niveau de parcelle qui montre chaque point de ces tuiles.
fn sous_les_tuiles(dernier: u8) -> u8 {
    (dernier + SOUS_LA_TUILE).min(24)
}

/// Les mêmes, jamais plus de `max`. Trop nombreuses, elles perdent leur niveau le plus fin, puis le suivant : une image un peu moins détaillée
/// vaut mieux qu'une image refusée. Une vue ordinaire en demande dix fois moins ; la première, dont aucune hauteur n'est encore connue,
/// parfois plus.
fn choisir_au_plus(
    max: usize,
    (vu, p): (&CorpsVu, &Projection),
    altitudes: &Altitudes,
    tuiles: u8,
    mut invente: Option<(&Sonder<'_>, &mut Memoire)>,
    sortie: &mut Vec<Parcelle>,
) -> f64 {
    let mut dernier = if invente.is_some() {
        INVENTE_FIN
    } else {
        sous_les_tuiles(tuiles)
    };
    loop {
        let invente = invente.as_mut().map(|(sonder, memoire)| Invente {
            sonder: *sonder,
            memoire,
            reste: HAUTEURS_PAR_IMAGE,
        });
        let reference = choisir(vu, p, altitudes, (dernier, ERREUR), invente, sortie);
        if sortie.len() <= max || dernier <= PREMIER {
            sortie.truncate(max);
            return reference;
        }
        dernier -= 1;
    }
}

/// Retire les parcelles qu'un sol plus proche cache à coup sûr : leur plus haut point possible est sous l'horizon que font les
/// plus bas points possibles des autres.
fn cacher(regard: &Regard, parcelles: &mut Vec<Parcelle>) {
    let haut = SousCamera::new(regard.camera, regard.rayons).verticale;
    let Some(est) = Vec3::new(-haut.y, haut.x, 0.0).unitaire() else {
        return;
    };
    let nord = haut.vectoriel(est);
    // Un azimut sans trigonométrie, de 0 à 4 : il croît comme l'angle.
    let azimut = |v: Vec3| {
        let (x, y) = (v.scalaire(est), v.scalaire(nord));
        let k = y / (x.abs() + y.abs()).max(1e-9);
        if x >= 0.0 { 1.0 + k } else { 3.0 - k }
    };
    let pente = |v: Vec3| {
        let h = v.scalaire(haut);
        h / racine((v.scalaire(v) - h * h).max(1e-6))
    };
    // Une parcelle n'en cache une autre que si elle finit avant que l'autre commence : d'un côté celles qu'on cherche à retirer,
    // par leur début, de l'autre l'horizon qu'elles font, par leur fin. Distances à plat, le long du sol.
    let a_plat = |v: Vec3| {
        let h = v.scalaire(haut);
        racine((v.scalaire(v) - h * h).max(0.0))
    };
    let mut debuts = Vec::with_capacity(parcelles.len());
    let mut fins = Vec::with_capacity(parcelles.len());
    for (i, q) in parcelles.iter().enumerate() {
        let c = cote(regard.rayons.0, q.niveau);
        let (proche, loin) = q
            .points
            .iter()
            .map(|p| a_plat(*p))
            .fold((f64::MAX, 0.0f64), |(a, b), d| (a.min(d), b.max(d)));
        // Trop près, ses seize points ne disent plus toute son étendue.
        if proche < 2.0 * c {
            continue;
        }
        let (bas, sommet) = q.bornes;
        let (mut a0, mut a1, mut sur, mut possible) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for p in &q.points {
            let n = Vec3::new(
                (p.x + regard.camera.x) / (regard.rayons.0 * regard.rayons.0),
                (p.y + regard.camera.y) / (regard.rayons.0 * regard.rayons.0),
                (p.z + regard.camera.z) / (regard.rayons.1 * regard.rayons.1),
            )
            .unitaire()
            .unwrap_or(haut);
            let pied = *p + n * bas;
            let a = azimut(pied);
            (a0, a1) = (a0.min(a), a1.max(a));
            sur = sur.min(pente(pied));
            possible = possible.max(pente(*p + n * sommet));
        }
        // À cheval sur l'azimut zéro : gardée, et elle ne cache rien.
        if a1 - a0 > 2.0 {
            continue;
        }
        let place = |a: f64| a * 0.25 * AZIMUTS as f64;
        // Entre deux des seize points, la pente monte d'un centième au plus.
        let possible = possible + 0.01 * possible.abs() + 1e-6;
        let touches = place(a0).floor() as usize..=(place(a1).floor() as usize).min(AZIMUTS - 1);
        let entiers = place(a0).ceil() as usize..(place(a1).floor() as usize).min(AZIMUTS);
        // Aucun lieu de la parcelle n'est à plus d'un quart de côté d'un des seize points.
        debuts.push((proche - 0.25 * c, i, touches, possible));
        if entiers.start < entiers.end {
            fins.push((loin + 0.25 * c, entiers, sur));
        }
    }
    debuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    fins.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut horizon = vec![f64::MIN; AZIMUTS];
    let mut cachees = vec![false; parcelles.len()];
    let mut posees = fins.into_iter().peekable();
    for (debut, i, touches, possible) in debuts {
        while let Some((_, entiers, sur)) = posees.next_if(|f| f.0 <= debut) {
            for h in &mut horizon[entiers] {
                *h = h.max(sur);
            }
        }
        cachees[i] = horizon[touches].iter().all(|h| *h > possible);
    }
    let mut k = cachees.into_iter();
    parcelles.retain(|_| !k.next().unwrap_or(false));
}

pub(crate) const REGOLITHE: &str = include_str!("shaders/regolithe.wgsl");

/// Programme et mémoire du maillage, communs à toutes les scènes.
pub(crate) struct Terrain {
    maillage: wgpu::RenderPipeline,
    d_vue: wgpu::BindGroupLayout,
    vue: wgpu::Buffer,
    indices: wgpu::Buffer,
    liste: wgpu::Buffer,
    groupe: wgpu::BindGroup,
    parcelles: Vec<Parcelle>,
    hauteurs: Hauteurs,
    /// Place de chaque parcelle dans `hauteurs`.
    rangs: Vec<u32>,
    memoire: (Option<Cle>, Memoire),
    /// Horizons vers le Soleil, une tuile à la fois : au loin sur une grille large, puis de près. Avec la part de ciel quand la
    /// tuile arrive.
    chercher: wgpu::RenderPipeline,
    chercher_tout: wgpu::RenderPipeline,
    cuire_ciel: wgpu::RenderPipeline,
    cuire: wgpu::RenderPipeline,
    cuire_tout: wgpu::RenderPipeline,
    /// Un niveau de réduction d'après le précédent.
    reduire: wgpu::RenderPipeline,
    d_reduire: wgpu::BindGroupLayout,
    /// Vers le Soleil, puis vers le ciel en deux images de quatre directions.
    loin: [wgpu::TextureView; 3],
    ciel: wgpu::TextureView,
    cuissons: wgpu::Buffer,
    g_cuissons: wgpu::BindGroup,
    g_ciel: wgpu::BindGroup,
    g_fin: wgpu::BindGroup,
}

/// Une tuile dont l'horizon est à refaire : sa place, et ses niveaux de réduction où écrire.
pub(crate) struct Cuisson {
    pub cle: Cle,
    pub couche: u32,
    /// Sa part de ciel aussi.
    pub tout: bool,
    pub vues: Vec<wgpu::TextureView>,
}
/// Horizons cuits en un envoi, au plus.
const CUISSONS_MAX: usize = 256;
/// Côté de la grille large où se cherche l'horizon lointain : un point sur quatre. Le même que `LARGE` dans `horizon.wgsl`.
const LARGE: u32 = 132;
const LOIN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Ce que le maillage lit d'un corps : ses réglages, sa carte et ses tuiles de relief.
pub(crate) fn disposition_corps(p: &Peripherique) -> wgpu::BindGroupLayout {
    use Lien::{Cube, Filtre, Image, Pile, Stockage, Uniforme, Volume};
    disposition(
        p,
        "terrain",
        wgpu::ShaderStages::VERTEX_FRAGMENT | wgpu::ShaderStages::COMPUTE,
        &[
            Uniforme, Filtre, Image, Stockage, Pile, Cube, Filtre, Volume, Filtre, Pile,
        ],
    )
}

/// Côté d'une tuile de ce niveau, en tuiles du niveau 16.
pub(crate) fn cote_en_lieux(niveau: u8) -> f64 {
    65_536.0 / f64::from(1u32 << niveau)
}
/// Part du coin d'une parcelle plus fine que le niveau 16.
pub(crate) fn reste(rang: u32, niveau: u8) -> f64 {
    f64::from(rang) * cote_en_lieux(niveau) % 1.0
}

fn tampon(p: &Peripherique, nombre: usize) -> wgpu::Buffer {
    p.tampon(&vec![0; nombre * OCTETS], wgpu::BufferUsages::STORAGE)
}

impl Terrain {
    pub fn new(
        p: &Peripherique,
        d_corps: &wgpu::BindGroupLayout,
        commun: &[&str],
        executer: Executer<'_>,
    ) -> Result<Self, ErreurGpu> {
        let d_vue = disposition(
            p,
            "vue du terrain",
            wgpu::ShaderStages::VERTEX,
            &[Lien::Uniforme, Lien::Stockage, Lien::Stockage],
        );
        let commun = [&commun.concat(), include_str!("shaders/terrain_liens.wgsl")].concat();
        let m = module(p, "terrain", &[&commun, include_str!("shaders/terrain.wgsl")]);
        let layout = p.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&d_vue), Some(d_corps)],
            immediate_size: 0,
        });
        let maillage = p.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &m,
                entry_point: Some("poser"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                // Profondeur inversée : la précision suit la distance.
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: PRISES,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &m,
                entry_point: Some("distance_au_sol"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(DISTANCE.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let m_horizon = module(p, "horizon", &[&commun, include_str!("shaders/horizon.wgsl")]);
        let d_cuissons = disposition(p, "cuissons", wgpu::ShaderStages::FRAGMENT, &[Lien::Stockage]);
        // Chaque temps lit ce que les précédents ont dessiné.
        let d_ciel = disposition(
            p,
            "part de ciel",
            wgpu::ShaderStages::FRAGMENT,
            &[Lien::Stockage, Lien::Image, Lien::Image, Lien::Image],
        );
        let d_fin = disposition(
            p,
            "horizon fin",
            wgpu::ShaderStages::FRAGMENT,
            &[Lien::Stockage, Lien::Image, Lien::Image],
        );
        let d_reduire = disposition(p, "horizon réduit", wgpu::ShaderStages::FRAGMENT, &[Lien::Image]);
        let dessiner = |points, dispositions, format, cibles, masque| Dessin {
            module: &m_horizon,
            sommets: "couvrir_tuile",
            points,
            dispositions,
            format,
            melange: None,
            bande: false,
            cibles,
            masque,
            constantes: &[],
        };
        let cuire = |points, lit, format, cibles, masque| {
            dessiner(points, vec![lit, d_corps], format, cibles, masque)
        };
        let (tout, rouge) = (wgpu::ColorWrites::ALL, wgpu::ColorWrites::RED);
        let demandes = [
            cuire("chercher_loin", &d_cuissons, LOIN, 1, tout),
            cuire("chercher_loin_tout", &d_cuissons, LOIN, 3, tout),
            cuire("cuire_ciel", &d_ciel, LOIN, 1, rouge),
            cuire("cuire", &d_fin, crate::tuiles::HORIZON, 1, rouge),
            cuire("cuire_tout", &d_fin, crate::tuiles::HORIZON, 1, tout),
            dessiner("reduire", vec![&d_reduire], crate::tuiles::HORIZON, 1, tout),
        ];
        let faits = creer_tous(p, executer, &demandes, |d| programme(p, d))?;
        let fait = |i: usize| faits[i].clone();
        let cuissons = p.tampon(&[0; 32 * CUISSONS_MAX], wgpu::BufferUsages::STORAGE);
        let etape = |cote| {
            p.device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("horizon en cours"),
                    size: wgpu::Extent3d {
                        width: cote,
                        height: cote,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: LOIN,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let loin = [LARGE; 3].map(etape);
        let ciel = etape(2 * LARGE);
        let c = MAILLES + 1;
        let indices: Vec<u8> = (0..MAILLES * MAILLES)
            .flat_map(|i| {
                let a = i / MAILLES * c + i % MAILLES;
                [a, a + 1, a + c, a + 1, a + c + 1, a + c]
            })
            // La jupe : chaque point du bord, et le même plus bas, rangé après les autres.
            .chain((0..4 * MAILLES).flat_map(|i| {
                let (bord, k) = (i / MAILLES, i % MAILLES);
                let point = |k: u32| match bord {
                    0 => k,
                    1 => MAILLES * c + k,
                    2 => k * c,
                    _ => k * c + MAILLES,
                };
                let (a, b) = (point(k), point(k + 1));
                [a, b, a + c * c, b, b + c * c, a + c * c]
            }))
            .flat_map(|i| (i as u16).to_le_bytes())
            .collect();
        let vue = p.tampon(&[0; 64], wgpu::BufferUsages::UNIFORM);
        let liste = tampon(p, 512);
        let hauteurs = Hauteurs::new(p, d_corps, &[&commun, REGOLITHE]);
        Ok(Self {
            groupe: groupe(
                p,
                &d_vue,
                &[
                    vue.as_entire_binding(),
                    liste.as_entire_binding(),
                    hauteurs.tampon.as_entire_binding(),
                ],
            ),
            hauteurs,
            rangs: Vec::new(),
            maillage,
            d_vue,
            vue,
            indices: p.tampon(&indices, wgpu::BufferUsages::INDEX),
            liste,
            parcelles: Vec::new(),
            memoire: (None, Memoire::new()),
            g_cuissons: groupe(p, &d_cuissons, &[cuissons.as_entire_binding()]),
            g_fin: groupe(
                p,
                &d_fin,
                &[cuissons.as_entire_binding(), image(&loin[0]), image(&ciel)],
            ),
            g_ciel: groupe(
                p,
                &d_ciel,
                &[
                    cuissons.as_entire_binding(),
                    image(&loin[0]),
                    image(&loin[1]),
                    image(&loin[2]),
                ],
            ),
            ciel,
            loin,
            cuissons,
            chercher: fait(0),
            chercher_tout: fait(1),
            cuire_ciel: fait(2),
            cuire: fait(3),
            cuire_tout: fait(4),
            reduire: fait(5),
            d_reduire,
        })
    }

    /// Refait l'horizon de ces tuiles, à tous leurs niveaux de réduction.
    pub fn cuire(
        &self,
        p: &Peripherique,
        corps: &wgpu::BindGroup,
        tuiles: &[Cuisson],
        mut marque: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        for lot in tuiles.chunks(CUISSONS_MAX) {
            let places: Vec<f64> = lot
                .iter()
                .flat_map(|t| {
                    let pas = 2.0 / f64::from(1u32 << t.cle.niveau);
                    [
                        t.cle.face.into(),
                        f64::from(t.cle.colonne) * pas - 1.0,
                        f64::from(t.cle.ligne) * pas - 1.0,
                        pas,
                        f64::from(t.cle.colonne) * cote_en_lieux(t.cle.niveau),
                        f64::from(t.cle.ligne) * cote_en_lieux(t.cle.niveau),
                        cote_en_lieux(t.cle.niveau),
                        t.couche.into(),
                    ]
                })
                .collect();
            p.queue.write_buffer(&self.cuissons, 0, &octets(&places));
            let mut e = p
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            for (k, t) in (0u32..).zip(lot) {
                // Les mêmes images de travail servent à toutes les tuiles, l'une après l'autre.
                let mut passes: Vec<(Vec<&wgpu::TextureView>, _, _)> = Vec::new();
                if t.tout {
                    passes.push((self.loin.iter().collect(), &self.g_cuissons, &self.chercher_tout));
                    passes.push((vec![&self.ciel], &self.g_ciel, &self.cuire_ciel));
                } else {
                    passes.push((vec![&self.loin[0]], &self.g_cuissons, &self.chercher));
                }
                let fin = if t.tout { &self.cuire_tout } else { &self.cuire };
                passes.extend(t.vues.first().map(|v| (vec![v], &self.g_fin, fin)));
                let plus_fins: Vec<_> = t
                    .vues
                    .iter()
                    .map(|v| groupe(p, &self.d_reduire, &[image(v)]))
                    .collect();
                passes.extend(
                    t.vues
                        .iter()
                        .skip(1)
                        .zip(&plus_fins)
                        .map(|(v, g)| (vec![v], g, &self.reduire)),
                );
                for (vues, groupe, programme) in passes {
                    let cibles: Vec<_> = vues
                        .into_iter()
                        .map(|view| {
                            Some(wgpu::RenderPassColorAttachment {
                                view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: if t.tout {
                                        wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                                    } else {
                                        wgpu::LoadOp::Load
                                    },
                                    store: wgpu::StoreOp::Store,
                                },
                            })
                        })
                        .collect();
                    let mut r = e.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("horizon"),
                        color_attachments: &cibles,
                        timestamp_writes: marque.take(),
                        ..Default::default()
                    });
                    r.set_pipeline(programme);
                    r.set_bind_group(0, groupe, &[]);
                    r.set_bind_group(1, corps, &[]);
                    r.draw(0..3, k..k + 1);
                }
            }
            p.queue.submit([e.finish()]);
        }
    }

    /// Choisit les parcelles de cette image et les envoie. Rend leur nombre.
    pub fn preparer(
        &mut self,
        p: &Peripherique,
        (vu, proj): (&CorpsVu, &Projection),
        altitudes: &Altitudes,
        dernier: u8,
        invente: Option<&Sonder<'_>>,
        (corps, fines): (u64, Option<&Fines>),
    ) -> usize {
        let sujet = (corps, invente.is_some());
        // Une autre tuile sous la caméra change toutes les hauteurs.
        let tuile = altitudes.tuile_entiere();
        if self.memoire.0 != tuile {
            self.memoire = (tuile, Memoire::new());
        }
        let reference = choisir_au_plus(
            PARCELLES_MAX,
            (vu, proj),
            altitudes,
            dernier,
            invente.map(|sonder| (sonder, &mut self.memoire.1)),
            &mut self.parcelles,
        );
        let n = self.parcelles.len();
        if n == 0 {
            return 0;
        }
        let mut change = self
            .hauteurs
            .preparer(p, &self.parcelles, fines, sujet, &mut self.rangs);
        if n * OCTETS > self.liste.size() as usize {
            self.liste = tampon(p, n.next_power_of_two());
            change = true;
        }
        if change {
            self.groupe = groupe(
                p,
                &self.d_vue,
                &[
                    self.vue.as_entire_binding(),
                    self.liste.as_entire_binding(),
                    self.hauteurs.tampon.as_entire_binding(),
                ],
            );
        }
        let v = |v: Vec3, w: f64| [v.x, v.y, v.z, w];
        let [droite, haut, arriere] = proj.axes.0.map(|a| vu.axes.appliquer(a));
        let vue = [
            v(droite, 2.0 * proj.focale / proj.largeur),
            v(haut, 2.0 * proj.focale / proj.hauteur),
            v(-arriere, PLAN_PROCHE),
            [reference, 0.0, 0.0, 0.0],
        ];
        p.queue.write_buffer(&self.vue, 0, &octets(vue.as_flattened()));
        let mut o = Vec::with_capacity(n * 64);
        for (q, rang) in self.parcelles.iter().zip(&self.rangs) {
            let pas = 2.0 / f64::from(1u32 << q.niveau);
            let w = [
                q.face.into(),
                f64::from(q.colonne) * pas - 1.0,
                f64::from(q.ligne) * pas - 1.0,
                pas,
                core::f64::consts::FRAC_PI_2 / f64::from(MAILLES << q.niveau),
                q.portee,
                (*rang).into(),
            ];
            for (k, &x) in q.points.iter().enumerate() {
                o.extend(v(x, w.get(k).copied().unwrap_or(0.0)));
            }
        }
        p.queue.write_buffer(&self.liste, 0, &octets(&o));
        n
    }

    /// Mémoire graphique des hauteurs gardées.
    pub fn octets(&self) -> u64 {
        self.hauteurs.octets()
    }

    /// Des hauteurs restent à calculer avant de dessiner.
    pub fn a_calculer(&self) -> bool {
        self.hauteurs.a_faire()
    }
    pub fn calculer(
        &self,
        e: &mut wgpu::CommandEncoder,
        corps: &wgpu::BindGroup,
        marque: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        self.hauteurs.calculer(e, corps, marque);
    }

    pub fn dessiner(&self, r: &mut wgpu::RenderPass<'_>, corps: &wgpu::BindGroup) {
        r.set_pipeline(&self.maillage);
        r.set_bind_group(0, &self.groupe, &[]);
        r.set_bind_group(1, corps, &[]);
        r.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        r.draw_indexed(0..INDICES, 0, 0..self.parcelles.len() as u32);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_mesures::repere::Matrice3;
    use proptest::prelude::*;

    const WGS84: (f64, f64) = (6_378_137.0, 6_356_752.314_245);

    /// Caméra au-dessus d'un lieu, regard penché de `penche` depuis la verticale.
    fn vue(lon: f64, lat: f64, h: f64, penche: f64, focale: f64) -> (CorpsVu, Projection) {
        use kerr_mesures::math::{cos, sin};
        let n = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
        let camera = sur_l_ellipsoide(WGS84, n) + n * h;
        let est = Vec3::new(-sin(lon), cos(lon), 0.0);
        let nord = n.vectoriel(est);
        let avant = nord * sin(penche) - n * cos(penche);
        let vu = CorpsVu {
            vers: -camera,
            axes: Matrice3::IDENTITE,
            rayons: WGS84,
            voisins: Vec::new(),
        };
        let p = Projection {
            largeur: 1920.0,
            hauteur: 1080.0,
            focale,
            axes: Matrice3([est, est.vectoriel(avant) * -1.0, -avant]),
        };
        (vu, p)
    }
    /// Sur un sol connu : sans hauteurs, tout ce qui est proche pourrait être un sommet.
    fn parcelles(vu: &CorpsVu, p: &Projection, dernier: u8) -> Vec<Parcelle> {
        use kerr_contenu::tuiles::{GRAND, Hauteurs};
        let mut a = Altitudes::new(RELIEF, true);
        let mut plat = Hauteurs::new(vec![0; GRAND * GRAND], 0.0, 1.0);
        plat.resume.details = plat.resume.details.map(|d| vec![f32::MAX / 8.0; d.len()]);
        for face in 0..6 {
            let c = Cle {
                niveau: 0,
                face,
                ligne: 0,
                colonne: 0,
            };
            a.noter(c, &plat);
        }
        let mut v = Vec::new();
        // Sans tolérance : aucune ne s'arrête avant sa distance.
        choisir(vu, p, &a, (sous_les_tuiles(dernier), 0.0), None, &mut v);
        v
    }
    /// Poids de Lagrange, comme `poids` dans `terrain.wgsl`, en simple précision.
    fn poids(x: f32) -> [f32; 4] {
        let (a, b, c) = (x - 1.0 / 3.0, x - 2.0 / 3.0, x - 1.0);
        [
            -4.5 * a * b * c,
            13.5 * x * b * c,
            -13.5 * x * a * c,
            4.5 * x * a * b,
        ]
    }
    fn surface(q: &Parcelle, u: f32, v: f32) -> [f32; 3] {
        let (x, y) = (poids(u), poids(v));
        let mut o = [0f32; 3];
        for (k, p) in q.points.iter().enumerate() {
            let w = x[k % 4] * y[k / 4];
            for (o, p) in o.iter_mut().zip([p.x, p.y, p.z]) {
                *o += p as f32 * w;
            }
        }
        o
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 60, failure_persistence: None, ..ProptestConfig::default() })]

        /// La surface refaite par le GPU depuis seize points reste sous un dixième de point d'image de la vraie, de
        /// l'orbite à deux mètres du sol.
        #[test]
        fn seize_points_suffisent(
            lon in -3.1f64..3.1, lat in -1.5f64..1.5, h in 0.3f64..6.5, penche in 0.0f64..1.5,
            lieux in prop::collection::vec((0.0f32..1.0, 0.0f32..1.0), 6),
        ) {
            let h = kerr_mesures::math::exp(h * std::f64::consts::LN_10);
            let (vu, p) = vue(lon, lat, h, penche, 1304.0);
            let liste = parcelles(&vu, &p, 15);
            // Au-delà du bord de la Terre, il n'y a rien à montrer.
            let devant = kerr_mesures::math::sin(penche) < WGS84.1 / (WGS84.0 + h);
            prop_assert!((!devant || !liste.is_empty()) && liste.len() < 3000, "{} parcelles", liste.len());
            for q in liste.iter().step_by(liste.len() / 40 + 1) {
                let pas = 2.0 / f64::from(1u32 << q.niveau);
                for &(u, v) in &lieux {
                    let n = direction(
                        q.face,
                        (f64::from(q.colonne) + f64::from(u)) * pas - 1.0,
                        (f64::from(q.ligne) + f64::from(v)) * pas - 1.0,
                    );
                    let vrai = sur_l_ellipsoide(WGS84, n) + vu.vers;
                    let [x, y, z] = surface(q, u, v).map(f64::from);
                    let ecart = (Vec3::new(x, y, z) - vrai).norme() / vrai.norme() * p.focale;
                    prop_assert!(ecart < 0.1, "{ecart} point, niveau {}", q.niveau);
                }
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 1000, failure_persistence: None, ..ProptestConfig::default() })]

        /// Deux parcelles qui se touchent diffèrent d'un niveau au plus, et la plus fine a fini de prendre la forme de l'autre
        /// au bord : sans cela, une fente s'ouvrirait.
        #[test]
        fn pas_de_fente_entre_niveaux(
            lon in -3.1f64..3.1, lat in -1.5f64..1.5, h in 1.0f64..6.0, penche in 0.0f64..1.5, focale in 300.0f64..3000.0,
        ) {
            let h = kerr_mesures::math::exp(h * std::f64::consts::LN_10);
            let (vu, p) = vue(lon, lat, h, penche, focale);
            let liste = parcelles(&vu, &p, 12);
            let par_place: std::collections::HashMap<_, _> =
                liste.iter().map(|q| ((q.niveau, q.face, q.ligne, q.colonne), q)).collect();
            for q in &liste {
                // Milieu de chaque côté, juste de l'autre côté : quelle parcelle plus large s'y trouve ?
                for (dl, dc, u, v) in [(-1, 0, 0.5, 0.0), (1, 0, 0.5, 1.0), (0, -1, 0.0, 0.5), (0, 1, 1.0, 0.5)] {
                    let (l, c) = (i64::from(q.ligne) + dl, i64::from(q.colonne) + dc);
                    let cote = 1i64 << q.niveau;
                    if !(0..cote).contains(&l) || !(0..cote).contains(&c) { continue }
                    let large = (1..=q.niveau).find_map(|k| {
                        par_place.get(&(q.niveau - k, q.face, (l >> k) as u32, (c >> k) as u32)).map(|w| (k, *w))
                    });
                    let Some((k, w)) = large else { continue };
                    prop_assert!(k == 1, "{k} niveaux d'écart");
                    for bout in [0.0, 0.5, 1.0] {
                        let (u, v) = if dl == 0 { (u, bout) } else { (bout, v) };
                        let [x, y, z] = surface(q, u, v);
                        let d = f64::from((x * x + y * y + z * z).sqrt());
                        let place = |rang: u32, x: f32| (f64::from(rang) + f64::from(x)) * 2.0 / f64::from(1u32 << q.niveau) - 1.0;
                        let d = d / etroitesse(direction(q.face, place(q.colonne, u), place(q.ligne, v)));
                        prop_assert!(d >= 0.999 * q.portee, "bord à {d} m pour une portée de {}", q.portee);
                        // Celle d'en face n'a pas commencé à changer de forme à son tour.
                        prop_assert!(d <= 0.8 * w.portee, "bord à {d} m, la voisine change dès {}", 0.8 * w.portee);
                    }
                }
            }
        }
    }

    /// Au pire, rien n'est encore connu du sol et l'image est immense : le nombre de parcelles reste sous ce que la mémoire tient. Avant ce plafond,
    /// une fenêtre de 3 024 points de large faisait refuser l'image debout sur la Lune.
    #[test]
    fn jamais_trop_de_parcelles() {
        let (vu, mut p) = vue(0.3, 0.7, 1.7, 1.4, 12_000.0);
        (p.largeur, p.hauteur) = (7680.0, 4320.0);
        let altitudes = Altitudes::new((-2.0, 0.5), false);
        // Un bloc possible partout, à une hauteur connue.
        let sonder = |_: Lieu, _: Vec3, _: f64| Some((0.0, 1.7));
        let (mut toutes, mut gardees, mut memoire) = (Vec::new(), Vec::new(), Memoire::new());
        let invente = Invente {
            sonder: &sonder,
            memoire: &mut memoire,
            reste: HAUTEURS_PAR_IMAGE,
        };
        choisir(
            &vu,
            &p,
            &altitudes,
            (INVENTE_FIN, ERREUR),
            Some(invente),
            &mut toutes,
        );
        assert!(
            toutes.len() > PARCELLES_MAX,
            "{} : rien n'est éprouvé",
            toutes.len()
        );
        let mut memoire = Memoire::new();
        choisir_au_plus(
            PARCELLES_MAX,
            (&vu, &p),
            &altitudes,
            8,
            Some((&sonder, &mut memoire)),
            &mut gardees,
        );
        assert!(
            (1000..PARCELLES_MAX).contains(&gardees.len()),
            "{}",
            gardees.len()
        );
    }

    /// Au bord de la mer Morte, la caméra est 420 m sous l'ellipsoïde : le sol se dessine quand même, jusqu'aux montagnes.
    #[test]
    fn sous_le_niveau_de_la_mer() {
        let (vu, p) = vue(0.619, 0.551, -418.0, 1.4, 900.0);
        let mut sortie = Vec::new();
        choisir(
            &vu,
            &p,
            &Altitudes::new(RELIEF, true),
            (sous_les_tuiles(8), ERREUR),
            None,
            &mut sortie,
        );
        let loin = sortie.iter().map(|q| q.points[0].norme()).fold(0.0, f64::max);
        assert!(
            sortie.len() > 100 && loin > 50_000.0,
            "{} parcelles, {loin} m",
            sortie.len()
        );
    }

    /// Des montagnes tirées au hasard : toute parcelle retirée est bien cachée. De son plus haut point possible à la caméra, le
    /// rayon passe sous le plus bas sol possible.
    #[test]
    fn seul_le_cache_est_retire() {
        use kerr_contenu::tuiles::{COTE, GRAND, Hauteurs, MARGE};
        use kerr_mesures::math::{cos, sin};
        let lon: f64 = 0.12;
        let (lat, mut retirees, mut ecartees): (f64, usize, usize) = (0.8, 0, 0);
        for essai in 0..48u32 {
            let graine = essai % 6;
            let n0 = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
            let mut a = Altitudes::new(RELIEF, true);
            // Des chaînes sur des tuiles de 78 km, partout où l'on regarde.
            let bosse = |cle: Cle, x: usize, y: usize| {
                let k = f64::from(cle.colonne) + x as f64 / COTE as f64;
                let l = f64::from(cle.ligne) + y as f64 / COTE as f64;
                let phase = f64::from(graine);
                if essai >= 24 {
                    // Des plateaux de dix kilomètres, à pic : le plus haut commence souvent devant le plus bas, et finit derrière.
                    let (i, j) = ((k * 4.0) as u32, (l * 4.0) as u32);
                    let tirage = (i.wrapping_mul(0x9E37_79B1) ^ j.wrapping_mul(0x85EB_CA77) ^ graine)
                        .wrapping_mul(0xC2B2_AE3D);
                    return (tirage >> 20) as i16;
                }
                (1400.0 * (sin(k * 23.0 + phase) + sin(l * 31.0 + 2.0 * phase)) + 1500.0) as i16
            };
            for cle in autour(n0, 8, 2) {
                let v = (0..GRAND * GRAND)
                    .map(|i| {
                        bosse(
                            cle,
                            (i % GRAND).max(MARGE) - MARGE,
                            (i / GRAND).max(MARGE) - MARGE,
                        )
                    })
                    .collect();
                a.noter(cle, &Hauteurs::new(v, 0.0, 1.0));
            }
            // Du ras du sol au survol, regard plus ou moins haut : un versant tout proche ne cache pas ce qui est devant lui.
            let h = a.sous(n0) + [2.0, 30.0, 300.0, 3_000.0][(essai / 6 % 4) as usize];
            let (vu, p) = vue(lon, lat, h, if essai < 24 { 1.5 } else { 1.1 }, 900.0);
            let regard = Regard::new(&vu, &p, &a).unwrap();
            let mut gardees = Vec::new();
            choisir(&vu, &p, &a, (sous_les_tuiles(8), ERREUR), None, &mut gardees);
            let mut toutes = Vec::new();
            let mut c = Choix {
                regard: &regard,
                altitudes: &a,
                rapport: (p.focale / (f64::from(MAILLES) * MAILLE_VUE)).max(RAPPORT_MIN),
                tolere: ERREUR / p.focale,
                reference: a.sous(SousCamera::new(regard.camera, regard.rayons).verticale),
                dernier: 12,
                invente: None,
                sortie: &mut toutes,
            };
            for face in 0..6 {
                c.descendre((0, face, 0, 0), a.partout);
            }
            // Les tuiles suivent : aucune parcelle montrée n'y perd la sienne, ni celles qui la contiennent.
            let v = visibles(&vu, &p, &a, 8).unwrap();
            for q in &gardees {
                let c = lieu(q.niveau, q.face, q.ligne, q.colonne).0;
                assert!(
                    std::iter::successors(Some(c), |c| c.mere()).all(|m| v.contient(m)),
                    "{q:?}"
                );
            }
            ecartees += autour(n0, 8, 2).iter().filter(|c| !v.contient(**c)).count();
            for q in toutes.iter().filter(|q| !gardees.contains(q)) {
                retirees += 1;
                let sommet = a.bornes(lieu(q.niveau, q.face, q.ligne, q.colonne).0).1;
                for x in &q.points {
                    let n = (*x + regard.camera).unitaire().unwrap();
                    let v = *x + n * sommet;
                    let cache = (1..4000).any(|k| {
                        let ici = v * (f64::from(k) / 4000.0) + regard.camera;
                        let e = 1.0
                            / racine(
                                (ici.x * ici.x + ici.y * ici.y) / (WGS84.0 * WGS84.0)
                                    + ici.z * ici.z / (WGS84.1 * WGS84.1),
                            );
                        let altitude = ici.norme() * (1.0 - e);
                        let m = Vec3::new(ici.x, ici.y, ici.z * WGS84.0 * WGS84.0 / (WGS84.1 * WGS84.1))
                            .unitaire()
                            .unwrap();
                        altitude < a.bornes(tuile_de(m, 12)).0
                    });
                    assert!(
                        cache,
                        "graine {graine} : une parcelle visible retirée, niveau {}",
                        q.niveau
                    );
                }
            }
        }
        assert!(
            retirees > 50,
            "{retirees} parcelles retirées : rien n'est éprouvé"
        );
        assert!(ecartees > 20, "{ecartees} tuiles écartées : rien n'est éprouvé");
    }
    /// Tuile d'un lieu.
    fn tuile_de(n: Vec3, niveau: u8) -> Cle {
        let cote = 1u16 << niveau;
        let (mut mieux, mut pres) = (None, f64::MIN);
        // La face dont le milieu est le plus proche, puis sa case par dichotomie sur les deux axes.
        for face in 0..6 {
            let k = direction(face, 0.0, 0.0).scalaire(n);
            if k > pres {
                (pres, mieux) = (k, Some(face));
            }
        }
        let face = mieux.unwrap();
        let m = direction(face, 0.0, 0.0);
        let axe = |a: Vec3| {
            let u = (a - m * a.scalaire(m)).unitaire().unwrap();
            n.scalaire(u) / n.scalaire(m)
        };
        let (s, t) = (axe(direction(face, 1.0, 0.0)), axe(direction(face, 0.0, 1.0)));
        let place = |x: f64| (((x * 0.5 + 0.5) * f64::from(cote)) as u16).min(cote - 1);
        Cle {
            niveau,
            face,
            ligne: place(t),
            colonne: place(s),
        }
    }
    fn autour(n: Vec3, niveau: u8, rayon: u16) -> Vec<Cle> {
        let c = tuile_de(n, niveau);
        (c.ligne - rayon..=c.ligne + rayon)
            .flat_map(|ligne| {
                (c.colonne - rayon..=c.colonne + rayon).map(move |colonne| Cle { ligne, colonne, ..c })
            })
            .collect()
    }
}
