//! La grammaire. Une phrase se coupe en demandes, à « puis », « et », aux virgules ; chaque demande se lit mot à mot, dans l'une ou l'autre
//! langue, quelle que soit celle de l'écran.

use kerr_jeu::accueil::Depart;
use kerr_jeu::commande::Commande;
use kerr_langue::{Langue, Texte, Titre, textes};
use kerr_mesures::identite::Nom;
use kerr_mesures::temps::DateUtc;

use crate::lieux::{CORPS, LIEUX, titre};
use crate::{Incompris, ORDRES_MAX, Ordre, Question};

/// Hauteur où l'on arrive au-dessus d'un lieu quand la phrase n'en dit pas [m]. Seulement si l'on vient de plus haut.
const ARRIVEE: f64 = 15_000.0;

/// Mots qui n'ajoutent rien.
const VIDES: [&str; 62] = [
    "tars",
    "s",
    "il",
    "te",
    "vous",
    "plait",
    "stp",
    "svp",
    "peux",
    "pourrais",
    "tu",
    "veux",
    "voudrais",
    "je",
    "j",
    "on",
    "nous",
    "moi",
    "me",
    "maintenant",
    "le",
    "la",
    "les",
    "l",
    "un",
    "une",
    "de",
    "du",
    "des",
    "d",
    "ce",
    "cette",
    "qu",
    "que",
    "est",
    "please",
    "can",
    "could",
    "would",
    "you",
    "i",
    "want",
    "like",
    "us",
    "now",
    "the",
    "an",
    "of",
    "this",
    "let",
    "is",
    "it",
    "my",
    "mon",
    "ma",
    "merci",
    "thanks",
    "hey",
    "donc",
    "alors",
    "bien",
    "up",
];
/// Mots de place. Ils n'ajoutent rien devant un lieu, mais comptent devant un nombre.
const DEVANT: [&str; 16] = [
    "a", "au", "aux", "en", "sur", "vers", "dans", "dessus", "jusqu", "jusque", "to", "at", "over", "above",
    "in", "on",
];

const EFFETS: [(&str, &[&str], Texte); 8] = [
    ("nuages", &["nuages", "nuage", "clouds", "cloud"], textes::NUAGES),
    (
        "etoiles",
        &["etoiles", "etoile", "stars", "star"],
        textes::ETOILES,
    ),
    ("air", &["atmosphere", "air"], textes::AIR),
    (
        "villes",
        &["villes", "lumieres", "city", "cities", "lights"],
        textes::VILLES,
    ),
    ("ombres-nuages", &["ombres", "shadows"], textes::OMBRES_NUAGES),
    ("reflets", &["reflets", "reflections"], textes::REFLETS),
    ("relief", &["relief", "montagnes", "mountains"], textes::RELIEF),
    ("halo", &["halo", "glow"], textes::HALO),
];

pub fn nom_de_l_effet(cle: &str) -> Texte {
    EFFETS
        .iter()
        .find(|e| e.0 == cle)
        .map_or(textes::REGLER_L_IMAGE, |e| e.2)
}

/// Minuscules sans accent : « Éclipse » et « eclipse » sont le même mot.
fn simplifier(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => s.push('a'),
            'é' | 'è' | 'ê' | 'ë' => s.push('e'),
            'î' | 'ï' | 'í' => s.push('i'),
            'ô' | 'ö' | 'ó' => s.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => s.push('u'),
            'ç' => s.push('c'),
            'œ' => s.push_str("oe"),
            _ => s.push(c),
        }
    }
    s
}

/// Mots d'un morceau de phrase. Un nombre garde son signe et sa virgule ; « 18h30 », « 500m » et « 50% » se coupent.
fn mots(t: &str) -> Vec<String> {
    let c: Vec<char> = simplifier(t).chars().collect();
    let chiffre = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let (mut r, mut i): (Vec<String>, usize) = (Vec::new(), 0);
    while i < c.len() {
        let debut = i;
        if chiffre(i) || (c[i] == '-' && chiffre(i + 1) && (i == 0 || c[i - 1] == ' ')) {
            i += 1;
            while chiffre(i) || (c.get(i).is_some_and(|x| ".,:-".contains(*x)) && chiffre(i + 1)) {
                i += 1;
            }
            r.push(c[debut..i].iter().collect::<String>().replace(',', "."));
        } else if c[i].is_alphabetic() {
            while c.get(i).is_some_and(|x| x.is_alphabetic()) {
                i += 1;
            }
            r.push(c[debut..i].iter().collect());
        } else {
            if "%°".contains(c[i]) {
                r.push(c[i].to_string());
            }
            i += 1;
        }
    }
    r
}

