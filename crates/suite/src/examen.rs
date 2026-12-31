//! Défauts de mouvement cherchés sans personne : scintillement, sauts, images perdues ou répétées.
//!
//! Chaque point du monde est retrouvé dans l'image d'avant et dans celle d'après par sa distance (`suivi.rs`). Sa lumière doit alors
//! suivre une ligne droite : ce qui s'en écarte est un changement que ni la caméra ni le Soleil n'expliquent. L'image se juge par carrés de
//! seize points : le grain d'un point seul, et le peu de flou d'une lecture entre deux points, s'y compensent.

use std::collections::BTreeMap;

use crate::Image;
use crate::note::Note;
use crate::suivi::Suivi;

/// Côté d'un carré jugé [points].
pub const CARRE: usize = 16;
/// Lumière exposée sous laquelle un écart ne se voit plus : elle s'ajoute au dénominateur.
const NOIR: f32 = 0.02;

/// Seuils d'un défaut. Fixés sur le trajet sain, sous les défauts fabriqués.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seuils {
    /// Écart d'un carré à la ligne droite, en part de sa lumière.
    pub battement: f32,
    /// Changements de sens de suite pour parler de scintillement.
    pub alternances: u32,
    /// Marche de lumière d'une image à la suivante, en part.
    pub marche: f32,
    /// Changement de finesse d'une image à la suivante, en niveaux.
    pub niveau: f32,
    /// Changement de vitesse de l'image [points par image], et la part de cette vitesse qui ne compte pas.
    pub secousse: (f64, f64),
    /// Changement d'allure de l'exposition d'une image à la suivante, en part.
    pub exposition: f32,
}
impl Default for Seuils {
    fn default() -> Self {
        Self {
            battement: 0.005,
            alternances: 3,
            marche: 0.03,
            niveau: 0.5,
            secousse: (6.0, 0.5),
            exposition: 0.1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Genre {
    /// Numéro ou instant qui ne suit pas le précédent.
    Suite,
    /// Même image, alors que la caméra ou le temps a bougé.
    Repetee,
    Scintillement,
    SautDeLumiere,
    SautDeDetail,
    SautDExposition,
    SautDePlace,
}
impl std::fmt::Display for Genre {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Suite => "image perdue ou déplacée",
            Self::Repetee => "image répétée",
            Self::Scintillement => "scintillement",
            Self::SautDeLumiere => "saut de lumière",
            Self::SautDeDetail => "saut de détail",
            Self::SautDExposition => "saut d'exposition",
            Self::SautDePlace => "saut de place",
        })
    }
}

/// Rectangle de l'image : gauche, haut, largeur, hauteur [points].
pub type Zone = (usize, usize, usize, usize);

/// Un défaut trouvé, d'une première à une dernière image.
#[derive(Clone, Debug, PartialEq)]
pub struct Constat {
    pub genre: Genre,
    pub premiere: u32,
    pub derniere: u32,
    /// Image où il est le plus fort, son ampleur, et sa place quand il en a une.
    pub pire: u32,
    pub ampleur: f64,
    pub zone: Option<Zone>,
}

/// Une image dans la courbe du trajet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mesure {
    pub numero: u32,
    /// Part de l'image retrouvée dans ses deux voisines.
    pub suivie: f32,
    /// Pire écart d'un carré à la ligne droite, en part de sa lumière.
    pub battement: f32,
    /// Écart d'un point à la ligne droite, en moyenne sur les carrés, en part.
    pub grain: f32,
    /// Pire changement de finesse d'un carré depuis l'image d'avant [niveaux].
    pub niveau: f32,
    /// Finesse qui manque, en moyenne [niveaux].
    pub manque: f32,
    /// Déplacement médian depuis l'image d'avant [points].
    pub mouvement: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Examen {
    pub courbe: Vec<Mesure>,
    pub constats: Vec<Constat>,
}
impl Examen {
    pub fn sain(&self) -> bool {
        self.constats.is_empty()
    }
}

