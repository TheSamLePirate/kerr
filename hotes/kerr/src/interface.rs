//! Ce que l'écran dit : une page par image, composée depuis le tableau de la partie. Aucun état, aucune décision.

use kerr_jeu::partie::Tableau;
use kerr_mesures::temps::QualiteUtc;
use kerr_rendu::texte::{Couleur, Page, Plume, Police};
use kerr_vue::cliche::Cliche;

const CLAIR: Couleur = [0.93, 0.95, 0.98, 1.0];
// Le texte se lit sur l'espace noir comme sur un sol lunaire en plein soleil : clair, et cerné de sombre. La taille dit l'importance.
const DOUX: Couleur = [0.88, 0.92, 0.97, 1.0];
const DISCRET: Couleur = [0.78, 0.83, 0.89, 0.92];
const ALERTE: Couleur = [1.0, 0.72, 0.38, 1.0];
const VOILE: Couleur = [0.02, 0.03, 0.05, 0.78];

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

/// Touches, dans l'ordre de l'aide.
pub const AIDE: [(&str, &str); 27] = [
    (
        "Z Q S D",
        "avancer vers où l'on regarde, aller à gauche, reculer, à droite",
    ),
    ("E  A", "monter, descendre"),
    ("Flèches", "tourner le regard"),
    ("Maj", "tenue avec ces touches : quatre fois plus vite"),
    (
        "Glisser",
        "tourner autour du corps ; près du sol, tourner la tête",
    ),
    ("Clic droit", "glisser pour tourner la tête, à toute hauteur"),
    (
        "Tab",
        "la souris tourne le regard sans appuyer ; Tab ou Échap la rend",
    ),
    ("Molette", "approcher, reculer"),
    ("Clic sur un corps", "aller vers lui"),
    ("1 2 3", "aller vers la Terre, la Lune, le Soleil"),
    ("Alt + 1 2 3", "regarder ce corps sans bouger"),
    ("C", "corps suivant"),
    ("F", "tourner avec le corps, ou rester face aux étoiles"),
    ("X  W", "resserrer, élargir le champ"),
    ("+  −", "image plus claire, plus sombre"),
    ("R", "régler l'image : nuages, ombres, étoiles, qualité"),
    ("Espace", "pause"),
    ("L  J", "plus vite, moins vite"),
    ("K", "vitesse réelle"),
    ("T", "choisir la date"),
    (
        if cfg!(target_os = "macos") {
            "Cmd S, O"
        } else {
            "Ctrl S, O"
        },
        "sauvegarder, rouvrir",
    ),
    ("G", "scène suivante"),
    ("N", "revenir au départ de la scène"),
    ("P", "enregistrer l'image"),
    ("V", "noter cette vue et les 30 s d'avant : à coller dans le chat"),
    ("I  M  F11", "masquer les textes, mesures, plein écran"),
    ("H", "fermer cette aide"),
];