/// Coupe là où une autre demande commence. Une virgule entre deux chiffres est une décimale, et après un degré elle sépare deux coordonnées.
fn demandes(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::new();
    let mut degre = false;
    for (i, x) in c.iter().enumerate() {
        let chiffre = |x: Option<&char>| x.is_some_and(char::is_ascii_digit);
        let entre = i > 0 && chiffre(c.get(i - 1)) && chiffre(c.get(i + 1));
        let suite = c[i + 1..].iter().find(|x| !x.is_whitespace());
        let coordonnees = *x == ',' && degre && suite.is_some_and(|x| x.is_ascii_digit() || *x == '-');
        // « August 12, 2026 ».
        let apres: String = c[i + 1..].iter().collect();
        let annee = *x == ','
            && i > 0
            && chiffre(c.get(i - 1))
            && apres.split_whitespace().next().is_some_and(|m| {
                m.trim_end_matches(',').len() == 4
                    && m.starts_with(['1', '2'])
                    && m.chars().take(4).all(|x| x.is_ascii_digit())
            });
        degre = *x == '°' || (degre && (x.is_whitespace() || "nsNS".contains(*x)));
        s.push(match x {
            ',' if coordonnees || annee => ' ',
            ',' | '.' if !entre => '|',
            ';' | '!' | '?' | '\n' => '|',
            x => *x,
        });
    }
    let (mut r, mut courant) = (Vec::new(), Vec::new());
    for morceau in s.split('|') {
        for m in morceau.split_whitespace() {
            if ["puis", "ensuite", "et", "then", "and"].contains(&simplifier(m).as_str()) {
                r.push(std::mem::take(&mut courant).join(" "));
            } else {
                courant.push(m.to_owned());
            }
        }
        r.push(std::mem::take(&mut courant).join(" "));
    }
    r
}

/// Ce que la phrase peut viser, hors des lieux connus d'avance.
pub fn comprendre(texte: &str, departs: &[(Titre, Depart)], altitude: f64) -> Result<Vec<Ordre>, Incompris> {
    let mut ordres = Vec::new();
    let coupes = demandes(texte);
    let mut i = 0;
    while let Some(d) = coupes.get(i) {
        i += 1;
        // Un titre peut porter une virgule ou un « et » : le plus long se lit avant de couper.
        let titre = (i + 1..=coupes.len().min(i + 2)).rev().find_map(|fin| {
            let m = mots(&coupes[i - 1..fin].join(" "));
            Some((fin, (Lecture { mots: &m, i: 0 }).depart(departs)?))
        });
        if let Some((fin, mut o)) = titre {
            i = fin;
            ordres.append(&mut o);
            if ordres.len() > ORDRES_MAX {
                return Err(Incompris::TropLong);
            }
            continue;
        }
        let m = mots(d);
        let mut l = Lecture { mots: &m, i: 0 };
        l.passer();
        if l.fini() {
            continue;
        }
        if let Err(e) = l.demande(departs, altitude, &mut ordres) {
            // Le mot tel qu'il a été écrit, avec ses accents : « sous-marin », pas « sous ».
            let entier = |m: &String| {
                let e = d.split_whitespace().find(|t| mots(t).contains(m))?;
                Some(
                    e.trim_matches(|c: char| !c.is_alphanumeric() && !"-%°".contains(c))
                        .to_owned(),
                )
            };
            return Err(match e {
                Incompris::Mot(m) => Incompris::Mot(entier(&m).unwrap_or(m)),
                e => e,
            });
        }
        if ordres.len() > ORDRES_MAX {
            return Err(Incompris::TropLong);
        }
    }
    if ordres.is_empty() {
        return Err(Incompris::Rien);
    }
    Ok(ordres)
}