/// Image prête à être comparée : lumière adoucie sur trois points.
struct Prete {
    image: Image,
    douce: Vec<f32>,
    /// Le point et ses huit voisins montrent la même surface : adouci, il n'a rien pris à une autre.
    pur: Vec<bool>,
}
impl Prete {
    fn new(image: Image) -> Self {
        let (l, h) = image.taille;
        let vive: Vec<f32> = (0..l * h).map(|i| image.claire(i)).collect();
        // Lue entre deux points, une image s'adoucit. Adoucies d'avance, les trois se comparent d'égal à égal.
        let passe = |v: &[f32], pas: usize, rang: fn(usize, usize) -> usize, n: usize| {
            (0..v.len())
                .map(|i| {
                    let r = rang(i, l);
                    let a = if r > 0 { v[i - pas] } else { v[i] };
                    let b = if r + 1 < n { v[i + pas] } else { v[i] };
                    0.25 * a + 0.5 * v[i] + 0.25 * b
                })
                .collect::<Vec<_>>()
        };
        let douce = passe(&passe(&vive, 1, |i, l| i % l, l), l, |i, l| i / l, h);
        let pur = (0..l * h)
            .map(|i| {
                let (x, y) = (i % l, i / l);
                let (corps, distance) = (image.corps[i], image.distance[i]);
                if x == 0 || y == 0 || x + 1 == l || y + 1 == h {
                    return false;
                }
                [i - l, i, i + l].iter().all(|j| {
                    (j - 1..=j + 1).all(|k| {
                        image.corps[k] == corps
                            && (corps == 0.0
                                || image.part[k] > 0.999
                                    && (image.distance[k] - distance).abs() <= 0.1 * distance)
                    })
                })
            })
            .collect();
        Self { pur, douce, image }
    }

    /// Lumière en ce lieu, s'il montre bien la même surface.
    fn relire(&self, (x, y, distance): (f64, f64, f64), corps: f32) -> Option<f32> {
        let (l, h) = self.image.taille;
        let (u, v) = (x - 0.5, y - 0.5);
        if !(u >= 0.0 && v >= 0.0 && u < (l - 1) as f64 && v < (h - 1) as f64) {
            return None;
        }
        let (i, j) = (u as usize, v as usize);
        let (fx, fy) = ((u - i as f64) as f32, (v - j as f64) as f32);
        let k = j * l + i;
        for p in [k, k + 1, k + l, k + l + 1] {
            if !self.pur[p]
                || self.image.corps[p] != corps
                || (corps > 0.0 && (f64::from(self.image.distance[p]) - distance).abs() > 0.05 * distance)
            {
                return None;
            }
        }
        let d = &self.douce;
        Some(
            (d[k] * (1.0 - fx) + d[k + 1] * fx) * (1.0 - fy)
                + (d[k + l] * (1.0 - fx) + d[k + l + 1] * fx) * fy,
        )
    }
}

/// Un carré de l'image, jugé contre ses deux voisines.
#[derive(Clone, Copy, Debug, Default)]
struct Carre {
    /// Assez de points retrouvés pour en juger.
    juge: bool,
    ecart: f32,
    grain: f32,
    niveau: f32,
    /// Déplacement de son milieu depuis l'image d'avant [points].
    mouvement: (f64, f64),
    /// Changements de sens de suite.
    alternances: u32,
    /// Marche de lumière depuis l'image d'avant, si c'en est une.
    marche: f32,
}

