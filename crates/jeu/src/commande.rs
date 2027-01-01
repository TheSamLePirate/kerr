//! Commandes de l'application. Leur forme écrite sert à l'automatisation et aux essais.

use kerr_mesures::identite::Nom;
use kerr_mesures::temps::DateUtc;
use kerr_vue::elan::Elan;
use kerr_vue::pilote::Geste;

#[derive(Clone, Debug, PartialEq)]
pub enum Commande {
    Pause(bool),
    BasculerPause,
    /// Facteur du temps réel.
    Vitesse(f64),
    /// Cran suivant ou précédent de [`VITESSES`].
    Accelerer(bool),
    Date(DateUtc),
    /// Avance ou recule la date de ce nombre de secondes.
    Decaler(i64),
    /// Tourner la caméra autour de ce corps et le regarder.
    Aller(Nom),
    /// Regarder ce corps sans changer de place.
    Viser(Nom),
    /// Aller au-dessus de ce lieu du corps où l'on est, à la même distance. Longitude et latitude géodésiques [°].
    Lieu(f64, f64),
    /// Aller à cette hauteur au-dessus du sol [m], sans changer de lieu. Sans sol connu, au-dessus de l'ellipsoïde.
    Hauteur(f64),
    /// Corps suivant de la scène.
    Suivant,
    /// Suivre la rotation du corps, ou rester fixe par rapport aux étoiles.
    Solidaire(bool),
    /// Écart d'exposition, en diaphragmes.
    Exposer(f64),
    Geste(Geste),
    /// Ce qui est tenu enfoncé, jusqu'à la prochaine commande de ce genre.
    Tenir(Elan),
    /// Revenir à la date et au point de vue de la scène.
    Depart,
}

/// Crans de vitesse proposés au joueur. Une autre valeur se demande par [`Commande::Vitesse`].
pub const VITESSES: [f64; 9] = [
    1.0,
    10.0,
    60.0,
    600.0,
    3600.0,
    21_600.0,
    86_400.0,
    604_800.0,
    1_000_000.0,
];

/// Date au format `2026-08-12T17:46:00Z`. Les secondes et le Z final sont facultatifs.
pub fn lire_date(t: &str) -> Option<DateUtc> {
    let t = t.trim().trim_end_matches('Z');
    let (jour, heure) = t.split_once(['T', ' ']).unwrap_or((t, "0:0"));
    let entiers = |t: &str, s: char| t.split(s).map(|x| x.parse().ok()).collect::<Option<Vec<i32>>>();
    let [a, m, j] = entiers(jour, '-')?[..] else {
        return None;
    };
    let h = entiers(heure, ':')?;
    let (h, min, s) = match h[..] {
        [h, m] => (h, m, 0),
        [h, m, s] => (h, m, s),
        _ => return None,
    };
    let o = |v: i32| u8::try_from(v).ok();
    DateUtc::new(a, o(m)?, o(j)?, o(h)?, o(min)?, o(s)?).ok()
}

/// Mots de « tenir » : « tenir avant droite vite ». Aucun mot : tout est relâché.
fn lire_elan(mots: &[&str]) -> Option<Elan> {
    let mut e = Elan::default();
    for m in mots {
        let (axe, sens) = match *m {
            "avant" => (&mut e.deplacement[0], 1.0),
            "arriere" => (&mut e.deplacement[0], -1.0),
            "droite" => (&mut e.deplacement[1], 1.0),
            "gauche" => (&mut e.deplacement[1], -1.0),
            "monter" => (&mut e.deplacement[2], 1.0),
            "descendre" => (&mut e.deplacement[2], -1.0),
            "regard-droite" => (&mut e.rotation[0], 1.0),
            "regard-gauche" => (&mut e.rotation[0], -1.0),
            "regard-haut" => (&mut e.rotation[1], 1.0),
            "regard-bas" => (&mut e.rotation[1], -1.0),
            "vite" => {
                e.vite = true;
                continue;
            }
            _ => return None,
        };
        *axe += sens;
    }
    Some(e)
}

impl Commande {
    /// Lit une commande écrite : un verbe, puis son argument. `None` si elle n'a pas de sens.
    pub fn lire(texte: &str) -> Option<Self> {
        let mut mots = texte.split_whitespace();
        let verbe = mots.next()?;
        let reste: Vec<&str> = mots.collect();
        let un = || match reste[..] {
            [x] => Some(x),
            _ => None,
        };
        let seul = |c: Self| reste.is_empty().then_some(c);
        let reel = || un()?.parse::<f64>().ok().filter(|x| x.is_finite());
        let nom = || Nom::new(un()?).ok();
        let oui = || match un()? {
            "oui" => Some(true),
            "non" => Some(false),
            _ => None,
        };
        let couple = || match reste[..] {
            [a, b] => Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))
                .filter(|c| c.0.is_finite() && c.1.is_finite()),
            _ => None,
        };
        match verbe {
            "pause" => Some(Self::Pause(oui()?)),
            "vitesse" => Some(Self::Vitesse(reel()?)),
            "plus-vite" => seul(Self::Accelerer(true)),
            "moins-vite" => seul(Self::Accelerer(false)),
            "date" => Some(Self::Date(lire_date(&reste.join(" "))?)),
            "decaler" => Some(Self::Decaler(un()?.parse().ok()?)),
            "aller" => Some(Self::Aller(nom()?)),
            "viser" => Some(Self::Viser(nom()?)),
            "lieu" => couple()
                .filter(|(lon, lat)| lon.abs() <= 180.0 && lat.abs() <= 90.0)
                .map(|(lon, lat)| Self::Lieu(lon, lat)),
            "hauteur" => Some(Self::Hauteur(reel()?)),
            "suivant" => seul(Self::Suivant),
            "solidaire" => Some(Self::Solidaire(oui()?)),
            "exposer" => Some(Self::Exposer(reel()?)),
            "orbite" => Some(Self::Geste(Geste {
                orbite: couple()?,
                ..Geste::default()
            })),
            "regard" => Some(Self::Geste(Geste {
                regard: couple()?,
                ..Geste::default()
            })),
            "approcher" => Some(Self::Geste(Geste {
                approche: reel()?,
                ..Geste::default()
            })),
            "loupe" => Some(Self::Geste(Geste {
                loupe: reel()?,
                ..Geste::default()
            })),
            "tenir" => Some(Self::Tenir(lire_elan(&reste)?)),
            "depart" => seul(Self::Depart),
            _ => None,
        }
    }
}