struct Lecture<'a> {
    mots: &'a [String],
    i: usize,
}

type Nouveau = Vec<Ordre>;
/// Une façon de lire une demande. Rien : elle n'est pas de ce genre.
type Lire<'a, 'm> = &'a dyn Fn(&mut Lecture<'m>) -> Option<Nouveau>;

impl<'m> Lecture<'m> {
    fn mot(&self) -> &str {
        self.mots.get(self.i).map_or("", String::as_str)
    }
    fn fini(&self) -> bool {
        self.i >= self.mots.len()
    }
    /// Saute les mots vides.
    fn passer(&mut self) {
        while VIDES.contains(&self.mot()) {
            self.i += 1;
        }
    }
    fn passer_devant(&mut self) {
        while VIDES.contains(&self.mot()) || DEVANT.contains(&self.mot()) {
            self.i += 1;
        }
    }
    /// Avance si le mot est l'un de ceux-ci.
    fn un(&mut self, choix: &[&str]) -> bool {
        let oui = choix.contains(&self.mot());
        if oui {
            self.i += 1;
            self.passer();
        }
        oui
    }
    /// Comme `un`, sans sauter de mot vide ensuite.
    fn juste(&mut self, choix: &[&str]) -> bool {
        let oui = choix.contains(&self.mot());
        self.i += usize::from(oui);
        oui
    }
    /// Essaie une lecture. Ce qu'elle a lu ne compte que si elle aboutit.
    fn essayer<T>(&mut self, f: impl FnOnce(&mut Self) -> Option<T>) -> Option<T> {
        let avant = self.i;
        let r = f(self);
        if r.is_none() {
            self.i = avant;
        }
        r
    }
    fn nombre(&mut self) -> Option<f64> {
        let x = self.mot().parse::<f64>().ok().filter(|x| x.is_finite())?;
        self.i += 1;
        Some(x)
    }

    fn demande(
        &mut self,
        departs: &[(Titre, Depart)],
        altitude: f64,
        vers: &mut Nouveau,
    ) -> Result<(), Incompris> {
        // Chaque lecture doit aller au bout de la demande. Sinon la suivante essaie ; la plus avancée dit où l'on s'est perdu.
        let debut = self.i;
        let mut loin = debut;
        let lectures: [Lire<'_, 'm>; 8] = [
            &|l| l.depart(departs),
            &Self::question,
            &Self::temps,
            &Self::machine,
            &Self::effet,
            &Self::hauteur,
            &|l| l.voyage(altitude),
            &|l| l.moments(),
        ];
        for lire in lectures {
            self.i = debut;
            if let Some(mut o) = lire(self) {
                self.passer();
                if self.fini() {
                    vers.append(&mut o);
                    return Ok(());
                }
            }
            loin = loin.max(self.i);
        }
        let m = self.mots.get(loin).or(self.mots.last()).cloned();
        Err(m.map_or(Incompris::Rien, Incompris::Mot))
    }

    /// Le titre d'un départ, entier, avec ou sans verbe devant.
    fn depart(&mut self, departs: &[(Titre, Depart)]) -> Option<Nouveau> {
        self.un(&[
            "va", "ouvre", "pars", "partir", "charge", "lance", "go", "open", "start", "load",
        ]);
        self.passer_devant();
        let reste: Vec<&str> = self.mots[self.i..]
            .iter()
            .map(String::as_str)
            .filter(|m| !creux(m))
            .collect();
        let (t, d) = departs.iter().find(|(t, _)| {
            Langue::TOUTES.iter().any(|l| {
                let m = mots(t.dire(*l));
                let m: Vec<&str> = m.iter().map(String::as_str).filter(|m| !creux(m)).collect();
                // Un nom seul, comme « Toulon », est un lieu : on y va sans changer de scène.
                m.len() > 1 && m == reste
            })
        })?;
        self.i = self.mots.len();
        Some(vec![Ordre::Partir(t.clone(), d.clone())])
    }