fn mesurer(avant: &Prete, ici: &Prete, apres: &Prete) -> (Vec<Carre>, Mesure) {
    let (l, h) = ici.image.taille;
    let (cl, ch) = (l.div_ceil(CARRE), h.div_ceil(CARRE));
    let n = &ici.image.note;
    let suivis = |vers: &Note| -> Vec<Option<Suivi>> {
        (0..=n.corps.len())
            .map(|c| Suivi::new(n, vers, (l, h), c))
            .collect()
    };
    let (vers_avant, vers_apres) = (suivis(&avant.image.note), suivis(&apres.image.note));
    // Les trois lumières à l'exposition de celle-ci.
    let (ka, kb) = (
        n.exposition / avant.image.note.exposition,
        n.exposition / apres.image.note.exposition,
    );
    #[derive(Clone, Copy, Default)]
    struct Somme {
        points: u32,
        lumiere: f32,
        ecart: f32,
        carre: f32,
        sol: u32,
        couleur: f32,
        relief: f32,
        manque: f32,
    }
    let mut sommes = vec![Somme::default(); cl * ch];
    let mut carres = vec![Carre::default(); cl * ch];
    let (mut suivis, mut sol, mut manque) = (0u32, 0u32, 0.0f32);
    for y in 0..h {
        for x in 0..l {
            let i = y * l + x;
            if !ici.pur[i] {
                continue;
            }
            let corps = ici.image.corps[i];
            let rang = corps as usize;
            let (Some(Some(a)), Some(Some(b))) = (vers_avant.get(rang), vers_apres.get(rang)) else {
                continue;
            };
            let (px, py, t) = (x as f64 + 0.5, y as f64 + 0.5, f64::from(ici.image.distance[i]));
            let (Some(pa), Some(pb)) = (a.place(px, py, t), b.place(px, py, t)) else {
                continue;
            };
            let c = y / CARRE * cl + x / CARRE;
            if x % CARRE == CARRE / 2 && y % CARRE == CARRE / 2 {
                carres[c].mouvement = (px - pa.0, py - pa.1);
            }
            let (Some(va), Some(vb)) = (avant.relire(pa, corps), apres.relire(pb, corps)) else {
                continue;
            };
            let s = &mut sommes[c];
            let v = ici.douce[i];
            let ecart = v - 0.5 * (va * ka + vb * kb);
            s.points += 1;
            s.lumiere += v + NOIR;
            s.ecart += ecart;
            s.carre += ecart * ecart;
            suivis += 1;
            // Le ciel et le Soleil n'ont pas de tuiles.
            if ici.image.possible[i] != 0.0 {
                let p = (pa.1 as usize).min(h - 1) * l + (pa.0 as usize).min(l - 1);
                // Un pas vers le sol change la finesse possible : ce changement-là est dû.
                let du = ici.image.possible[i] - avant.image.possible[p];
                let change = |ici: f32, avant: f32| {
                    let d = ici - avant;
                    // Entre ce que rien n'explique et ce que la distance permet, le plus petit écart.
                    if d * du > 0.0 {
                        d.signum() * (d.abs() - du.abs()).max(0.0)
                    } else {
                        d
                    }
                };
                s.sol += 1;
                s.couleur += change(ici.image.couleur[i], avant.image.couleur[p]);
                s.relief += change(ici.image.relief[i], avant.image.relief[p]);
                s.manque += ici.image.possible[i] - ici.image.couleur[i];
            }
        }
    }
    let mut m = Mesure {
        numero: n.numero,
        suivie: suivis as f32 / (l * h) as f32,
        ..Mesure::default()
    };
    let (mut grains, mut juges) = (0.0, 0);
    for (s, c) in sommes.iter().zip(&mut carres) {
        sol += s.sol;
        manque += s.manque;
        if (s.points as usize) < CARRE * CARRE / 2 {
            continue;
        }
        let points = s.points as f32;
        c.juge = true;
        c.ecart = s.ecart / s.lumiere;
        c.grain = (s.carre / points).sqrt() / (s.lumiere / points);
        if s.sol as usize >= CARRE * CARRE / 2 {
            c.niveau = (s.couleur.abs().max(s.relief.abs())) / s.sol as f32;
        }
        juges += 1;
        grains += c.grain;
        m.battement = m.battement.max(c.ecart.abs());
        m.niveau = m.niveau.max(c.niveau);
    }
    m.grain = grains / juges.max(1) as f32;
    m.manque = manque / sol.max(1) as f32;
    let mut allures: Vec<f64> = carres
        .iter()
        .filter(|c| c.juge)
        .map(|c| kerr_mesures::math::hypot(c.mouvement.0, c.mouvement.1))
        .collect();
    allures.sort_by(f64::total_cmp);
    m.mouvement = allures.get(allures.len() / 2).copied().unwrap_or(0.0);
    (carres, m)
}

