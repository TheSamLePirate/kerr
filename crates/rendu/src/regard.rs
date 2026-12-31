//! Ce que la caméra peut voir d'un astre, en mètres et en double précision. Commun aux tuiles et au sol en triangles.

use std::collections::{HashMap, HashSet, VecDeque};

use kerr_contenu::tuiles::{CASES, COTE, Cle, GRAND, Hauteurs, MARGE, NIVEAU_MAX, Resume};
use kerr_mesures::math::{acos, racine};
use kerr_mesures::repere::Vec3;
use kerr_vue::cliche::CorpsVu;

use crate::geometrie::Projection;

/// Abscisse, ordonnée et perpendiculaire de chaque face, comme `axes_de_face` dans `tuiles.wgsl`.
pub(crate) const AXES: [[Vec3; 3]; 6] = {
    const fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }
    [
        [v(0.0, 0.0, -1.0), v(0.0, -1.0, 0.0), v(1.0, 0.0, 0.0)],
        [v(0.0, 0.0, 1.0), v(0.0, -1.0, 0.0), v(-1.0, 0.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), v(0.0, 1.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), v(0.0, -1.0, 0.0)],
        [v(1.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, 1.0)],
        [v(-1.0, 0.0, 0.0), v(0.0, -1.0, 0.0), v(0.0, 0.0, -1.0)],
    ]
};

/// Verticale d'un lieu d'une face, `s` et `t` de −1 à 1.
pub(crate) fn direction(face: u8, s: f64, t: f64) -> Vec3 {
    let [a, b, m] = AXES[usize::from(face)];
    let v = a * s + b * t + m;
    v * (1.0 / v.norme())
}

/// Point de l'ellipsoïde dont la verticale est `n`.
pub(crate) fn sur_l_ellipsoide((a, b): (f64, f64), n: Vec3) -> Vec3 {
    let (a2, b2) = (a * a, b * b);
    let w = racine(a2 * (n.x * n.x + n.y * n.y) + b2 * n.z * n.z);
    Vec3::new(n.x * a2 / w, n.y * a2 / w, n.z * b2 / w)
}

/// Un lieu d'une face : compte de tuiles du niveau 16, et reste.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lieu {
    pub face: u8,
    pub base: [i32; 2],
    pub reste: [f64; 2],
}

/// Lieu sous la caméra, pour que le GPU n'ait que de petits écarts à calculer. Les nombres suivent `corps.wgsl`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SousCamera {
    pub verticale: Vec3,
    pub hauteur: f64,
    /// Compte de tuiles du niveau 16 et reste, par face. `None` : la caméra est trop loin de cette face.
    pub lieux: [Option<([f64; 2], [f64; 2])>; 6],
    /// Longueur [m] pour laquelle un écart vaut un.
    longueur: f64,
    ecrasement: (f64, f64),
}

impl SousCamera {
    /// `c` : caméra depuis le centre, axes du corps [m].
    pub fn new(c: Vec3, (a, b): (f64, f64)) -> Self {
        let (a2, b2) = (a * a, b * b);
        let (mut h, mut q, mut w) = (0.0, 1.0, a);
        let mut n = Vec3::new(0.0, 0.0, 1.0);
        for _ in 0..12 {
            q = (a2 + h * w) / (b2 + h * w);
            let v = Vec3::new(c.x, c.y, c.z * q);
            n = v * (1.0 / v.norme());
            w = racine(a2 * (n.x * n.x + n.y * n.y) + b2 * n.z * n.z);
            h = (c - sur_l_ellipsoide((a, b), n)).scalaire(n);
        }
        let bas = b2 + h * w;
        Self {
            verticale: n,
            hauteur: h,
            lieux: AXES.map(|[s, t, m]| {
                let k = n.scalaire(m);
                (k > 0.2).then(|| {
                    let v = [s, t].map(|x| (n.scalaire(x) / k * 0.5 + 0.5) * 65_536.0);
                    (v.map(f64::floor), v.map(|x| x - x.floor()))
                })
            }),
            longueur: Vec3::new(c.x, c.y, c.z * q).norme(),
            ecrasement: (q, c.z * w * (b2 - a2) / (bas * bas)),
        }
    }