    fn question(&mut self) -> Option<Nouveau> {
        let quel = self.un(&[
            "quel", "quelle", "quels", "donne", "dis", "what", "tell", "give", "whats",
        ]);
        let q = if self.un(&["ou", "where"]) {
            self.un(&["suis", "sommes", "am", "are"]);
            self.un(&["we", "i"]);
            Question::Place
        } else if self.un(&["position", "coordonnees", "coordinates"]) {
            Question::Place
        } else if quel && self.un(&["heure", "time", "date", "jour", "day"]) {
            Question::Heure
        } else if quel && self.un(&["altitude", "hauteur", "height"]) {
            Question::Hauteur
        } else if quel && self.un(&["vitesse", "speed"]) {
            Question::Vitesse
        } else if self.un(&["how"]) {
            if self.un(&["high"]) {
                Question::Hauteur
            } else if self.un(&["fast"]) {
                Question::Vitesse
            } else {
                return None;
            }
        } else if self.un(&["aide", "help", "aider"]) {
            Question::Aide
        } else {
            return None;
        };
        self.un(&["am", "are", "suis", "sommes"]);
        self.un(&["we", "i"]);
        Some(vec![Ordre::Repondre(q)])
    }

    /// Le temps du jeu : pause, allure, avancer ou reculer.
    fn temps(&mut self) -> Option<Nouveau> {
        let jeu = |c| Some(vec![Ordre::Jeu(c, None)]);
        if let Some(()) = self.essayer(|l| {
            l.un(&["mets", "fais", "set", "put"]);
            l.passer_devant();
            l.un(&["pause"]).then_some(())
        }) {
            return jeu(Commande::Pause(true));
        }
        if let Some(c) = self.essayer(|l| {
            let c = if l.un(&["arrete", "fige", "stoppe", "stop", "freeze"]) {
                Commande::Pause(true)
            } else if l.un(&["reprends", "relance", "resume", "restart"]) {
                l.un(&["temps", "time"]);
                return Some(Commande::Pause(false));
            } else if l.un(&["accelere"]) {
                l.un(&["temps"]);
                return Some(Commande::Accelerer(true));
            } else if l.un(&["ralentis"]) {
                l.un(&["temps"]);
                return Some(Commande::Accelerer(false));
            } else if l.un(&["speed"]) {
                Commande::Accelerer(true)
            } else if l.un(&["slow"]) {
                l.un(&["down"]);
                Commande::Accelerer(false)
            } else {
                return None;
            };
            l.un(&["temps", "time"]).then_some(c)
        }) {
            return jeu(c);
        }
        if let Some(()) = self.essayer(|l| {
            l.un(&["remets", "mets", "passe", "reviens", "set", "back"]);
            l.passer_devant();
            let fr = l.un(&["temps"]) && l.un(&["reel", "normal"]);
            (fr || l.un(&["real", "normal"]) && l.un(&["time"])).then_some(())
        }) {
            return jeu(Commande::Vitesse(1.0));
        }
        if let Some(v) = self.essayer(|l| {
            l.un(&["mets", "passe", "regle", "set"]);
            let avant = l.un(&["temps", "time"]);
            l.passer_devant();
            l.un(&["x", "fois"]);
            let v = l.nombre().filter(|v| *v >= 1.0 && *v <= 1e6)?;
            l.passer();
            let apres = l.un(&["x", "fois", "times"]);
            let apres = (apres && (l.un(&["temps", "time"]) || l.un(&["plus", "faster"]))) || avant;
            l.un(&["vite", "reel"]);
            apres.then_some(v)
        }) {
            return jeu(Commande::Vitesse(v));
        }
        if self.un(&["depart", "debut"]) {
            return jeu(Commande::Depart);
        }
        let sens = if self.un(&["avance", "ajoute", "saute", "forward", "add", "skip", "advance"]) {
            1.0
        } else if self.un(&["recule", "remonte", "rewind", "back"]) {
            -1.0
        } else {
            return None;
        };
        self.un(&["temps", "time"]);
        self.un(&["by"]);
        let n = self.quantite()?;
        self.passer();
        let u = if self.un(&["seconde", "secondes", "sec", "second", "seconds"]) {
            1.0
        } else if self.un(&["minute", "minutes", "min"]) {
            60.0
        } else if self.un(&["heure", "heures", "h", "hour", "hours"]) {
            3600.0
        } else if self.un(&["jour", "jours", "day", "days"]) {
            86_400.0
        } else if self.un(&["semaine", "semaines", "week", "weeks"]) {
            604_800.0
        } else {
            return None;
        };
        let s = n * u;
        // Un siècle au plus : au-delà, c'est une faute de frappe.
        (1.0..=3.2e9)
            .contains(&s)
            .then(|| vec![Ordre::Jeu(Commande::Decaler((sens * s) as i64), None)])
    }