/// Carrés voisins réunis autour du pire. Rend la zone et l'ampleur.
fn autour_du_pire(fautifs: &BTreeMap<usize, f64>, (l, h): (usize, usize)) -> Option<(Zone, f64)> {
    let cl = l.div_ceil(CARRE);
    let (&pire, &ampleur) = fautifs.iter().max_by(|a, b| a.1.total_cmp(b.1))?;
    let (mut vus, mut file) = (std::collections::BTreeSet::from([pire]), vec![pire]);
    while let Some(c) = file.pop() {
        let (x, y) = (c % cl, c / cl);
        for v in y.saturating_sub(1)..=y + 1 {
            for u in x.saturating_sub(1)..=(x + 1).min(cl - 1) {
                let k = v * cl + u;
                if fautifs.contains_key(&k) && vus.insert(k) {
                    file.push(k);
                }
            }
        }
    }
    let borne = |f: fn(usize, usize) -> usize| {
        let (mut a, mut b) = (usize::MAX, 0);
        for &c in &vus {
            a = a.min(f(c, cl));
            b = b.max(f(c, cl) + 1);
        }
        (a * CARRE, b * CARRE)
    };
    let ((x0, x1), (y0, y1)) = (borne(|c, cl| c % cl), borne(|c, cl| c / cl));
    Some(((x0, y0, x1.min(l) - x0, y1.min(h) - y0), ampleur))
}

/// Réunit les défauts de même genre qui se suivent.
#[derive(Default)]
struct Registre(Vec<Constat>);
impl Registre {
    fn noter(&mut self, genre: Genre, numero: u32, ampleur: f64, zone: Option<Zone>) {
        if let Some(c) = self
            .0
            .iter_mut()
            .rev()
            .find(|c| c.genre == genre)
            .filter(|c| numero.saturating_sub(c.derniere) <= 2)
        {
            c.derniere = numero;
            if ampleur > c.ampleur {
                (c.pire, c.ampleur, c.zone) = (numero, ampleur, zone);
            }
            return;
        }
        self.0.push(Constat {
            genre,
            premiere: numero,
            derniere: numero,
            pire: numero,
            ampleur,
            zone,
        });
    }
}

/// Ce qui se juge d'après les notes seules : `images.tsv`, sans ouvrir un canal.
fn relire_les_notes(notes: &[Note], seuils: &Seuils, r: &mut Registre) {
    let pas = notes.get(1).map_or(0, |n| n.pas);
    for (a, b) in notes.iter().zip(notes.iter().skip(1)) {
        // Un ordre de date déplace l'instant sans déplacer le pas : seul le numéro et le pas disent qu'une image manque.
        let attendu = a.numero.wrapping_add(1);
        if b.numero != attendu || b.pas != pas || b.instant < a.instant && b.numero <= a.numero {
            let perdues = f64::from(b.numero) - f64::from(attendu);
            r.noter(Genre::Suite, b.numero, perdues.abs().max(1.0), None);
        }
    }
    for t in notes.windows(3) {
        if coupure(&t[0], &t[1]) || coupure(&t[1], &t[2]) {
            continue;
        }
        // L'œil s'habitue à allure régulière : seul un changement d'allure est un saut.
        let allure = |a: &Note, b: &Note| kerr_mesures::math::ln(f64::from(b.exposition / a.exposition));
        let saut = (allure(&t[1], &t[2]) - allure(&t[0], &t[1])).abs();
        if saut > f64::from(seuils.exposition) {
            r.noter(Genre::SautDExposition, t[2].numero, saut, None);
        }
    }
}

/// La date a sauté entre ces deux images : rien n'y suit de ligne droite, et ce n'est pas un défaut.
fn coupure(a: &Note, b: &Note) -> bool {
    let ecoule = b.instant - a.instant;
    // Le temps du jeu va jusqu'à un million de fois le nôtre : ce saut-là se voit au pas d'avant.
    b.numero == a.numero.wrapping_add(1) && !(0..=2_000 * b.pas.max(1)).contains(&ecoule)
}