    /// Le même lieu, sur la face où il est le plus au large.
    pub fn lieu(&self) -> Lieu {
        let face = face_de(self.verticale);
        let (e, reste) = self.lieux[usize::from(face)].unwrap_or(([0.0; 2], [0.0; 2]));
        Lieu {
            face,
            base: e.map(|x| x as i32),
            reste,
        }
    }

    /// Huit lignes de quatre nombres, dans l'ordre de `Corps`.
    pub fn nombres(&self, c: Vec3) -> Vec<f64> {
        let mut o = Vec::with_capacity(32);
        for l in self.lieux {
            match l {
                Some((e, r)) => o.extend([e[0], e[1], r[0], r[1]]),
                None => o.extend([0.0, 0.0, 0.0, -1.0]),
            }
        }
        let n = self.verticale;
        o.extend([n.x, n.y, n.z, 1.0 / self.longueur]);
        o.extend([self.ecrasement.0, self.ecrasement.1, 0.5 / c.norme(), 0.0]);
        o
    }
}

pub(crate) struct Regard {
    pub rayons: (f64, f64),
    /// Caméra depuis le centre, axes du corps [m].
    pub camera: Vec3,
    /// Droite, haut, avant, dans les axes du corps.
    axes: [Vec3; 3],
    /// Demi-largeur et demi-hauteur de l'image à une distance d'un.
    demi: (f64, f64),
    pub focale: f64,
    pub hauteur: f64,
    /// Hauteur de la sphère qui cache à coup sûr ce qui est derrière elle [m].
    fond: f64,
    /// Angle au centre jusqu'au dernier lieu visible sur cette sphère.
    horizon: f64,
}

impl Regard {
    /// `None` : la caméra est sous le plus bas des sols. Au bord de la mer Morte, elle est 430 m sous l'ellipsoïde.
    pub fn new(vu: &CorpsVu, p: &Projection, altitudes: &Altitudes) -> Option<Self> {
        let camera = vu.axes.appliquer(-vu.vers);
        let hauteur = SousCamera::new(camera, vu.rayons).hauteur;
        if hauteur <= altitudes.partout.0 {
            return None;
        }
        let [droite, haut, arriere] = p.axes.0.map(|a| vu.axes.appliquer(a));
        Some(Self {
            rayons: vu.rayons,
            camera,
            axes: [droite, haut, -arriere],
            demi: (p.largeur * 0.5 / p.focale, p.hauteur * 0.5 / p.focale),
            focale: p.focale,
            hauteur,
            fond: altitudes.fond,
            horizon: portee((hauteur - altitudes.fond).max(0.0), vu.rayons.1 + altitudes.fond),
        })
    }

    /// Distance au plus près d'un morceau de sol, d'après des points de son ellipsoïde vus de la caméra et ses hauteurs
    /// extrêmes. `None` : il ne peut pas être à l'image.
    pub fn distance(&self, points: &[Vec3], (bas, haut): (f64, f64)) -> Option<f64> {
        let au_sol = points.iter().fold(Vec3::NUL, |a, &b| a + b) * (1.0 / points.len() as f64);
        let large = points.iter().map(|&p| (p - au_sol).norme()).fold(0.0, f64::max);
        // Entre ses points, la surface se bombe un peu.
        let bombe = large * large / self.rayons.1;
        let depuis_centre = au_sol + self.camera;
        let verticale = depuis_centre * (1.0 / depuis_centre.norme());
        let centre = au_sol + verticale * (0.5 * (bas + haut));
        let rayon = large + bombe + 0.5 * (haut - bas);
        let [x, y, z] = self.axes.map(|a| a.scalaire(centre));
        let dehors = |x: f64, demi: f64| (x.abs() - demi * z) / racine(1.0 + demi * demi) > rayon;
        if z < -rayon || dehors(x, self.demi.0) || dehors(y, self.demi.1) {
            return None;
        }
        // La sphère est large pour une dalle : tous ses points, au plus bas et au plus haut, sont-ils du même côté d'un bord ?
        let mut dedans = [false; 4];
        for &p in points {
            let n = p + self.camera;
            let n = n * (1.0 / n.norme());
            for h in [bas, haut] {
                let [x, y, z] = self.axes.map(|a| a.scalaire(p + n * h));
                let marge = |demi: f64| demi * z + bombe * racine(1.0 + demi * demi);
                let (a, b) = (marge(self.demi.0), marge(self.demi.1));
                for (d, v) in dedans.iter_mut().zip([x <= a, -x <= a, y <= b, -y <= b]) {
                    *d |= v;
                }
            }
        }
        if dedans.contains(&false) {
            return None;
        }
        let cosinus = verticale.scalaire(self.camera) / self.camera.norme();
        // Un peu plus loin que la sphère ne le dit : l'astre est aplati.
        let marge =
            (large + bombe) / self.rayons.1 + 0.004 * f64::from(u8::from(self.rayons.0 != self.rayons.1));
        if acos(cosinus.clamp(-1.0, 1.0))
            > self.horizon + portee((haut - self.fond).max(0.0), self.rayons.1 + self.fond) + marge
        {
            return None;
        }
        Some((centre.norme() - rayon).max(self.hauteur - haut).max(0.0))
    }