/// Ce que la fenêtre ajoute au tableau de la partie.
#[derive(Clone, Debug, Default)]
pub struct Contexte {
    /// Part faite d'un chargement.
    pub chargement: Option<f32>,
    pub message: Option<String>,
    pub test: Option<Bandeau>,
    /// Date en cours de saisie.
    pub saisie: Option<String>,
    pub aide: bool,
    /// Panneau des réglages ouvert : lignes, et rang de la choisie.
    pub reglages: Option<(Vec<(&'static str, String)>, usize)>,
    pub masquee: bool,
    pub mesures: Option<Vec<String>>,
    /// Rappel de la touche d'aide, au début.
    pub rappel: bool,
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
fn bandeau(p: &mut Page, plume: &Plume, b: &Bandeau, taille: (f32, f32), e: f32) -> f32 {
    let marge = 28.0 * e;
    let temps = format!("{} / {}", chrono(b.ecoule), chrono(b.duree.max(b.ecoule)));
    let w = plume.largeur(Police::Chasse, 22.0 * e, &temps);
    let largeur = (taille.0 - 3.0 * marge - w).max(120.0 * e);
    let mut textes = Vec::new();
    let detail = b.detail.as_ref().map_or(String::new(), |d| format!(" ({d})"));
    for (corps, texte, couleur) in [
        (
            12.0,
            format!("TEST · {} · étape {} sur {}", b.titre, b.rang.0, b.rang.1),
            DOUX,
        ),
        (17.0, format!("{}{detail}", b.fait), CLAIR),
        (15.0, format!("À voir : {}", b.voir), ALERTE),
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
        "B  signaler un problème",
        DOUX,
    );
    let part = (b.ecoule / b.duree.max(b.ecoule).max(1e-3)) as f32;
    p.remplir([0.0, hauteur, taille.0, 3.0 * e], [1.0, 1.0, 1.0, 0.15]);
    p.remplir([0.0, hauteur, taille.0 * part, 3.0 * e], ALERTE);
    hauteur + 3.0 * e
}

/// Nombre à la française : milliers séparés, `d` décimales, virgule.
pub fn nombre(v: f64, d: usize) -> String {
    let t = format!("{:.d$}", v.abs());
    let (entier, reste) = t.split_once('.').unwrap_or((&t, ""));
    let mut s = String::new();
    // Un zéro négatif après arrondi n'a pas de signe.
    if v < 0.0 && t.bytes().any(|b| (b'1'..=b'9').contains(&b)) {
        s.push('−');
    }
    for (i, c) in entier.chars().enumerate() {
        if i > 0 && (entier.len() - i).is_multiple_of(3) {
            s.push(' ');
        }
        s.push(c);
    }
    if !reste.is_empty() {
        s.push(',');
        s.push_str(reste);
    }
    s
}

/// En dessous [m], le cadran donne aussi la hauteur au-dessus du sol : sur un relief, l'altitude ne dit plus si l'on va le toucher.
const PRES_DU_SOL: f64 = 20e3;

pub fn longueur(m: f64) -> String {
    let km = m / 1000.0;
    if m.abs() < 9.95 {
        format!("{} m", nombre(m, 1))
    } else if m.abs() < 9999.5 {
        format!("{} m", nombre(m, 0))
    } else if km.abs() < 99.95 {
        format!("{} km", nombre(km, 1))
    } else if km.abs() < 1e6 {
        format!("{} km", nombre(km, 0))
    } else {
        format!("{} millions de km", nombre(km / 1e6, 2))
    }
}

pub fn vitesse(v: f64) -> String {
    let (n, unite) = match v {
        v if (v - 1.0).abs() < 1e-9 => return "temps réel".into(),
        v if v < 60.0 => return format!("{} fois le temps réel", nombre(v, usize::from(v.fract() != 0.0))),
        v if v < 3600.0 => (v / 60.0, "min"),
        v if v < 86_400.0 => (v / 3600.0, "h"),
        v => (v / 86_400.0, "jours"),
    };
    let unite = if unite == "jours" && n < 2.0 {
        "jour"
    } else {
        unite
    };
    format!(
        "{} {unite} par seconde",
        nombre(n, usize::from((n - n.round()).abs() > 0.05))
    )
}

pub fn date(t: &Tableau) -> (String, String) {
    let ([a, m, j, h, min, s], _) = t.date.champs();
    let mois = MOIS.get((m - 1) as usize).copied().unwrap_or("");
    let jour = if j == 1 { "1er".into() } else { j.to_string() };
    (format!("{jour} {mois} {a}"), format!("{h:02}:{min:02}:{s:02}"))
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
    let marge = 28.0 * e;
    let haut = x
        .test
        .as_ref()
        .map_or(0.0, |b| bandeau(&mut p, plume, b, taille, e));
    if let Some(l) = &x.mesures {
        for (i, ligne) in l.iter().enumerate() {
            let w = plume.largeur(Police::Chasse, 11.0 * e, ligne);
            let y = haut + marge + (i as f32 + 0.8) * 16.0 * e;
            p.ecrire(Police::Chasse, 11.0 * e, (taille.0 - marge - w, y), ligne, DOUX);
        }
    }
    if !x.masquee {
        etiquettes(&mut p, c, noms, taille, e);
        tableau(&mut p, plume, t, (marge, haut, taille.1), e);
    }
    if let Some(part) = x.chargement {
        let (l, y) = (220.0 * e, taille.1 * 0.5);
        let gauche = (taille.0 - l) * 0.5;
        p.ecrire(
            Police::Texte,
            14.0 * e,
            (gauche, y - 14.0 * e),
            "Préparation de la scène",
            DOUX,
        );
        p.remplir([gauche, y, l, 2.0 * e], [1.0, 1.0, 1.0, 0.15]);
        p.remplir([gauche, y, l * part.clamp(0.0, 1.0), 2.0 * e], CLAIR);
    }
    if let Some((lignes, choisie)) = &x.reglages {
        reglages(&mut p, plume, taille, e, lignes, *choisie);
    }
    if x.aide {
        aide(&mut p, plume, taille, e);
    } else if x.rappel && !x.masquee {
        let texte = "Z Q S D  avancer     Flèches  regarder     H  aide";
        let w = plume.largeur(Police::Texte, 13.0 * e, texte);
        p.ecrire(
            Police::Texte,
            13.0 * e,
            (taille.0 - marge - w, taille.1 - marge),
            texte,
            DISCRET,
        );
    }
    let bas = taille.1 - 64.0 * e;
    if let Some(s) = &x.saisie {
        let texte = format!("Date UTC   {s}_");
        let w = plume.largeur(Police::Chasse, 18.0 * e, &texte);
        let gauche = (taille.0 - w) * 0.5;
        p.remplir([gauche - 18.0 * e, bas - 26.0 * e, w + 36.0 * e, 58.0 * e], VOILE);
        p.ecrire(Police::Chasse, 18.0 * e, (gauche, bas), texte, CLAIR);
        p.ecrire(
            Police::Texte,
            11.0 * e,
            (gauche, bas + 20.0 * e),
            "Entrée pour valider, Échap pour annuler",
            DISCRET,
        );
    } else if let Some(m) = &x.message {
        let w = plume.largeur(Police::Texte, 14.0 * e, m);
        let gauche = (taille.0 - w) * 0.5;
        p.remplir([gauche - 14.0 * e, bas - 20.0 * e, w + 28.0 * e, 32.0 * e], VOILE);
        p.ecrire(Police::Texte, 14.0 * e, (gauche, bas), m, ALERTE);
    }
    p
}

fn tableau(p: &mut Page, plume: &Plume, t: &Tableau, (marge, haut, hauteur): (f32, f32, f32), e: f32) {
    let (jour, heure) = date(t);
    let mut y = haut + marge + 10.0 * e;
    p.ecrire(Police::Texte, 12.0 * e, (marge, y), &t.titre, DISCRET);
    y += 30.0 * e;
    p.ecrire(Police::Texte, 24.0 * e, (marge, y), &jour, CLAIR);
    y += 26.0 * e;
    p.ecrire(Police::Texte, 18.0 * e, (marge, y), &heure, CLAIR);
    let w = plume.largeur(Police::Texte, 18.0 * e, &heure);
    p.ecrire(Police::Texte, 11.0 * e, (marge + w + 8.0 * e, y), "UTC", DISCRET);
    y += 22.0 * e;
    let (texte, couleur) = match (t.bute, t.pause) {
        (true, _) => (
            "Fin des dates calculées : choisis une autre date (D)".to_owned(),
            ALERTE,
        ),
        (_, true) => ("En pause".to_owned(), ALERTE),
        _ => (vitesse(t.vitesse), DOUX),
    };
    p.ecrire(Police::Texte, 13.0 * e, (marge, y), texte, couleur);
    if t.qualite == QualiteUtc::Extrapolee {
        y += 18.0 * e;
        p.ecrire(
            Police::Texte,
            11.0 * e,
            (marge, y),
            "Secondes intercalaires futures inconnues",
            DISCRET,
        );
    }

    let mut lignes = Vec::new();
    if t.cible == t.ancre {
        lignes.push((14.0, format!("Altitude {}", longueur(t.altitude)), DOUX));
        if let Some(h) = t.hauteur.filter(|h| *h < PRES_DU_SOL) {
            lignes.push((14.0, format!("À {} du sol", longueur(h)), DOUX));
        }
    } else {
        lignes.push((
            14.0,
            format!("depuis {}, à {}", article(&t.ancre), longueur(t.distance)),
            DOUX,
        ));
    }
    let suivi = if t.solidaire {
        "tourne avec le corps"
    } else {
        "face aux étoiles"
    };
    let champ = nombre(t.champ, if t.champ < 10.0 { 2 } else { 0 });
    let mut detail = format!("Champ {champ}°, {suivi}");
    if t.correction.abs() > 0.05 {
        let signe = if t.correction > 0.0 { "+" } else { "" };
        detail += &format!(", exposition {signe}{}", nombre(t.correction, 1));
    }
    lignes.push((12.0, detail, DISCRET));
    let mut y = hauteur - marge - 18.0 * e * (lignes.len() as f32);
    p.ecrire(Police::Texte, 24.0 * e, (marge, y), &t.cible, CLAIR);
    y += 4.0 * e;
    for (corps, texte, couleur) in lignes {
        y += 18.0 * e;
        p.ecrire(Police::Texte, corps * e, (marge, y), texte, couleur);
    }
}

fn article(nom: &str) -> String {
    match nom {
        "Terre" | "Lune" => format!("la {nom}"),
        "Soleil" => format!("le {nom}"),
        _ => nom.to_owned(),
    }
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
fn reglages(
    p: &mut Page,
    plume: &Plume,
    taille: (f32, f32),
    e: f32,
    lignes: &[(&'static str, String)],
    choisie: usize,
) {
    let corps = 14.0 * e;
    let (l, h) = (400.0 * e, (lignes.len() as f32 * 26.0 + 66.0) * e);
    let (x, y) = (taille.0 - l - 24.0 * e, ((taille.1 - h) * 0.5).max(110.0 * e));
    p.remplir([x, y, l, h], [0.02, 0.03, 0.05, 0.80]);
    for (i, (nom, valeur)) in lignes.iter().enumerate() {
        let ligne = y + (32.0 + i as f32 * 26.0) * e;
        if i == choisie {
            p.remplir([x, ligne - 18.0 * e, l, 26.0 * e], [1.0, 1.0, 1.0, 0.12]);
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
        "flèches : choisir et changer     R : fermer",
        DISCRET,
    );
}

fn aide(p: &mut Page, plume: &Plume, taille: (f32, f32), e: f32) {
    let corps = 13.0 * e;
    let gauche = AIDE
        .iter()
        .map(|a| plume.largeur(Police::Texte, corps, a.0))
        .fold(0.0, f32::max);
    let droite = AIDE
        .iter()
        .map(|a| plume.largeur(Police::Texte, corps, a.1))
        .fold(0.0, f32::max);
    let (l, h) = (
        gauche + droite + 76.0 * e,
        (AIDE.len() as f32) * 22.0 * e + 44.0 * e,
    );
    let (x, y) = ((taille.0 - l) * 0.5, (taille.1 - h) * 0.5);
    p.remplir([x, y, l, h], [0.02, 0.03, 0.05, 0.88]);
    for (i, (touche, effet)) in AIDE.iter().enumerate() {
        let ligne = y + 38.0 * e + i as f32 * 22.0 * e;
        p.ecrire(Police::Texte, corps, (x + 26.0 * e, ligne), *touche, CLAIR);
        p.ecrire(Police::Texte, corps, (x + gauche + 50.0 * e, ligne), *effet, DOUX);
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn nombres_a_la_francaise() {
        for (v, d, t) in [
            (0.0, 0, "0"),
            (999.4, 0, "999"),
            (1000.0, 0, "1 000"),
            (384_400.0, 0, "384 400"),
            (-1234.56, 1, "−1 234,6"),
            (-0.01, 1, "0,0"),
            (12_345_678.0, 2, "12 345 678,00"),
        ] {
            assert_eq!(nombre(v, d), t);
        }
        for (m, t) in [
            (1.7, "1,7 m"),
            (-2140.3, "−2 140 m"),
            (9.96, "10 m"),
            (9999.6, "10,0 km"),
            (99_960.0, "100 km"),
        ] {
            assert_eq!(longueur(m), t);
        }
        assert_eq!(longueur(3.844e8), "384 400 km");
        assert_eq!(longueur(1.496e11), "149,60 millions de km");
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
            assert_eq!(vitesse(v), t);
        }
    }
}