    /// « trois » n'est pas un nombre pour la machine, mais « une heure » est courant.
    fn quantite(&mut self) -> Option<f64> {
        const DITS: [(&str, f64); 14] = [
            ("deux", 2.0),
            ("trois", 3.0),
            ("quatre", 4.0),
            ("cinq", 5.0),
            ("six", 6.0),
            ("dix", 10.0),
            ("douze", 12.0),
            ("one", 1.0),
            ("two", 2.0),
            ("three", 3.0),
            ("four", 4.0),
            ("five", 5.0),
            ("ten", 10.0),
            ("twelve", 12.0),
        ];
        if let Some(n) = self.nombre() {
            return Some(n);
        }
        if let Some((_, n)) = DITS.iter().find(|d| d.0 == self.mot()) {
            self.i += 1;
            return Some(*n);
        }
        // « une », « a » : déjà sautés comme mots vides, ou encore là.
        self.un(&["a"]);
        Some(1.0)
    }

    /// Film, image, son, écran, fichiers, langue.
    fn machine(&mut self) -> Option<Nouveau> {
        let rendre = |o| Some(vec![o]);
        if let Some(()) = self.essayer(|l| {
            let fin = l.un(&["arrete", "stoppe", "stop", "termine", "finis", "end", "finish"]);
            (fin && l.un(&["film", "filmer", "recording", "enregistrement", "video"])).then_some(())
        }) {
            return rendre(Ordre::Filmer(false));
        }
        if self.un(&["filme", "filmer", "film", "record"]) {
            self.un(&["ca", "jeu", "video"]);
            return rendre(Ordre::Filmer(true));
        }
        if let Some(()) = self.essayer(|l| {
            l.un(&["prends", "prendre", "fais", "enregistre", "take", "save"]);
            l.un(&["a"]);
            l.un(&["photo", "image", "capture", "picture", "screenshot"])
                .then_some(())
        }) {
            return rendre(Ordre::Photo);
        }
        if let Some(()) = self
            .essayer(|l| (l.un(&["note", "garde", "save", "keep"]) && l.un(&["vue", "view"])).then_some(()))
        {
            return rendre(Ordre::Noter);
        }
        if self.un(&["sauvegarde", "sauvegarder", "save"]) {
            self.un(&["partie", "game"]);
            return rendre(Ordre::Sauver);
        }
        if self.un(&["rouvre", "rouvrir", "recharge", "reload", "load"]) {
            self.un(&["sauvegarde", "partie", "saved", "game"]);
            self.un(&["game"]);
            return rendre(Ordre::Rouvrir);
        }
        if self.un(&["annule", "annuler", "undo", "cancel", "defais"]) {
            return rendre(Ordre::Annuler);
        }
        if self.un(&["muet", "silence", "mute"]) {
            return rendre(Ordre::Son(0));
        }
        if let Some(v) = self.essayer(|l| {
            let fort = l.un(&["remets", "mets", "regle", "monte", "baisse", "set", "turn", "put"]);
            let coupe = !fort && l.un(&["coupe", "eteins", "enleve", "arrete", "stop"]);
            if !l.un(&["son", "sound", "volume"]) {
                return None;
            }
            l.passer_devant();
            if coupe || l.un(&["off"]) {
                return Some(0);
            }
            if let Some(v) = l.nombre().filter(|v| (0.0..=100.0).contains(v)) {
                l.un(&["%"]);
                l.un(&["pour", "percent"]);
                l.un(&["cent"]);
                return Some(v.round() as u8);
            }
            Some(60)
        }) {
            return rendre(Ordre::Son(v));
        }
        if let Some(l) = self.essayer(|l| {
            l.un(&["parle", "passe", "speak", "switch", "mets"]);
            l.passer_devant();
            if l.un(&["francais", "french"]) {
                Some(Langue::Francais)
            } else {
                l.un(&["anglais", "english"]).then_some(Langue::Anglais)
            }
        }) {
            return rendre(Ordre::Langue(l));
        }
        if let Some(()) = self.essayer(|l| {
            l.un(&["mets", "passe", "go"]);
            l.passer_devant();
            let oui = (l.un(&["plein"]) && l.un(&["ecran"]))
                || (l.un(&["full"]) && l.un(&["screen"]))
                || l.un(&["fullscreen"]);
            oui.then_some(())
        }) {
            return rendre(Ordre::PleinEcran);
        }
        None
    }