    /// Vrai si la tuile est sous la caméra : son sol l'arrête, même quand elle regarde ailleurs.
    pub fn sous(&self, c: Cle) -> bool {
        let ici = case(SousCamera::new(self.camera, self.rayons).verticale);
        // En 32 bits : la tuile qui couvre toute une face est seize niveaux plus haut, plus que les 16 bits d'un rang.
        let k = ici.niveau - c.niveau;
        let la_haut = |rang: u16| u32::from(rang) >> k;
        (c.face, u32::from(c.ligne), u32::from(c.colonne))
            == (ici.face, la_haut(ici.ligne), la_haut(ici.colonne))
    }

    /// Coins et milieu d'une tuile, vus de la caméra.
    pub fn tuile(&self, c: Cle) -> [Vec3; 5] {
        let pas = 2.0 / f64::from(1u32 << c.niveau);
        [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0), (0.5, 0.5)].map(|(x, y)| {
            let n = direction(
                c.face,
                (f64::from(c.colonne) + x) * pas - 1.0,
                (f64::from(c.ligne) + y) * pas - 1.0,
            );
            sur_l_ellipsoide(self.rayons, n) - self.camera
        })
    }
}

/// Angle au centre entre un observateur à la hauteur `h` et son horizon.
fn portee(h: f64, rayon: f64) -> f64 {
    acos(1.0 / (1.0 + h / rayon))
}

/// Ce que le relief présent apprend de chaque lieu : ses hauteurs extrêmes, et ce que chaque niveau y ajoute. Sans les premières,
/// tout lieu proche pourrait être à la hauteur de l'Everest, et l'on demanderait des tuiles et des triangles pour rien.
#[derive(Clone, Debug)]
pub(crate) struct Altitudes {
    /// Ce qu'on suppose sans rien savoir [m].
    pub partout: (f64, f64),
    /// Sphère que le sol ne perce jamais assez pour laisser voir derrière elle [m]. La mer sur Terre. Ailleurs, le plus bas des sols : le
    /// fond d'un bassin de la Lune est à neuf kilomètres sous son niveau de référence.
    fond: f64,
    tuiles: HashMap<Cle, Resume>,
    /// Par tuile, présente ou mère d'une présente : ce qu'on perd à s'arrêter à sa mère [m].
    pertes: HashMap<Cle, f32>,
    /// Tuiles sur le GPU, puis celles qui n'y sont plus, de la plus ancienne à la plus récente.
    presentes: HashSet<Cle>,
    anciennes: VecDeque<Cle>,
    /// Lieu sous la caméra, et les tuiles entières autour de lui : le sol exact, au mètre près de quelques tuiles seulement.
    ici: Option<Cle>,
    /// Hauteur exacte du sol en ce lieu [m].
    sol: Option<f64>,
    entieres: Vec<(Cle, Hauteurs)>,
}