/// Examine une suite. `notes` : celles d'`images.tsv`. `lire` rend l'image de ce rang, et doit la rendre telle qu'elle a été écrite.
pub fn examiner<E>(
    notes: &[Note],
    seuils: &Seuils,
    mut lire: impl FnMut(usize) -> Result<Image, E>,
) -> Result<Examen, E> {
    let mut r = Registre::default();
    relire_les_notes(notes, seuils, &mut r);
    let mut courbe = Vec::new();
    let mut trois: Vec<Prete> = Vec::new();
    let mut avant: Vec<Carre> = Vec::new();
    // Marches vues à l'image d'avant : la suite dira si c'était un scintillement qui commence.
    let mut marches: BTreeMap<usize, f64> = BTreeMap::new();
    let mut allure: Option<f64> = None;
    for (rang, note) in notes.iter().enumerate() {
        let neuve = Prete::new(lire(rang)?);
        if neuve.image.note != *note {
            r.noter(Genre::Suite, note.numero, 1.0, None);
        }
        if let Some(d) = trois.last()
            && d.image.lumiere == neuve.image.lumiere
            && d.image.distance == neuve.image.distance
            && (d.image.note.instant != neuve.image.note.instant
                || d.image.note.axes != neuve.image.note.axes
                || d.image.note.corps != neuve.image.note.corps)
        {
            r.noter(Genre::Repetee, note.numero, 1.0, None);
        }
        if trois.last().is_some_and(|d| coupure(&d.image.note, note)) {
            trois.clear();
            avant.clear();
            marches.clear();
            allure = None;
        }
        trois.push(neuve);
        let [a, b, suivante] = &trois[..] else { continue };
        let taille = b.image.taille;
        let numero = b.image.note.numero;
        if a.image.taille != taille || suivante.image.taille != taille {
            trois.remove(0);
            continue;
        }
        let (mut carres, m) = mesurer(a, b, suivante);
        let cl = taille.0.div_ceil(CARRE);
        let ch = taille.1.div_ceil(CARRE);
        let mut battants = BTreeMap::new();
        let mut neuves = BTreeMap::new();
        let mut details = BTreeMap::new();
        for (k, c) in carres.iter_mut().enumerate() {
            let ici = *c;
            if !ici.juge {
                continue;
            }
            if ici.niveau > seuils.niveau {
                details.insert(k, f64::from(ici.niveau));
            }
            // Le carré d'où vient ce coin du monde.
            let milieu = |n: usize| (n * CARRE + CARRE / 2) as f64;
            let (x, y) = (milieu(k % cl) - ici.mouvement.0, milieu(k / cl) - ici.mouvement.1);
            if x < 0.0 || y < 0.0 {
                continue;
            }
            let (u, v) = (x as usize / CARRE, y as usize / CARRE);
            let Some(d) = avant.get(v * cl + u).filter(|d| d.juge && u < cl && v < ch) else {
                continue;
            };
            let oppose = d.ecart * ici.ecart < 0.0;
            if oppose && ici.ecart.abs().min(d.ecart.abs()) > seuils.battement {
                c.alternances = d.alternances + 1;
            }
            // Une marche s'écarte de la ligne droite autant avant qu'après, et rien d'autre autour.
            c.marche = if oppose { (ici.ecart - d.ecart).abs() } else { 0.0 };
            if c.alternances >= seuils.alternances {
                battants.insert(k, f64::from(0.5 * ici.ecart.abs()));
            }
            if c.marche > seuils.marche && c.alternances <= 1 {
                neuves.insert(k, f64::from(c.marche));
            }
        }
        let mut noter = |genre, fautifs: &BTreeMap<usize, f64>, numero| {
            if let Some((zone, ampleur)) = autour_du_pire(fautifs, taille) {
                r.noter(genre, numero, ampleur, Some(zone));
            }
        };
        noter(Genre::SautDeDetail, &details, numero);
        noter(Genre::Scintillement, &battants, numero);
        // Une marche suivie d'un battement au même endroit en était le début.
        marches.retain(|k, _| carres[*k].alternances < 2);
        noter(Genre::SautDeLumiere, &marches, numero.saturating_sub(1));
        marches = neuves;
        if m.suivie > 0.1 {
            if let Some(v) = allure {
                let d = (m.mouvement - v).abs();
                if d > seuils.secousse.0 + seuils.secousse.1 * v.max(m.mouvement) {
                    r.noter(Genre::SautDePlace, numero, d, None);
                }
            }
            allure = Some(m.mouvement);
        }
        courbe.push(m);
        avant = carres;
        trois.remove(0);
    }
    if let (Some((zone, ampleur)), Some(n)) = (
        trois
            .last()
            .and_then(|t| autour_du_pire(&marches, t.image.taille)),
        notes.len().checked_sub(2).map(|i| notes[i].numero),
    ) {
        r.noter(Genre::SautDeLumiere, n, ampleur, Some(zone));
    }
    let mut constats = r.0;
    constats.sort_by_key(|c| (c.premiere, c.genre));
    Ok(Examen { courbe, constats })
}