    fn effet(&mut self) -> Option<Nouveau> {
        let montre = [
            "montre", "affiche", "allume", "active", "remets", "mets", "show", "enable", "display",
        ];
        let cache = [
            "cache",
            "masque",
            "enleve",
            "eteins",
            "coupe",
            "retire",
            "desactive",
            "hide",
            "remove",
            "disable",
        ];
        let oui = if self.un(&montre) {
            true
        } else if self.un(&cache) {
            false
        } else if self.juste(&["turn"]) {
            // « on » est aussi un mot vide en français : il se lit avant d'être sauté.
            let on = self.juste(&["on"]);
            if !on && !self.juste(&["off"]) {
                return None;
            }
            self.passer();
            on
        } else {
            return None;
        };
        if self.un(&["cadran", "boussole", "dial", "compass", "instruments"]) {
            return Some(vec![Ordre::Cadran(oui)]);
        }
        let (cle, ..) = EFFETS.iter().find(|e| e.1.contains(&self.mot()))?;
        self.i += 1;
        // « les lumières des villes », « city lights ».
        self.passer();
        self.un(&["villes", "lights"]);
        Some(vec![Ordre::Effet(cle, oui)])
    }

    /// Une longueur, en mètres.
    fn longueur(&mut self) -> Option<f64> {
        let n = self.nombre()?;
        self.passer();
        let u = if self.un(&["m", "metre", "metres", "meter", "meters"]) {
            1.0
        } else if self.un(&["km", "kilometre", "kilometres", "kilometer", "kilometers"]) {
            1000.0
        } else if self.un(&["pied", "pieds", "ft", "feet", "foot"]) {
            0.3048
        } else {
            return None;
        };
        // Sous un mètre ou au-delà de la Lune, la phrase veut dire autre chose.
        Some(n * u).filter(|h| (1.0..=4e8).contains(h))
    }

    fn hauteur(&mut self) -> Option<Nouveau> {
        if !self.un(&[
            "monte", "descends", "descend", "altitude", "hauteur", "climb", "dive", "rise", "height",
        ]) {
            return None;
        }
        // « de 500 m » serait un écart, pas une hauteur. TARS ne devine pas : il faut « à ».
        if self.i > 0 && ["de", "by"].contains(&self.mots[self.i - 1].as_str()) {
            return None;
        }
        self.un(&["down"]);
        self.passer_devant();
        let h = self.longueur()?;
        self.du_sol();
        Some(vec![Ordre::Jeu(Commande::Hauteur(h), None)])
    }

    fn du_sol(&mut self) {
        self.passer_devant();
        if self.un(&["haut", "altitude", "hauteur", "high", "height"]) {
            self.passer();
        }
        self.passer_devant();
        self.un(&["sol", "ground"]);
    }