/// Tuiles parties dont on garde le résumé, 3,5 Kio chacune. Les oublier aussitôt rouvrirait la question de leur altitude, donc de
/// leur distance : on les redemanderait sans fin.
const MEMOIRE: usize = 2048;
/// Tuiles gardées entières, un demi-mébioctet chacune : celle sous la caméra, celles qu'elle vient de quitter.
const ENTIERES: usize = 6;

impl Altitudes {
    pub fn new(partout: (f64, f64), mer: bool) -> Self {
        Self {
            partout,
            fond: if mer { 0.0 } else { partout.0 },
            tuiles: HashMap::new(),
            pertes: HashMap::new(),
            presentes: HashSet::new(),
            anciennes: VecDeque::new(),
            ici: None,
            sol: None,
            entieres: Vec::new(),
        }
    }

    /// La caméra est au-dessus de ce lieu. Rend la tuile à relire pour en connaître le sol exact.
    pub fn survoler(&mut self, n: Vec3) -> Option<Cle> {
        self.ici = Some(case(n));
        self.sous_la_camera()
            .filter(|c| self.entieres.iter().all(|e| e.0 != *c))
    }
    /// Tuile d'où viennent les hauteurs exactes, si elle est là.
    pub fn tuile_entiere(&self) -> Option<Cle> {
        self.sous_la_camera()
            .filter(|c| self.entieres.iter().any(|e| e.0 == *c))
    }
    pub fn poser_le_sol(&mut self, sol: Option<f64>) {
        self.sol = sol;
    }
    /// Tuile présente la plus fine sous la caméra.
    fn sous_la_camera(&self) -> Option<Cle> {
        std::iter::successors(self.ici, |c| c.mere()).find(|c| self.presentes.contains(c))
    }
    /// Garde une tuile entière si la caméra est au-dessus.
    pub fn garder(&mut self, c: Cle, h: &Hauteurs) {
        let dessous = |c: Cle| std::iter::successors(self.ici, |c| c.mere()).any(|m| m == c);
        if !dessous(c) {
            return;
        }
        self.entieres.retain(|e| e.0 != c);
        if self.entieres.len() >= ENTIERES {
            let i = self.entieres.iter().position(|e| !dessous(e.0)).unwrap_or(0);
            self.entieres.remove(i);
        }
        self.entieres.push((c, h.clone()));
    }
    /// Hauteur du sol en ce lieu [m], comme le GPU la lit de tout près. `None` : sa tuile n'est pas encore relue.
    pub fn exacte(&self, l: Lieu) -> Option<f64> {
        let c = self.sous_la_camera()?;
        if l.face != c.face {
            return None;
        }
        let h = &self.entieres.iter().find(|e| e.0 == c)?.1;
        let cote = f64::from(1u32 << (NIVEAU_MAX - u32::from(c.niveau)));
        let place = |i: usize, rang: u16| {
            let x = (f64::from(l.base[i]) + l.reste[i]) / cote - f64::from(rang);
            // Un peu de la voisine tient dans la marge.
            let x = x * COTE as f64 + MARGE as f64;
            (1.0..(GRAND - 1) as f64).contains(&x).then_some(x)
        };
        // Neuf points, la courbe de `hauteur_lisse` dans `relief.wgsl`.
        let poids = |x: f64| {
            let u = x - x.floor();
            [
                0.5 * (1.0 - u) * (1.0 - u),
                0.75 - (u - 0.5) * (u - 0.5),
                0.5 * u * u,
            ]
        };
        let (x, y) = (place(0, c.colonne)?, place(1, c.ligne)?);
        let (px, py) = (poids(x), poids(y));
        let mut v = 0.0;
        for (j, b) in py.iter().enumerate() {
            for (i, a) in px.iter().enumerate() {
                let rang = (y as usize + j - 1) * GRAND + x as usize + i - 1;
                v += a * b * f64::from(h.valeurs[rang]);
            }
        }
        Some(f64::from(h.base) + f64::from(h.pas) * v)
    }

    pub fn noter(&mut self, c: Cle, h: &Hauteurs) {
        self.presentes.insert(c);
        self.tuiles.insert(c, h.resume.clone());
        self.compter(c);
    }
    /// La tuile quitte le GPU. Ce qu'elle a appris reste encore.
    pub fn oublier(&mut self, c: Cle) {
        self.presentes.remove(&c);
        self.anciennes.push_back(c);
        while self.anciennes.len() > MEMOIRE {
            let Some(c) = self.anciennes.pop_front() else {
                break;
            };
            if !self.presentes.contains(&c) && !self.anciennes.contains(&c) {
                self.tuiles.remove(&c);
                self.compter(c);
            }
        }
    }

