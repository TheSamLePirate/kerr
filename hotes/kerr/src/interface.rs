//! Ce que l'écran dit : une page par image, composée depuis le tableau de la partie. Aucun état, aucune décision.

use kerr_jeu::partie::Tableau;
use kerr_jeu::vol::Vol;
use kerr_langue::{Langue, Texte, accorder, avec_article, nombre, textes};
use kerr_mesures::repere::Vec3;
use kerr_mesures::temps::QualiteUtc;
use kerr_rendu::texte::{Couleur, Page, Plume, Police};
use kerr_vue::cliche::Cliche;

use crate::mains::Lettres;

const CLAIR: Couleur = [0.93, 0.95, 0.98, 1.0];
// Le texte se lit sur l'espace noir comme sur un sol lunaire en plein soleil : clair, et cerné de sombre. La taille dit l'importance.
const DOUX: Couleur = [0.88, 0.92, 0.97, 1.0];
const DISCRET: Couleur = [0.78, 0.83, 0.89, 0.92];
const ALERTE: Couleur = [1.0, 0.72, 0.38, 1.0];
const VOILE: Couleur = [0.02, 0.03, 0.05, 0.78];

/// Ce qui nomme une touche dans l'aide.
#[derive(Clone, Copy)]
enum Touche {
    /// Pareil dans toutes les langues.
    Signe(&'static str),
    Mot(Texte),
}
use Touche::{Mot, Signe};

/// Touches, dans l'ordre de l'aide.
const AIDE: [(Touche, Texte); 31] = [
    (Mot(textes::T_DEPLACER), textes::A_DEPLACER),
    (Mot(textes::T_MONTER), textes::A_MONTER),
    (Mot(textes::T_FLECHES), textes::A_FLECHES),
    (Mot(textes::T_MAJ), textes::A_MAJ),
    (Mot(textes::T_GLISSER), textes::A_GLISSER),
    (Mot(textes::T_CLIC_DROIT), textes::A_CLIC_DROIT),
    (Signe("Tab"), textes::A_TAB),
    (Mot(textes::T_MOLETTE), textes::A_MOLETTE),
    (Mot(textes::T_CLIC), textes::A_CLIC),
    (Signe("1 2 3"), textes::A_CORPS),
    (Signe("Alt + 1 2 3"), textes::A_VISER),
    (Signe("C"), textes::A_SUIVANT),
    (Signe("F"), textes::A_SOLIDAIRE),
    (Mot(textes::T_CHAMP), textes::A_CHAMP),
    (Signe("+  −"), textes::A_EXPOSER),
    (Signe("R"), textes::A_REGLER),
    (Mot(textes::T_ESPACE), textes::A_PAUSE),
    (Signe("L  J"), textes::A_VITESSE),
    (Signe("K"), textes::A_REEL),
    (Signe("T"), textes::A_DATE),
    (
        Signe(if cfg!(target_os = "macos") {
            "Cmd S, O"
        } else {
            "Ctrl S, O"
        }),
        textes::A_SAUVER,
    ),
    (Signe("G"), textes::A_SCENE),
    (Signe("N"), textes::A_DEPART),
    (Signe("P"), textes::A_IMAGE),
    (Signe("Y"), textes::A_FILMER),
    (Signe("V"), textes::A_NOTER),
    (Mot(textes::T_ENTREE), textes::A_TARS),
    (Signe("U"), textes::A_CADRAN),
    (Signe("I  M  F11"), textes::A_MASQUER),
    (Mot(textes::T_ECHAP), textes::A_ACCUEIL),
    (Signe("H"), textes::A_FERMER),
];

/// Lignes de l'aide, avec les lettres du clavier de la personne.
fn lignes_d_aide(l: Langue, lettres: &Lettres) -> Vec<(String, &'static str)> {
    AIDE.iter()
        .map(|(t, effet)| {
            let t = match t {
                Signe(s) => s,
                Mot(m) => m.dire(l),
            };
            (lettres.placer(l, t), effet.dire(l))
        })
        .collect()
}

/// Ce que la fenêtre ajoute au tableau de la partie.
#[derive(Clone, Debug, Default)]
pub struct Contexte {
    pub langue: Langue,
    pub lettres: Lettres,
    /// Part faite d'un chargement.
    pub chargement: Option<f32>,
    pub message: Option<String>,
    pub test: Option<Bandeau>,
    pub saisie: Option<Saisie>,
    pub aide: bool,
    /// Lignes de l'accueil, et rang de la choisie. Il passe sous l'aide et les réglages.
    pub accueil: Option<(Vec<String>, usize)>,
    /// Panneau des réglages ouvert : lignes, et rang de la choisie.
    pub reglages: Option<(Vec<(&'static str, String)>, usize)>,
    pub masquee: bool,
    pub mesures: Option<Vec<String>>,
    /// Où l'on est, et la vitesse vers l'est, le nord et le haut [m/s].
    pub cadran: Option<(Vol, Vec3)>,
    /// Altitude au-dessus du corps le plus proche [m], cadran montré ou non.
    pub cadran_altitude: f64,
    /// Durée du film en cours [s].
    pub film: Option<f64>,
    /// Rappel de la touche d'aide, au début.
    pub rappel: bool,
}

impl Contexte {
    /// Le rappel des touches partage le bas de l'image avec les panneaux : il leur laisse la place.
    fn rappel_se_voit(&self) -> bool {
        self.rappel && !self.masquee && !self.aide && self.accueil.is_none() && self.reglages.is_none()
    }
}

/// Ce qui s'écrit en ce moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saisie {
    Date(String),
    Tars(String),
}

/// Test en cours, expliqué à qui regarde l'écran.
#[derive(Clone, Debug, Default)]
pub struct Bandeau {
    pub titre: String,
    /// Rang de l'étape et leur nombre.
    pub rang: (usize, usize),
    pub fait: String,
    pub voir: String,
    /// Temps écoulé et durée estimée [s].
    pub ecoule: f64,
    pub duree: f64,
    /// Avancée d'une étape répétitive.
    pub detail: Option<String>,
}

/// Instant d'un test, tel qu'on le cite : « 1:07,3 ».
pub fn chrono(s: f64) -> String {
    let dixiemes = (s.max(0.0) * 10.0) as u64;
    format!("{}:{:02},{}", dixiemes / 600, dixiemes / 10 % 60, dixiemes % 10)
}

/// « 40 minutes », « 5 heures » : de quoi décider, pas une promesse.
pub fn duree_ronde(l: Langue, s: f64) -> String {
    match (s.max(0.0) / 60.0) as u64 {
        0 | 1 => textes::UNE_MINUTE.dire(l).into(),
        m @ 2..=119 => textes::DES_MINUTES.avec(l, [&m]),
        m => textes::DES_HEURES.avec(l, [&(m / 60)]),
    }
}

/// Coupe un texte en lignes de cette largeur au plus.
fn lignes(plume: &Plume, corps: f32, texte: &str, largeur: f32) -> Vec<String> {
    let mut l: Vec<String> = Vec::new();
    for mot in texte.split_whitespace() {
        match l.last_mut() {
            Some(d) if plume.largeur(Police::Texte, corps, &format!("{d} {mot}")) <= largeur => {
                d.push(' ');
                d.push_str(mot);
            }
            _ => l.push(mot.into()),
        }
    }
    l
}

/// Bande en haut de l'image. Rend sa hauteur.
fn bandeau(p: &mut Page, plume: &Plume, (l, b): (Langue, &Bandeau), taille: (f32, f32), e: f32) -> f32 {
    let marge = 28.0 * e;
    let temps = format!("{} / {}", chrono(b.ecoule), chrono(b.duree.max(b.ecoule)));
    let w = plume.largeur(Police::Chasse, 22.0 * e, &temps);
    let largeur = (taille.0 - 3.0 * marge - w).max(120.0 * e);
    let mut textes = Vec::new();
    let detail = b.detail.as_ref().map_or(String::new(), |d| format!(" ({d})"));
    for (corps, texte, couleur) in [
        (12.0, textes::TEST.avec(l, [&b.titre, &b.rang.0, &b.rang.1]), DOUX),
        (17.0, format!("{}{detail}", b.fait), CLAIR),
        (15.0, textes::A_VOIR.avec(l, [&b.voir]), ALERTE),
    ] {
        for l in lignes(plume, corps * e, &texte, largeur) {
            textes.push((corps, l, couleur));
        }
    }
    let hauteur = 22.0 * e + textes.iter().map(|t| t.0 * 1.4 * e).sum::<f32>();
    p.remplir([0.0, 0.0, taille.0, hauteur], [0.02, 0.03, 0.05, 0.86]);
    let mut y = 8.0 * e;
    for (corps, texte, couleur) in textes {
        y += corps * 1.4 * e;
        p.ecrire(
            Police::Texte,
            corps * e,
            (marge, y - corps * 0.3 * e),
            texte,
            couleur,
        );
    }
    let droite = taille.0 - marge - w;
    p.ecrire(Police::Chasse, 22.0 * e, (droite, 32.0 * e), temps, CLAIR);
    p.ecrire(
        Police::Texte,
        12.0 * e,
        (droite, 52.0 * e),
        textes::SIGNALER.dire(l),
        DOUX,
    );
    let part = (b.ecoule / b.duree.max(b.ecoule).max(1e-3)) as f32;
    p.remplir([0.0, hauteur, taille.0, 3.0 * e], [1.0, 1.0, 1.0, 0.15]);
    p.remplir([0.0, hauteur, taille.0 * part, 3.0 * e], ALERTE);
    hauteur + 3.0 * e
}

/// En dessous [m], le cadran donne aussi la hauteur au-dessus du sol : sur un relief, l'altitude ne dit plus si l'on va le toucher.
const PRES_DU_SOL: f64 = 20e3;

pub fn longueur(l: Langue, m: f64) -> String {
    let km = m / 1000.0;
    if m.abs() < 9.95 {
        format!("{} m", nombre(l, m, 1))
    } else if m.abs() < 9999.5 {
        format!("{} m", nombre(l, m, 0))
    } else if km.abs() < 99.95 {
        format!("{} km", nombre(l, km, 1))
    } else if km.abs() < 1e6 {
        format!("{} km", nombre(l, km, 0))
    } else {
        textes::MILLIONS_DE_KM.avec(l, [&nombre(l, km / 1e6, 2)])
    }
}

pub fn vitesse(l: Langue, v: f64) -> String {
    let (n, unite) = match v {
        v if (v - 1.0).abs() < 1e-9 => return textes::TEMPS_REEL.dire(l).into(),
        v if v < 60.0 => {
            let n = nombre(l, v, usize::from(v.fract() != 0.0));
            return textes::FOIS_LE_TEMPS_REEL.avec(l, [&n]);
        }
        v if v < 3600.0 => (v / 60.0, textes::MINUTES_COURT),
        v if v < 86_400.0 => (v / 3600.0, textes::HEURES_COURT),
        v => {
            let n = v / 86_400.0;
            (n, accorder(l, n, textes::UN_JOUR, textes::DES_JOURS))
        }
    };
    let n = nombre(l, n, usize::from((n - n.round()).abs() > 0.05));
    textes::PAR_SECONDE.avec(l, [&n, &unite.dire(l)])
}

pub fn date(l: Langue, t: &Tableau) -> (String, String) {
    let ([a, m, j, h, min, s], _) = t.date.champs();
    let jour = kerr_langue::jour(l, i64::from(a), m as usize, j as u32);
    (jour, format!("{h:02}:{min:02}:{s:02}"))
}

/// Place d'un corps sur l'image et rayon apparent [points]. `None` : derrière la caméra.
pub fn place(c: &Cliche, i: usize, taille: (f32, f32)) -> Option<(f32, f32, f32)> {
    let v = &c.corps[i];
    let p = c.axes.appliquer(v.vers);
    if p.z >= 0.0 {
        return None;
    }
    let f = f64::from(taille.1) * 0.5 / kerr_mesures::math::tan(c.champ * 0.5);
    let k = f / -p.z;
    let d = v.vers.norme();
    let r = f * kerr_mesures::math::tan(kerr_mesures::math::asin((v.rayons.0 / d).min(0.999_999)));
    Some((
        taille.0 * 0.5 + (p.x * k) as f32,
        taille.1 * 0.5 - (p.y * k) as f32,
        r as f32,
    ))
}

/// Un corps plus proche recouvre-t-il le centre de celui-ci ?
pub fn cache(c: &Cliche, i: usize) -> bool {
    let v = c.corps[i].vers;
    let d = v.norme();
    c.corps.iter().enumerate().any(|(j, o)| {
        let e = o.vers.norme();
        j != i
            && e < d
            && (v * (1.0 / d)).vectoriel(o.vers * (1.0 / e)).norme() < o.rayons.0 / e
            && v.scalaire(o.vers) > 0.0
    })
}

/// Corps sous le pointeur : le plus proche dont le disque ou l'étiquette contient ce point.
pub fn sous(c: &Cliche, taille: (f32, f32), (x, y): (f32, f32), marge: f32) -> Option<usize> {
    let mut trouves: Vec<usize> = (0..c.corps.len())
        .filter(|&i| {
            !cache(c, i)
                && place(c, i, taille).is_some_and(|(px, py, r)| (px - x).hypot(py - y) < r.max(marge))
        })
        .collect();
    trouves.sort_by(|a, b| c.corps[*a].vers.norme().total_cmp(&c.corps[*b].vers.norme()));
    trouves.first().copied()
}

/// `e` : points de l'image par point d'interface.
pub fn composer(
    plume: &Plume,
    t: &Tableau,
    c: &Cliche,
    noms: &[String],
    x: &Contexte,
    taille: (f32, f32),
    e: f32,
) -> Page {
    let mut p = Page::default();
    let l = x.langue;
    let marge = 28.0 * e;
    let haut = x
        .test
        .as_ref()
        .map_or(0.0, |b| bandeau(&mut p, plume, (l, b), taille, e));
    if let Some(lignes) = &x.mesures {
        for (i, ligne) in lignes.iter().enumerate() {
            let w = plume.largeur(Police::Chasse, 11.0 * e, ligne);
            let y = haut + marge + (i as f32 + 0.8) * 16.0 * e;
            p.ecrire(Police::Chasse, 11.0 * e, (taille.0 - marge - w, y), ligne, DOUX);
        }
    }
    if let Some((lignes, choisie)) = &x.accueil {
        accueil(&mut p, plume, t.titre.dire(l), taille, e, (lignes, *choisie));
        // Un test s'explique toujours par-dessus.
        if let Some(b) = &x.test {
            bandeau(&mut p, plume, (l, b), taille, e);
        }
    } else if !x.masquee {
        etiquettes(&mut p, c, noms, taille, e);
        let cadran = x.cadran.as_ref().filter(|(v, _)| v.altitude < CADRAN_MAX);
        tableau(&mut p, plume, (l, t, cadran), (marge, haut, taille.1), e);
        if let Some((v, _)) = cadran {
            // Le témoin du film garde sa place, au-dessus.
            let y = haut + if x.film.is_some() { 52.0 * e } else { 14.0 * e };
            boussole(&mut p, plume, l, v.cap, (taille.0 * 0.5, y), e);
        }
    }
    if let Some(part) = x.chargement {
        let (large, y) = (220.0 * e, taille.1 * 0.5);
        let gauche = (taille.0 - large) * 0.5;
        p.ecrire(
            Police::Texte,
            14.0 * e,
            (gauche, y - 14.0 * e),
            textes::PREPARATION.dire(l),
            DOUX,
        );
        p.remplir([gauche, y, large, 2.0 * e], [1.0, 1.0, 1.0, 0.15]);
        p.remplir([gauche, y, large * part.clamp(0.0, 1.0), 2.0 * e], CLAIR);
    }
    if let Some((lignes, choisie)) = &x.reglages {
        reglages(&mut p, plume, taille, e, (l, lignes, *choisie));
    }
    if x.aide {
        aide(&mut p, plume, taille, e, &lignes_d_aide(l, &x.lettres));
    } else if x.rappel_se_voit() {
        let texte = x.lettres.placer(l, textes::RAPPEL.dire(l));
        let w = plume.largeur(Police::Texte, 13.0 * e, &texte);
        p.ecrire(
            Police::Texte,
            13.0 * e,
            (taille.0 - marge - w, taille.1 - marge),
            texte,
            DISCRET,
        );
    }
    if let Some(s) = x.film {
        let texte = textes::FILM_EN_COURS.avec(l, [&chrono(s)]);
        let (w, c) = (plume.largeur(Police::Chasse, 14.0 * e, &texte), 12.0 * e);
        let (x0, y0) = ((taille.0 - w - c) * 0.5, haut + 12.0 * e);
        p.remplir([x0 - 12.0 * e, y0, w + c + 30.0 * e, 28.0 * e], VOILE);
        p.remplir([x0, y0 + 9.0 * e, 10.0 * e, 10.0 * e], [0.95, 0.20, 0.16, 1.0]);
        p.ecrire(
            Police::Chasse,
            14.0 * e,
            (x0 + c + 6.0 * e, y0 + 19.0 * e),
            texte,
            CLAIR,
        );
    }
    let bas = taille.1 - 64.0 * e;
    // À côté du panneau des réglages, pas dessus.
    let libre = taille.0 - if x.reglages.is_some() { 424.0 * e } else { 0.0 };
    if let Some(Saisie::Tars(s)) = &x.saisie {
        let texte = textes::T_INVITE.avec(l, [s]);
        // Une longue phrase se resserre au lieu de sortir de l'écran.
        let corps =
            18.0 * e * ((taille.0 - 80.0 * e) / plume.largeur(Police::Texte, 18.0 * e, &texte)).min(1.0);
        let w = plume
            .largeur(Police::Texte, corps, &texte)
            .max((460.0 * e).min(taille.0 - 60.0 * e));
        let gauche = (taille.0 - w) * 0.5;
        p.remplir([gauche - 18.0 * e, bas - 26.0 * e, w + 36.0 * e, 58.0 * e], VOILE);
        p.ecrire(Police::Texte, corps, (gauche, bas), texte, CLAIR);
        p.ecrire(
            Police::Texte,
            11.0 * e,
            (gauche, bas + 20.0 * e),
            textes::T_AIDE_SAISIE.dire(l),
            DISCRET,
        );
    } else if let Some(Saisie::Date(s)) = &x.saisie {
        let texte = textes::DATE_UTC.avec(l, [s]);
        let w = plume.largeur(Police::Chasse, 18.0 * e, &texte);
        let gauche = (taille.0 - w) * 0.5;
        p.remplir([gauche - 18.0 * e, bas - 26.0 * e, w + 36.0 * e, 58.0 * e], VOILE);
        p.ecrire(Police::Chasse, 18.0 * e, (gauche, bas), texte, CLAIR);
        p.ecrire(
            Police::Texte,
            11.0 * e,
            (gauche, bas + 20.0 * e),
            textes::VALIDER_ANNULER.dire(l),
            DISCRET,
        );
    } else if let Some(m) = &x.message {
        let morceaux = lignes(plume, 14.0 * e, m, (libre - 60.0 * e).min(760.0 * e));
        let w = morceaux
            .iter()
            .map(|t| plume.largeur(Police::Texte, 14.0 * e, t))
            .fold(0.0, f32::max);
        let gauche = ((libre - w) * 0.5).max(14.0 * e);
        let haut = bas - 20.0 * e * (morceaux.len() as f32 - 1.0);
        let h = bas - haut + 32.0 * e;
        p.remplir([gauche - 14.0 * e, haut - 20.0 * e, w + 28.0 * e, h], VOILE);
        for (i, t) in morceaux.into_iter().enumerate() {
            p.ecrire(
                Police::Texte,
                14.0 * e,
                (gauche, haut + i as f32 * 20.0 * e),
                t,
                ALERTE,
            );
        }
    }
    p
}

fn tableau(
    p: &mut Page,
    plume: &Plume,
    (l, t, cadran): (Langue, &Tableau, Option<&(Vol, Vec3)>),
    (marge, haut, hauteur): (f32, f32, f32),
    e: f32,
) {
    let (jour, heure) = date(l, t);
    let mut y = haut + marge + 10.0 * e;
    p.ecrire(Police::Texte, 12.0 * e, (marge, y), t.titre.dire(l), DISCRET);
    y += 30.0 * e;
    p.ecrire(Police::Texte, 24.0 * e, (marge, y), &jour, CLAIR);
    y += 26.0 * e;
    p.ecrire(Police::Texte, 18.0 * e, (marge, y), &heure, CLAIR);
    let w = plume.largeur(Police::Texte, 18.0 * e, &heure);
    p.ecrire(Police::Texte, 11.0 * e, (marge + w + 8.0 * e, y), "UTC", DISCRET);
    y += 22.0 * e;
    let (texte, couleur) = match (t.bute, t.pause) {
        (true, _) => (textes::FIN_DES_DATES.dire(l).to_owned(), ALERTE),
        (_, true) => (textes::EN_PAUSE.dire(l).to_owned(), ALERTE),
        _ => (vitesse(l, t.vitesse), DOUX),
    };
    p.ecrire(Police::Texte, 13.0 * e, (marge, y), texte, couleur);
    if t.qualite == QualiteUtc::Extrapolee {
        y += 18.0 * e;
        p.ecrire(
            Police::Texte,
            11.0 * e,
            (marge, y),
            textes::SECONDES_INCONNUES.dire(l),
            DISCRET,
        );
    }

    let mut lignes = Vec::new();
    if t.cible == t.ancre {
        lignes.push((14.0, textes::ALTITUDE.avec(l, [&longueur(l, t.altitude)]), DOUX));
        if let Some(h) = t.hauteur.filter(|h| *h < PRES_DU_SOL) {
            lignes.push((14.0, textes::DU_SOL.avec(l, [&longueur(l, h)]), DOUX));
        }
    } else {
        lignes.push((
            14.0,
            textes::DEPUIS.avec(l, [&avec_article(l, t.ancre.dire(l)), &longueur(l, t.distance)]),
            DOUX,
        ));
    }
    if let Some((v, allure)) = cadran {
        lignes.push((14.0, mouvement(l, *allure), DOUX));
        lignes.push((14.0, lieu(l, v.latitude, v.longitude), DOUX));
    }
    let suivi = if t.solidaire {
        textes::TOURNE_AVEC_LE_CORPS
    } else {
        textes::FACE_AUX_ETOILES
    };
    let champ = nombre(l, t.champ, if t.champ < 10.0 { 2 } else { 0 });
    let mut detail = textes::CHAMP.avec(l, [&champ, &suivi.dire(l)]);
    if t.correction.abs() > 0.05 {
        let signe = if t.correction > 0.0 { "+" } else { "" };
        detail += &textes::EXPOSITION.avec(l, [&format_args!("{signe}{}", nombre(l, t.correction, 1))]);
    }
    lignes.push((12.0, detail, DISCRET));
    let mut y = hauteur - marge - 18.0 * e * (lignes.len() as f32);
    p.ecrire(Police::Texte, 24.0 * e, (marge, y), t.cible.dire(l), CLAIR);
    y += 4.0 * e;
    for (corps, texte, couleur) in lignes {
        y += 18.0 * e;
        p.ecrire(Police::Texte, corps * e, (marge, y), texte, couleur);
    }
}

/// Plus haut [m], le cap et la vitesse par rapport au sol ne disent plus rien d'utile.
const CADRAN_MAX: f64 = 200e3;

/// « Vitesse 320 km/h, monte à 12 m/s ».
pub fn mouvement(l: Langue, v: Vec3) -> String {
    let sol = kerr_mesures::math::hypot(v.x, v.y);
    let dire = |v: f64| {
        let kmh = 3.6 * v;
        if kmh < 20_000.0 {
            // Près de l'arrêt, le dernier chiffre tremblerait pour rien.
            format!("{} km/h", nombre(l, if kmh < 0.5 { 0.0 } else { kmh }, 0))
        } else {
            format!("{} km/s", nombre(l, v / 1000.0, 1))
        }
    };
    let mut t = textes::VITESSE.avec(l, [&dire(sol)]);
    let monte = v.z.abs();
    if monte >= 0.5 {
        let quoi = if v.z > 0.0 { textes::MONTE } else { textes::DESCEND };
        let combien = if monte < 1000.0 {
            format!("{} m/s", nombre(l, monte, 0))
        } else {
            format!("{} km/s", nombre(l, monte / 1000.0, 1))
        };
        t += &quoi.avec(l, [&combien]);
    }
    t
}

/// « 43,1023° N   6,0201° E » : dix mètres près.
pub fn lieu(l: Langue, latitude: f64, longitude: f64) -> String {
    let cote = |v: f64, plus: Texte, moins: Texte| {
        let signe = if v < 0.0 { moins } else { plus };
        format!("{}° {}", nombre(l, v.abs(), 4), signe.dire(l))
    };
    format!(
        "{}   {}",
        cote(latitude, textes::NORD, textes::SUD),
        cote(longitude, textes::EST, textes::OUEST)
    )
}

/// Ce que porte la boussole à cette direction [degrés] : un point cardinal, un nombre tous les trente, sinon rien.
fn graduation(l: Langue, d: i32) -> Option<String> {
    match d.rem_euclid(360) {
        0 => Some(textes::NORD.dire(l).into()),
        90 => Some(textes::EST.dire(l).into()),
        180 => Some(textes::SUD.dire(l).into()),
        270 => Some(textes::OUEST.dire(l).into()),
        d if d % 30 == 0 => Some(d.to_string()),
        _ => None,
    }
}

/// Une règle de quatre-vingt-dix degrés qui défile, effacée vers ses bouts, et le cap dessous.
fn boussole(p: &mut Page, plume: &Plume, l: Langue, cap: f64, (x, y): (f32, f32), e: f32) {
    const DEMI: f64 = 45.0;
    let pas = 4.4 * e;
    let premier = ((cap - DEMI) / 5.0).ceil() as i32;
    for i in premier..=((cap + DEMI) / 5.0).floor() as i32 {
        let d = 5 * i;
        let ecart = f64::from(d) - cap;
        let part = 1.0 - (ecart / DEMI).abs() as f32;
        let voir = (2.5 * part).min(1.0);
        let gauche = x + ecart as f32 * pas;
        let nom = graduation(l, d);
        let h = if d % 10 == 0 { 9.0 * e } else { 5.0 * e };
        p.remplir(
            [gauche - 1.5 * e, y, 3.0 * e, h + 1.0 * e],
            [0.0, 0.0, 0.0, 0.35 * voir],
        );
        p.remplir([gauche - 0.5 * e, y, 1.0 * e, h], [0.93, 0.95, 0.98, voir]);
        if let Some(nom) = nom {
            let w = plume.largeur(Police::Texte, 12.0 * e, &nom);
            let c = [DOUX[0], DOUX[1], DOUX[2], voir];
            p.ecrire(Police::Texte, 12.0 * e, (gauche - 0.5 * w, y + 23.0 * e), nom, c);
        }
    }
    // Le repère, puis le cap exact : 360 se dit 0.
    p.remplir([x - 1.0 * e, y - 5.0 * e, 2.0 * e, 17.0 * e], ALERTE);
    let t = format!("{:03}°", cap.round() as i32 % 360);
    let w = plume.largeur(Police::Chasse, 15.0 * e, &t);
    p.ecrire(Police::Chasse, 15.0 * e, (x - 0.5 * w, y + 43.0 * e), t, CLAIR);
}

/// Nom des corps trop petits pour être reconnus.
fn etiquettes(p: &mut Page, c: &Cliche, noms: &[String], taille: (f32, f32), e: f32) {
    for (i, nom) in noms.iter().enumerate().take(c.corps.len()) {
        let Some((x, y, r)) = place(c, i, taille) else {
            continue;
        };
        let dehors = x < 0.0 || y < 0.0 || x > taille.0 || y > taille.1;
        if dehors || r > taille.1 * 0.06 || cache(c, i) {
            continue;
        }
        let depart = r + 7.0 * e;
        p.remplir([x + depart, y - 0.5 * e, 16.0 * e, 1.0 * e], DISCRET);
        p.ecrire(
            Police::Texte,
            13.0 * e,
            (x + depart + 22.0 * e, y + 4.5 * e),
            nom,
            DOUX,
        );
    }
}

/// À droite, sans fond qui cache la scène : on règle en regardant l'effet.
/// Écart entre deux lignes d'une liste : le sien, ou moins pour qu'elle tienne dans cette hauteur.
fn serrer(n: usize, ecart: f32, hauteur: f32) -> f32 {
    ecart.min(hauteur / n.max(1) as f32)
}

fn reglages(
    p: &mut Page,
    plume: &Plume,
    taille: (f32, f32),
    e: f32,
    (langue, lignes, choisie): (Langue, &[(&'static str, String)], usize),
) {
    let ecart = serrer(lignes.len(), 26.0 * e, taille.1 - 190.0 * e);
    let corps = 14.0 / 26.0 * ecart;
    let (l, h) = (400.0 * e, lignes.len() as f32 * ecart + 66.0 * e);
    let (x, y) = (taille.0 - l - 24.0 * e, ((taille.1 - h) * 0.5).max(110.0 * e));
    p.remplir([x, y, l, h], [0.02, 0.03, 0.05, 0.80]);
    for (i, (nom, valeur)) in lignes.iter().enumerate() {
        let ligne = y + 32.0 * e + i as f32 * ecart;
        if i == choisie {
            p.remplir([x, ligne - 0.7 * ecart, l, ecart], [1.0, 1.0, 1.0, 0.12]);
        }
        let teinte = if i == choisie { CLAIR } else { DOUX };
        p.ecrire(Police::Texte, corps, (x + 20.0 * e, ligne), *nom, teinte);
        let w = plume.largeur(Police::Texte, corps, valeur);
        p.ecrire(
            Police::Texte,
            corps,
            (x + l - 20.0 * e - w, ligne),
            valeur.as_str(),
            teinte,
        );
    }
    p.ecrire(
        Police::Texte,
        12.0 * e,
        (x + 20.0 * e, y + h - 14.0 * e),
        textes::REGLAGES_PIED.dire(langue),
        DISCRET,
    );
}

/// Place des lignes de l'accueil : marge de gauche, milieu de la première, écart, largeur.
fn places_de_l_accueil(n: usize, taille: (f32, f32), e: f32) -> (f32, f32, f32, f32) {
    let haut = (taille.1 * 0.36).max(190.0 * e);
    let ecart = ((taille.1 - haut - 50.0 * e) / n.max(1) as f32).min(40.0 * e);
    (56.0 * e, haut, ecart, (460.0 * e).min(taille.0))
}

/// Ligne de l'accueil sous le pointeur.
pub fn ligne_de_l_accueil(n: usize, taille: (f32, f32), e: f32, (x, y): (f32, f32)) -> Option<usize> {
    let (_, haut, ecart, largeur) = places_de_l_accueil(n, taille, e);
    let rang = (y - haut) / ecart + 0.5;
    (x >= 0.0 && x < largeur && rang >= 0.0 && rang < n as f32).then_some(rang as usize)
}

fn accueil(
    p: &mut Page,
    plume: &Plume,
    scene: &str,
    taille: (f32, f32),
    e: f32,
    (lignes, choisie): (&[String], usize),
) {
    let (x, haut, ecart, largeur) = places_de_l_accueil(lignes.len(), taille, e);
    // Le voile s'efface vers la droite : aucun bord ne coupe le monde.
    const BANDES: u16 = 24;
    let (plein, bande) = (0.6 * largeur, 0.8 * largeur / f32::from(BANDES));
    p.remplir([0.0, 0.0, plein, taille.1], [0.02, 0.03, 0.05, 0.72]);
    for i in 0..BANDES {
        let part = 1.0 - (f32::from(i) + 0.5) / f32::from(BANDES);
        let gauche = plein + f32::from(i) * bande;
        let voile = 0.72 * part * part * (3.0 - 2.0 * part);
        p.remplir([gauche, 0.0, bande, taille.1], [0.02, 0.03, 0.05, voile]);
    }
    p.ecrire(
        Police::Texte,
        46.0 * e,
        (x - 2.0 * e, haut - 72.0 * e),
        "Kerr",
        CLAIR,
    );
    p.ecrire(Police::Texte, 14.0 * e, (x, haut - 48.0 * e), scene, DISCRET);
    for (i, l) in lignes.iter().enumerate() {
        let milieu = haut + i as f32 * ecart;
        // Une longue ligne se resserre au lieu de sortir du panneau.
        let corps = (ecart * 0.5)
            .min(ecart * 0.5 * (largeur - 1.5 * x) / plume.largeur(Police::Texte, ecart * 0.5, l).max(1.0));
        if i == choisie {
            p.remplir([0.0, milieu - 0.5 * ecart, largeur, ecart], [1.0, 1.0, 1.0, 0.12]);
            p.remplir([0.0, milieu - 0.5 * ecart, 4.0 * e, ecart], ALERTE);
        }
        let teinte = if i == choisie { CLAIR } else { DOUX };
        p.ecrire(
            Police::Texte,
            corps,
            (x, milieu + 0.35 * corps),
            l.as_str(),
            teinte,
        );
    }
}

fn aide(p: &mut Page, plume: &Plume, taille: (f32, f32), e: f32, lignes: &[(String, &str)]) {
    let ecart = serrer(lignes.len(), 22.0 * e, taille.1 - 60.0 * e);
    let corps = 13.0 / 22.0 * ecart;
    let gauche = lignes
        .iter()
        .map(|a| plume.largeur(Police::Texte, corps, &a.0))
        .fold(0.0, f32::max);
    let droite = lignes
        .iter()
        .map(|a| plume.largeur(Police::Texte, corps, a.1))
        .fold(0.0, f32::max);
    let (l, h) = (gauche + droite + 76.0 * e, lignes.len() as f32 * ecart + 44.0 * e);
    let (x, y) = ((taille.0 - l) * 0.5, (taille.1 - h) * 0.5);
    p.remplir([x, y, l, h], [0.02, 0.03, 0.05, 0.88]);
    for (i, (touche, effet)) in lignes.iter().enumerate() {
        let ligne = y + 38.0 * e + i as f32 * ecart;
        p.ecrire(
            Police::Texte,
            corps,
            (x + 26.0 * e, ligne),
            touche.as_str(),
            CLAIR,
        );
        p.ecrire(Police::Texte, corps, (x + gauche + 50.0 * e, ligne), *effet, DOUX);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use Langue::{Anglais, Francais};

    #[test]
    fn longueurs_lisibles() {
        for (m, fr, en) in [
            (1.7, "1,7 m", "1.7 m"),
            (-2140.3, "−2 140 m", "−2,140 m"),
            (9.96, "10 m", "10 m"),
            (9999.6, "10,0 km", "10.0 km"),
            (99_960.0, "100 km", "100 km"),
            (3.844e8, "384 400 km", "384,400 km"),
            (1.496e11, "149,60 millions de km", "149.60 million km"),
        ] {
            assert_eq!(longueur(Francais, m), fr);
            assert_eq!(longueur(Anglais, m), en);
        }
    }

    #[test]
    fn le_cadran_se_lit() {
        let v = Vec3::new;
        for (vitesse, fr, en) in [
            (v(0.05, 0.0, -0.2), "Vitesse 0 km/h", "Speed 0 km/h"),
            (v(30.0, 40.0, 0.0), "Vitesse 180 km/h", "Speed 180 km/h"),
            (
                v(0.0, -300.0, -12.4),
                "Vitesse 1 080 km/h, descend à 12 m/s",
                "Speed 1,080 km/h, descending at 12 m/s",
            ),
            (
                v(7800.0, 0.0, 2500.0),
                "Vitesse 7,8 km/s, monte à 2,5 km/s",
                "Speed 7.8 km/s, climbing at 2.5 km/s",
            ),
        ] {
            assert_eq!(mouvement(Francais, vitesse), fr);
            assert_eq!(mouvement(Anglais, vitesse), en);
        }
        assert_eq!(lieu(Francais, 43.10234, 6.0201), "43,1023° N   6,0201° E");
        assert_eq!(lieu(Anglais, -33.9, -70.5), "33.9000° S   70.5000° W");
        let nom = |d| graduation(Francais, d);
        assert_eq!(
            (nom(0), nom(-90), nom(390)),
            (Some("N".into()), Some("O".into()), Some("30".into()))
        );
        assert_eq!((nom(360), nom(45)), (Some("N".into()), None));
        assert_eq!(graduation(Anglais, 270), Some("W".into()));
    }

    #[test]
    fn durees_rondes() {
        for (s, t) in [
            (0.0, "une minute environ"),
            (150.0, "2 minutes environ"),
            (7199.0, "119 minutes environ"),
            (18_500.0, "5 heures environ"),
        ] {
            assert_eq!(duree_ronde(Francais, s), t);
        }
    }

    /// Dans une fenêtre de 640 × 480, les listes se resserrent. L'aide et les réglages en sortaient par le bas.
    #[test]
    fn une_longue_liste_tient_dans_une_petite_fenetre() {
        for (n, ecart, garde) in [(AIDE.len(), 22.0, 60.0), (21, 26.0, 190.0)] {
            let pas = serrer(n, ecart, 480.0 - garde);
            assert!(
                pas * n as f32 + garde <= 480.1 && pas > 11.0,
                "{n} lignes : {pas}"
            );
            assert_eq!(serrer(n, ecart, 2000.0), ecart);
        }
    }

    /// Chaque ligne se touche là où elle se dessine, dans une petite fenêtre comme dans une grande, et toutes tiennent à l'écran.
    #[test]
    fn l_accueil_se_touche_ou_il_se_dessine() {
        for (taille, e) in [
            ((640.0, 480.0), 1.0),
            ((1920.0, 1080.0), 2.0),
            ((3600.0, 2038.0), 2.0),
        ] {
            for n in [5, 8, 13] {
                let (x, haut, ecart, largeur) = places_de_l_accueil(n, taille, e);
                assert!(
                    haut + (n as f32 - 0.5) * ecart < taille.1 && ecart > 16.0 * e,
                    "{n} dans {taille:?}"
                );
                for i in 0..n {
                    let y = haut + i as f32 * ecart;
                    assert_eq!(ligne_de_l_accueil(n, taille, e, (x, y)), Some(i));
                }
                let dernier = haut + (n as f32 - 0.5) * ecart + 1.0;
                for hors in [(largeur + 1.0, haut), (x, haut - 0.5 * ecart - 1.0), (x, dernier)] {
                    assert_eq!(ligne_de_l_accueil(n, taille, e, hors), None);
                }
            }
        }
    }

    /// Dans les deux langues, chaque signe existe dans la police et chaque texte tient dans son panneau.
    #[test]
    fn tout_s_ecrit_et_tient_dans_les_deux_langues() {
        let police = |n: &str| {
            let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contenu/polices/").to_owned() + n;
            fontdue::Font::from_bytes(std::fs::read(f).unwrap(), fontdue::FontSettings::default()).unwrap()
        };
        let (texte, chasse) = (police("b612.ttf"), police("b612-mono.ttf"));
        let largeur = |corps: f32, t: &str| -> f32 {
            t.chars()
                .map(|c| texte.metrics(c, corps).advance_width.round())
                .sum()
        };
        for (nom, deux) in textes::TOUS {
            for c in deux.iter().flat_map(|t| t.chars()) {
                assert!(
                    texte.lookup_glyph_index(c) != 0 && chasse.lookup_glyph_index(c) != 0,
                    "{nom} : « {c} »"
                );
            }
        }
        for l in Langue::TOUTES {
            // Réglages : le nom, la plus longue valeur de sa ligne, et un écart entre les deux.
            let mut r = kerr_rendu::reglages::Reglages::default();
            for i in 0..r.lignes(l).len() {
                r.choisie = i;
                for plus in [false, true] {
                    for _ in 0..9 {
                        r.changer(plus);
                        let (nom, valeur) = &r.lignes(l)[i];
                        let w = largeur(14.0, nom) + largeur(14.0, valeur);
                        assert!(w < 400.0 - 40.0 - 16.0, "{nom} {valeur} : {w}");
                    }
                }
            }
            assert!(largeur(12.0, textes::REGLAGES_PIED.dire(l)) < 360.0);
            // Aide : la moitié d'un écran de 1 920 points suffit.
            let aide = lignes_d_aide(l, &Lettres::default());
            let colonne = |f: &dyn Fn(&(String, &str)) -> f32| aide.iter().map(f).fold(0.0, f32::max);
            let w = colonne(&|a| largeur(13.0, &a.0)) + colonne(&|a| largeur(13.0, a.1)) + 76.0;
            assert!(w < 720.0, "aide : {w}");
            assert!(aide.iter().all(|a| !a.0.contains('[')));
            // Un message tient dans une fenêtre de 960 points. Les exemples de TARS prennent plusieurs lignes.
            for (nom, deux) in textes::TOUS.iter().filter(|t| t.0 != "T_EXEMPLES") {
                let w = largeur(14.0, deux[l as usize]);
                assert!(w < 900.0, "{nom} : {w}");
            }
        }
    }

    /// KR-35 : une touche citée dans un message est celle de l'aide.
    #[test]
    fn un_message_cite_la_bonne_touche() {
        let touche = AIDE.iter().find_map(|(t, effet)| match t {
            Signe(s) if *effet == textes::A_DATE => Some(*s),
            _ => None,
        });
        let citee = format!("({})", touche.unwrap());
        for l in Langue::TOUTES {
            assert!(textes::FIN_DES_DATES.dire(l).ends_with(&citee), "{citee}");
        }
    }

    #[test]
    fn le_rappel_laisse_la_place_aux_panneaux() {
        let x = Contexte {
            rappel: true,
            ..Contexte::default()
        };
        assert!(x.rappel_se_voit());
        for cache in [
            Contexte {
                reglages: Some((Vec::new(), 0)),
                ..x.clone()
            },
            Contexte {
                accueil: Some((Vec::new(), 0)),
                ..x.clone()
            },
            Contexte {
                aide: true,
                ..x.clone()
            },
            Contexte { masquee: true, ..x },
        ] {
            assert!(!cache.rappel_se_voit(), "{cache:?}");
        }
    }

    #[test]
    fn instants_d_un_test() {
        for (s, t) in [
            (0.0, "0:00,0"),
            (7.36, "0:07,3"),
            (67.0, "1:07,0"),
            (3600.0, "60:00,0"),
            (-1.0, "0:00,0"),
        ] {
            assert_eq!(chrono(s), t);
        }
    }

    #[test]
    fn vitesses_lisibles() {
        for (v, t) in [
            (1.0, "temps réel"),
            (10.0, "10 fois le temps réel"),
            (0.5, "0,5 fois le temps réel"),
            (60.0, "1 min par seconde"),
            (3600.0, "1 h par seconde"),
            (86_400.0, "1 jour par seconde"),
            (604_800.0, "7 jours par seconde"),
            (1_000_000.0, "11,6 jours par seconde"),
        ] {
            assert_eq!(vitesse(Francais, v), t);
        }
        assert_eq!(vitesse(Anglais, 86_400.0), "1 day per second");
        assert_eq!(vitesse(Anglais, 1.5 * 86_400.0), "1.5 days per second");
    }
}