    /// Un corps ou un lieu, puis, dans n'importe quel ordre, une hauteur et un moment.
    fn voyage(&mut self, altitude: f64) -> Option<Nouveau> {
        let regarde = self.un(&["regarde", "regarder", "vise", "look", "watch"]);
        if !regarde {
            self.un(&[
                "va", "vas", "aller", "allons", "emmene", "file", "vole", "voyage", "rejoins", "retourne",
                "reviens", "montre", "go", "fly", "travel", "take", "bring", "show", "return",
            ]);
            self.un(&["back"]);
        }
        self.passer_devant();
        if let Some((nom, fr, en)) = self.nomme(&CORPS.map(|c| (c, c.1, c.2))) {
            let (nom, t) = (Nom::new(nom).ok()?, Some(titre(fr, en)));
            let c = if regarde {
                Commande::Viser(nom)
            } else {
                Commande::Aller(nom)
            };
            let mut o = vec![Ordre::Jeu(c, t)];
            o.append(&mut self.suites()?);
            return Some(o);
        }
        if regarde {
            return None;
        }
        let (lon, lat, t) = if let Some((_, _, lon, lat)) = self.nomme(&LIEUX.map(|x| (x, x.0, x.1))) {
            let (fr, en, ..) = LIEUX.iter().find(|x| x.2 == lon && x.3 == lat)?;
            (lon, lat, Some(titre(fr, en)))
        } else {
            let (lon, lat) = self.coordonnees()?;
            (lon, lat, None)
        };
        let mut o = vec![Ordre::Jeu(Commande::Lieu(lon, lat), t)];
        let mut suites = self.suites()?;
        let dite = suites
            .iter()
            .any(|s| matches!(s, Ordre::Jeu(Commande::Hauteur(_), _)));
        if !dite && altitude > 2.0 * ARRIVEE {
            o.push(Ordre::Jeu(Commande::Hauteur(ARRIVEE), None));
        }
        o.append(&mut suites);
        Some(o)
    }

    /// Le plus long nom qui commence ici.
    fn nomme<T: Copy>(&mut self, choix: &[(T, &str, &str)]) -> Option<T> {
        let ici: Vec<&str> = self.mots[self.i..].iter().map(String::as_str).collect();
        let mut meilleur: Option<(usize, T)> = None;
        for (x, fr, en) in choix {
            for nom in [fr, en] {
                // « Le Caire », « au Caire » : l'article a pu être sauté.
                let m = mots(nom);
                let n: Vec<&str> = m.iter().map(String::as_str).skip_while(|m| *m == "le").collect();
                if ici.starts_with(&n) && meilleur.is_none_or(|b| n.len() > b.0) {
                    meilleur = Some((n.len(), *x));
                }
            }
        }
        let (n, x) = meilleur?;
        self.i += n;
        self.passer();
        Some(x)
    }

    /// « 43,1 6,02 », « 43.1° N 6.02° E », latitude d'abord comme sur les cartes.
    fn coordonnees(&mut self) -> Option<(f64, f64)> {
        let mut une = |plus: &[&str], moins: &[&str], max: f64| {
            let v = self.nombre()?;
            // « S » est aussi le début de « s'il te plaît » : rien ne se saute ici.
            self.juste(&["°"]);
            let v = if self.juste(moins) {
                -v
            } else {
                self.juste(plus);
                v
            };
            self.passer();
            (v.abs() <= max).then_some(v)
        };
        let lat = une(&["n", "nord", "north"], &["s", "sud", "south"], 90.0)?;
        let lon = une(&["e", "est", "east"], &["o", "w", "ouest", "west"], 180.0)?;
        Some((lon, lat))
    }

    /// Ce qui suit un lieu : « à 2 000 m », « à 18 h », « le 12 août ».
    fn suites(&mut self) -> Option<Nouveau> {
        let mut o = Vec::new();
        for _ in 0..3 {
            self.passer_devant();
            if self.fini() {
                break;
            }
            if let Some(h) = self.essayer(Self::longueur) {
                self.du_sol();
                o.push(Ordre::Jeu(Commande::Hauteur(h), None));
            } else {
                o.append(&mut self.un_moment()?);
            }
        }
        Some(o)
    }

    /// « mets 18 h 30 », « le 12 août 2026 à 19 h ».
    fn moments(&mut self) -> Option<Nouveau> {
        self.un(&["mets", "passe", "regle", "choisis", "va", "set", "change", "go"]);
        self.passer_devant();
        self.un(&["heure", "date", "time", "jour"]);
        let mut o = Vec::new();
        while !self.fini() {
            self.passer_devant();
            o.append(&mut self.un_moment()?);
            self.passer_devant();
        }
        // Un jour entier et une heure ne font qu'une date : le ciel ne saute qu'une fois.
        if let [Ordre::Jeu(Commande::Date(d), _), Ordre::Heure(s)] = o[..] {
            let ([a, m, j, ..], _) = d.champs();
            let (u, h) = (|v: i32| u8::try_from(v).ok(), |v: u32| u8::try_from(v).ok());
            let d = DateUtc::new(a, u(m)?, u(j)?, h(s / 3600)?, h(s / 60 % 60)?, 0).ok()?;
            o = vec![Ordre::Jeu(Commande::Date(d), None)];
        }
        (!o.is_empty()).then_some(o)
    }