    fn compter(&mut self, c: Cle) {
        for c in std::iter::successors(Some(c), |c| c.mere()) {
            let propre = self.tuiles.get(&c).map(|r| r.details[4][0]);
            let filles = self.perte_des_filles(c);
            if propre.is_none() && filles == 0.0 {
                self.pertes.remove(&c);
            } else {
                self.pertes.insert(c, propre.unwrap_or(0.0) + filles);
            }
        }
    }
    fn perte_des_filles(&self, c: Cle) -> f32 {
        filles(c)
            .into_iter()
            .flatten()
            .filter_map(|f| self.pertes.get(&f))
            .fold(0.0, |a, &b| a.max(b))
    }

    /// Ce qu'une parcelle ignore du relief présent [m], quand elle le lit `sous` niveaux plus large qu'elle. Sans aucune tuile
    /// ici, l'infini : on ne sait pas.
    pub fn ignore(&self, c: Cle, sous: u8) -> f64 {
        if !std::iter::successors(Some(c), |c| c.mere()).any(|m| self.tuiles.contains_key(&m)) {
            return f64::INFINITY;
        }
        let ici: f32 = std::iter::successors(Some(c), |c| c.mere())
            .take(usize::from(sous))
            .filter_map(|m| {
                let k = c.niveau - m.niveau;
                // Le carré de cette tuile que couvre la parcelle.
                let dans = |fin: u16, large: u16| usize::from(fin) - (usize::from(large) << k);
                let place = (dans(c.ligne, m.ligne) << k) + dans(c.colonne, m.colonne);
                self.tuiles.get(&m)?.details[4 - usize::from(k)].get(place)
            })
            .sum();
        f64::from(ici + self.perte_des_filles(c))
    }

    /// Hauteurs entre lesquelles ce lieu se trouve, d'après la tuile présente la plus fine qui le contient.
    pub fn bornes(&self, c: Cle) -> (f64, f64) {
        self.lire(c).map_or(self.partout, |(bas, haut)| {
            // Un relevé plus fin que celui-ci dépasse ses moyennes.
            let marge = 0.3 * (haut - bas) + 10.0;
            (bas - marge, haut + marge)
        })
    }

    /// Hauteur du sol sous une verticale. Zéro si rien n'est encore là.
    pub fn sous(&self, n: Vec3) -> f64 {
        self.sol
            .unwrap_or_else(|| self.lire(case(n)).map_or(0.0, |(a, b)| 0.5 * (a + b)))
    }
    /// Plus haut sol autour d'une verticale, à la finesse des tuiles présentes.
    pub fn sommet(&self, n: Vec3) -> Option<f64> {
        self.lire(case(n)).map(|(_, b)| b)
    }

    fn lire(&self, c: Cle) -> Option<(f64, f64)> {
        let (m, cases) = std::iter::successors(Some(c), |c| c.mere())
            .find_map(|m| Some((m, &self.tuiles.get(&m)?.extremes)))?;
        // Cases de la mère que cette tuile couvre : une au moins.
        let k = u32::from(c.niveau - m.niveau);
        let cote = (CASES >> k).max(1);
        let debut = |fin: u16, large: u16| {
            let dans = usize::from(fin) - (usize::from(large) << k);
            (dans * CASES) >> k
        };
        let (x, y) = (debut(c.colonne, m.colonne), debut(c.ligne, m.ligne));
        let (bas, haut) = (y..y + cote)
            .flat_map(|j| &cases[j * CASES + x..][..cote])
            .fold((f32::MAX, f32::MIN), |(a, b), &(u, v)| (a.min(u), b.max(v)));
        Some((bas.into(), haut.into()))
    }
}

fn face_de(n: Vec3) -> u8 {
    (0..6u8)
        .max_by(|&a, &b| {
            let vers = |f: u8| n.scalaire(AXES[usize::from(f)][2]);
            vers(a).total_cmp(&vers(b))
        })
        .unwrap_or(0)
}

/// Tuile du dernier niveau sous une verticale.
fn case(n: Vec3) -> Cle {
    let face = face_de(n);
    let [s, t, m] = AXES[usize::from(face)];
    let place = |a: Vec3| {
        let v = (n.scalaire(a) / n.scalaire(m) * 0.5 + 0.5) * 65_536.0;
        v.clamp(0.0, 65_535.0) as u16
    };
    Cle {
        niveau: 16,
        face,
        ligne: place(t),
        colonne: place(s),
    }
}

/// Les quatre filles d'une tuile. Aucune sous le dernier niveau.
fn filles(c: Cle) -> [Option<Cle>; 4] {
    std::array::from_fn(|k| {
        (u32::from(c.niveau) < NIVEAU_MAX).then(|| Cle {
            niveau: c.niveau + 1,
            face: c.face,
            ligne: c.ligne * 2 + (k / 2) as u16,
            colonne: c.colonne * 2 + (k % 2) as u16,
        })
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    use kerr_contenu::tuiles::{GRAND, MARGE};
    use kerr_mesures::math::{cos, sin};
    use kerr_monde::figure::{Geodesique, WGS84};
    use proptest::prelude::*;

    fn wgs84() -> (f64, f64) {
        (WGS84.demi_grand_axe().0, WGS84.demi_petit_axe().0)
    }
    fn lieu(lon: f64, lat: f64, h: f64) -> (Vec3, Vec3) {
        use kerr_mesures::angle::Radians;
        use kerr_mesures::longueur::{HauteurEllipsoidale, Metres};
        let g = Geodesique {
            latitude: Radians(lat),
            longitude: Radians(lon),
            hauteur: HauteurEllipsoidale(Metres(h)),
        };
        let n = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
        (WGS84.vers_corps_fixe(g).v, n)
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 500, failure_persistence: None, ..ProptestConfig::default() })]

        /// Le calcul du GPU, refait en simple précision, retrouve un lieu au centimètre près, plus un cent-millième de sa distance.
        #[test]
        fn un_lieu_au_centimetre(
            lon in -3.1f64..3.1, lat in -1.5f64..1.5, h in 2.0f64..5000.0,
            est in -300.0f64..300.0, nord in -300.0f64..300.0, sol in -400.0f64..4800.0,
        ) {
            let (c, n) = lieu(lon, lat, h + sol);
            let s = SousCamera::new(c, wgs84());
            prop_assert!((s.verticale - n).norme() < 1e-14 && (s.hauteur - h - sol).abs() < 1e-6);
            let r = 6.37e6;
            let (p, vraie) = lieu(lon + est / (r * cos(lat)), lat + nord / r, sol);
            let v = p - c;
            let o: Vec<f32> = s.nombres(c).iter().map(|&x| x as f32).collect();
            let ligne = |i: usize| [o[4 * i], o[4 * i + 1], o[4 * i + 2], o[4 * i + 3]];
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let f = |v: Vec3| [v.x as f32, v.y as f32, v.z as f32];
            let (v, n0, k) = (f(v), ligne(6), ligne(7));
            let n3 = [n0[0], n0[1], n0[2]];
            let monte = dot(v, n3) + dot(v, v) * k[2];
            let e = [v[0], v[1], v[2] * k[0] + k[1] * monte].map(|x| x * n0[3]);
            for (face, [a, b, m]) in AXES.iter().enumerate() {
                let q = ligne(face);
                if q[3] < 0.0 || vraie.scalaire(*m) < 0.3 { continue }
                let mm = dot(n3, f(*m));
                let em = dot(e, f(*m));
                for (axe, i) in [(a, 0), (b, 1)] {
                    let place = dot(n3, f(*axe)) / mm;
                    let reste = q[2 + i] + (dot(e, f(*axe)) - place * em) / (mm + em) * 32_768.0;
                    let calcule = f64::from(q[i]) + f64::from(reste);
                    let exact = (vraie.scalaire(*axe) / vraie.scalaire(*m) * 0.5 + 0.5) * 65_536.0;
                    // Une unité vaut au plus 195 m au milieu d'une face, moins ailleurs.
                    let ecart = (calcule - exact).abs() * 195.0;
                    prop_assert!(ecart < 0.01 + 1.0e-5 * (p - c).norme(), "{ecart} m");
                }
            }
        }
    }

    #[test]
    fn altitudes_d_un_lieu() {
        let mut a = Altitudes::new((-400.0, 8900.0), true);
        let mere = Cle {
            niveau: 6,
            face: 4,
            ligne: 10,
            colonne: 20,
        };
        assert_eq!(a.bornes(mere), (-400.0, 8900.0));
        let valeurs = (0..GRAND * GRAND)
            .map(|i| ((i % GRAND) as i16 - MARGE as i16).max(0))
            .collect();
        a.noter(mere, &Hauteurs::new(valeurs, 100.0, 2.0));
        let (bas, haut) = a.lire(mere).unwrap();
        assert!(
            (100.0..101.0).contains(&bas) && (1122.0..=1128.0).contains(&haut),
            "{bas} {haut}"
        );
        // Le quart de droite, puis une seule case.
        let droite = Cle {
            niveau: 7,
            face: 4,
            ligne: 21,
            colonne: 41,
        };
        let (bas, haut) = a.lire(droite).unwrap();
        assert!((608.0..=612.0).contains(&bas) && haut > 1120.0, "{bas} {haut}");
        let petite = Cle {
            niveau: 12,
            face: 4,
            ligne: 10 << 6,
            colonne: (20 << 6) + 32,
        };
        let (bas, haut) = a.lire(petite).unwrap();
        assert!(
            (608.0..=612.0).contains(&bas) && (674.0..=678.0).contains(&haut),
            "{bas} {haut}"
        );
        // Une rampe n'apprend rien à ses mères, sauf au pied, où elle commence.
        assert!(a.ignore(droite, 4) == 0.0 && a.ignore(mere, 4) > 0.0);
        // Partie du GPU, elle garde ce qu'on sait du lieu.
        a.oublier(mere);
        assert_ne!(a.bornes(petite), (-400.0, 8900.0));
    }

    /// Ce qu'une parcelle ignore : le détail des tuiles qu'elle lit trop large, et de toutes celles plus fines qu'elle.
    #[test]
    fn ce_qu_une_parcelle_ignore() {
        let mut a = Altitudes::new((0.0, 1.0), true);
        let cle = |niveau, ligne, colonne| Cle {
            niveau,
            face: 0,
            ligne,
            colonne,
        };
        assert_eq!(a.ignore(cle(9, 100, 100), 4), f64::INFINITY);
        let dent = |hauteur: i16| {
            let mut v = vec![0; GRAND * GRAND];
            v[(MARGE + 5) * GRAND + MARGE + 5] = hauteur;
            Hauteurs::new(v, 0.0, 1.0)
        };
        let perdu = |h: f64| h * 55.0 / 64.0;
        a.noter(cle(9, 100, 100), &dent(640));
        a.noter(cle(12, 800, 800), &dent(64));
        // Quatre niveaux au-dessus, la tuile 9 est lue entière.
        assert_eq!(a.ignore(cle(13, 1600, 1600), 4), perdu(64.0));
        assert_eq!(a.ignore(cle(13, 1600, 1601), 4), 0.0);
        assert_eq!(a.ignore(cle(12, 800, 800), 4), perdu(704.0));
        assert_eq!(a.ignore(cle(9, 100, 100), 4), perdu(704.0));
        assert_eq!(a.ignore(cle(5, 6, 6), 4), f64::INFINITY);
        // Bien plus tard, d'autres lieux ont pris leur place.
        let chasser = |a: &mut Altitudes, c: Cle| {
            a.oublier(c);
            for _ in 0..MEMOIRE {
                a.oublier(cle(3, 0, 0));
            }
        };
        chasser(&mut a, cle(9, 100, 100));
        assert_eq!(a.ignore(cle(12, 800, 800), 4), perdu(64.0));
        chasser(&mut a, cle(12, 800, 800));
        assert!(a.pertes.is_empty() && a.tuiles.is_empty());
    }
}