    fn un_moment(&mut self) -> Option<Nouveau> {
        if let Some(d) = self.essayer(Self::date) {
            return Some(vec![d]);
        }
        self.essayer(Self::heure).map(|s| vec![Ordre::Heure(s)])
    }

    fn date(&mut self) -> Option<Ordre> {
        let entiere = |a, m, j| {
            DateUtc::new(a, m, j, 0, 0, 0)
                .ok()
                .map(|d| Ordre::Jeu(Commande::Date(d), None))
        };
        // 2026-08-12
        let p: Vec<&str> = self.mot().split('-').collect();
        if let [a, m, j] = p[..]
            && a.len() == 4
        {
            let d = entiere(a.parse().ok()?, m.parse().ok()?, j.parse().ok()?)?;
            self.i += 1;
            return Some(d);
        }
        let jour = |l: &mut Self| {
            let j = l
                .nombre()
                .filter(|j| j.fract() == 0.0 && (1.0..=31.0).contains(j))?;
            l.un(&["er", "st", "nd", "rd", "th"]);
            l.passer();
            Some(j as u8)
        };
        let (j, m) = if let Some(m) = self.essayer(Self::mois) {
            (jour(self)?, m)
        } else {
            let j = jour(self)?;
            (j, self.mois()?)
        };
        let annee = self.essayer(|l| {
            l.passer();
            l.nombre()
                .filter(|a| a.fract() == 0.0 && (1900.0..=2200.0).contains(a))
        });
        match annee {
            Some(a) => entiere(a as i32, m, j),
            // Le 30 février n'existe aucune année.
            None => DateUtc::new(2024, m, j, 0, 0, 0).ok().map(|_| Ordre::Jour(j, m)),
        }
    }

    fn mois(&mut self) -> Option<u8> {
        const MOIS: [[&str; 2]; 12] = [
            ["janvier", "january"],
            ["fevrier", "february"],
            ["mars", "march"],
            ["avril", "april"],
            ["mai", "may"],
            ["juin", "june"],
            ["juillet", "july"],
            ["aout", "august"],
            ["septembre", "september"],
            ["octobre", "october"],
            ["novembre", "november"],
            ["decembre", "december"],
        ];
        let i = MOIS.iter().position(|m| m.contains(&self.mot()))?;
        self.i += 1;
        self.passer();
        Some(i as u8 + 1)
    }

    /// Secondes depuis minuit.
    fn heure(&mut self) -> Option<u32> {
        if self.un(&["midi", "noon"]) {
            return Some(43_200);
        }
        if self.un(&["minuit", "midnight"]) {
            return Some(0);
        }
        let borner = |h: u32, m: u32| (h < 24 && m < 60).then_some(3600 * h + 60 * m);
        if let Some((h, m)) = self.mot().split_once(':') {
            let s = borner(h.parse().ok()?, m.parse().ok()?)?;
            self.i += 1;
            self.un(&["utc"]);
            return Some(s);
        }
        let n = self
            .nombre()
            .filter(|h| h.fract() == 0.0 && (0.0..24.0).contains(h))? as u32;
        if self.un(&["h", "heure", "heures"]) {
            let m = self.nombre().map_or(0, |m| m as u32);
            self.un(&["utc"]);
            return borner(n, m);
        }
        let demi = if self.un(&["am"]) {
            0
        } else if self.un(&["pm"]) {
            12
        } else {
            return None;
        };
        self.un(&["utc"]);
        (1..=12).contains(&n).then(|| 3600 * (n % 12 + demi))
    }
}

/// Un mot qui ne distingue pas un titre d'un autre. « Et » disparaît quand la phrase se coupe.
fn creux(m: &str) -> bool {
    VIDES.contains(&m) || DEVANT.contains(&m) || ["et", "and"].contains(&m)
}
