//! Manifeste d'une scène : quels corps, à quelle date, vus d'où, avec quelles ressources.
//!
//! Une scène peut en compléter une autre par `base` : elle n'écrit que ce qui change.

use std::io;

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::temps::{DateUtc, Duree};
use kerr_monde::ephemeride::{Corps, Ephemeride};
use kerr_monde::figure::Figure;
use kerr_monde::orientation::Rotation;
use kerr_monde::systeme::{Astre, Systeme};
use toml::{Table, Value};

use crate::table::{Cles, fusionner};
use crate::{ErreurContenu, erreur};

/// Version de format lue ici.
const FORMAT: i64 = 1;
/// Bases empilées au plus : une chaîne sans fin est une faute de contenu.
const BASES_MAX: usize = 4;

/// Lit une ressource par son chemin depuis la racine des contenus.
pub type Lire<'a> = &'a dyn Fn(&str) -> io::Result<Vec<u8>>;

#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub titre: String,
    pub date: DateUtc,
    pub ephemeride: String,
    pub ciel: Ciel,
    /// Dans l'ordre du manifeste, celui de la sélection.
    pub corps: Vec<CorpsScene>,
    pub vue: VueInitiale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ciel {
    pub etoiles: String,
    pub voie_lactee: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CorpsScene {
    pub nom: Nom,
    pub titre: String,
    pub astre: Corps,
    pub figure: Figure,
    pub rotation: Rotation,
    pub altitude_min: f64,
    pub apparence: Apparence,
}

/// Ce que le moteur graphique sait dessiner. Un contenu choisit et règle, il n'ajoute pas de programme.
#[derive(Clone, Debug, PartialEq)]
pub enum Apparence {
    Etoile {
        /// Éclairement à une unité astronomique [lux].
        eclairement: f64,
        /// Assombrissement centre-bord : exposant par couleur de µ dans I(µ)/I(1) = µ^a.
        assombrissement: [f64; 3],
    },
    Roche {
        couleur: String,
        relief: String,
        /// Part de lumière renvoyée à phase nulle, rapportée à un disque mat parfait de même taille.
        albedo_geometrique: f64,
        /// Archives de tuiles plus fines que les cartes. Absentes du disque, la scène se contente des cartes.
        couleur_fine: Option<String>,
        relief_fin: Option<String>,
    },
    Tellurique {
        /// Dossiers de six faces de cube.
        jour: String,
        nuit: String,
        nuages: String,
        relief: String,
        eau: String,
        jour_fin: Option<String>,
        eau_fine: Option<String>,
        relief_fin: Option<String>,
        /// Luminance des villes pour un point blanc de la carte de nuit [cd/m²].
        luminance_nuit: f64,
        /// Altitude de la nappe de nuages [m].
        altitude_nuages: f64,
        atmosphere: Box<Atmosphere>,
    },
}

/// Air en couches exponentielles, ozone en triangle. Coefficients au niveau de la mer [1/m], par couleur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// Altitude où l'air est négligé [m].
    pub sommet: f64,
    pub molecules: [f64; 3],
    pub hauteur_molecules: f64,
    pub aerosols_diffusion: f64,
    pub aerosols_absorption: f64,
    pub hauteur_aerosols: f64,
    /// Asymétrie de la diffusion des aérosols.
    pub asymetrie: f64,
    pub ozone: [f64; 3],
    pub altitude_ozone: f64,
    pub demi_epaisseur_ozone: f64,
}

/// Point de vue au départ : autour d'un corps, tourné vers un corps.
#[derive(Clone, Debug, PartialEq)]
pub struct VueInitiale {
    pub ancre: Nom,
    pub cible: Nom,
    /// Vrai : la vue tourne avec le corps et reste au-dessus du même lieu.
    pub solidaire: bool,
    pub longitude: Radians,
    pub latitude: Radians,
    /// Distance au centre de l'ancre.
    pub distance: Metres,
    /// Champ vertical.
    pub champ: Radians,
    /// Écart du regard par rapport à la cible, vers la droite puis vers le haut.
    pub regard: (Radians, Radians),
}

impl Scene {
    /// Lit `scenes/<nom>.toml` et ses bases.
    pub fn ouvrir(nom: &str, lire: Lire<'_>) -> Result<Self, ErreurContenu> {
        let mut piles = Vec::new();
        let mut suivant = Some(nom.to_owned());
        while let Some(nom) = suivant {
            let fichier = fichier(&nom)?;
            if piles.len() == BASES_MAX {
                return erreur(&fichier, "trop de bases empilées, ou boucle");
            }
            let octets = match lire(&fichier) {
                Ok(o) => o,
                Err(e) => return erreur(&fichier, e.to_string()),
            };
            let Ok(texte) = String::from_utf8(octets) else {
                return erreur(&fichier, "texte UTF-8 attendu");
            };
            let mut table: Table = match toml::from_str(&texte) {
                Ok(t) => t,
                Err(e) => return erreur(&fichier, e.to_string()),
            };
            if table.remove("format").and_then(|v| v.as_integer()) != Some(FORMAT) {
                return erreur(&fichier, format!("format = {FORMAT} attendu"));
            }
            suivant = match table.remove("base") {
                None => None,
                Some(Value::String(b)) => Some(b),
                Some(_) => return erreur(&fichier, "base : nom de scène attendu"),
            };
            piles.push(table);
        }
        let mut complete = Table::new();
        for t in piles.into_iter().rev() {
            fusionner(&mut complete, t);
        }
        Self::depuis_table(&fichier(nom)?, &complete)
    }

    fn depuis_table(fichier: &str, t: &Table) -> Result<Self, ErreurContenu> {
        let c = Cles::new(fichier, t);
        let titre = c.texte("titre")?.to_owned();
        let date = lire_date(&c)?;
        let ephemeride = c.chemin("ephemeride")?;
        let ciel = {
            let k = c.table("ciel")?;
            let ciel = Ciel {
                etoiles: k.chemin("etoiles")?,
                voie_lactee: k.chemin("voie-lactee")?,
            };
            k.finir()?;
            ciel
        };
        let mut corps: Vec<CorpsScene> = Vec::new();
        let Some(liste) = c.valeur("corps").and_then(Value::as_array) else {
            return erreur(&c.sous("corps"), "liste de corps attendue");
        };
        for (i, v) in liste.iter().enumerate() {
            let lieu = c.sous(&format!("corps[{i}]"));
            let Some(t) = v.as_table() else {
                return erreur(&lieu, "table attendue");
            };
            let nouveau = lire_corps(Cles::new(lieu.clone(), t))?;
            if corps
                .iter()
                .any(|x| x.nom == nouveau.nom || x.astre == nouveau.astre)
            {
                return erreur(&lieu, "corps en double");
            }
            corps.push(nouveau);
        }
        let soleils = corps
            .iter()
            .filter(|x| matches!(x.apparence, Apparence::Etoile { .. }))
            .count();
        if soleils != 1 {
            return erreur(
                &c.sous("corps"),
                format!("une étoile attendue, {soleils} trouvées"),
            );
        }
        let vue = lire_vue(c.table("vue")?, &corps)?;
        c.finir()?;
        Ok(Self {
            titre,
            date,
            ephemeride,
            ciel,
            corps,
            vue,
        })
    }

    /// Les corps de la scène, placés par son éphéméride. Refuse une date de départ qu'elle ne couvre pas.
    pub fn systeme(&self, lire: Lire<'_>) -> Result<Systeme, ErreurContenu> {
        let f = &self.ephemeride;
        let octets = lire(f).or_else(|e| erreur(f, e.to_string()))?;
        let ephemeride = Ephemeride::lire(&octets).or_else(|e| erreur(f, format!("{e:?}")))?;
        let (debut, fin) = ephemeride.couverture();
        let depart = self.date.vers_tai().map(|(t, _)| t.vers_tt().vers_tdb());
        if !depart.is_ok_and(|t| t > debut + Duree::secondes(86_400) && t < fin) {
            return erreur(f, format!("la date {} n'est pas couverte", self.date));
        }
        let astres = self.corps.iter().map(|c| Astre {
            nom: c.nom.clone(),
            corps: c.astre,
            figure: c.figure,
            rotation: c.rotation,
            altitude_min: c.altitude_min,
        });
        Systeme::new(ephemeride, astres.collect()).or_else(|e| erreur(f, format!("{e:?}")))
    }

    pub fn corps(&self, nom: &Nom) -> Option<&CorpsScene> {
        self.corps.iter().find(|c| c.nom == *nom)
    }

    /// Archives de tuiles fines nommées par la scène. Leur absence n'empêche pas de l'ouvrir.
    pub fn archives(&self) -> Vec<String> {
        let mut a: Vec<String> = self
            .corps
            .iter()
            .flat_map(|c| match &c.apparence {
                Apparence::Etoile { .. } => [None, None, None],
                Apparence::Roche {
                    couleur_fine,
                    relief_fin,
                    ..
                } => [couleur_fine.clone(), relief_fin.clone(), None],
                Apparence::Tellurique {
                    jour_fin,
                    eau_fine,
                    relief_fin,
                    ..
                } => [jour_fin.clone(), eau_fine.clone(), relief_fin.clone()],
            })
            .flatten()
            .collect();
        a.sort();
        a.dedup();
        a
    }

    /// Tous les fichiers dont la scène a besoin, manifestes et tuiles fines exclus.
    pub fn ressources(&self) -> Vec<String> {
        let mut r = vec![
            self.ephemeride.clone(),
            self.ciel.etoiles.clone(),
            self.ciel.voie_lactee.clone(),
        ];
        for c in &self.corps {
            match &c.apparence {
                Apparence::Etoile { .. } => {}
                Apparence::Roche { couleur, relief, .. } => r.extend([couleur.clone(), relief.clone()]),
                Apparence::Tellurique {
                    jour,
                    nuit,
                    nuages,
                    relief,
                    eau,
                    ..
                } => {
                    for d in [jour, nuit, eau] {
                        r.extend(faces(d));
                    }
                    for d in dossiers_nuages(nuages) {
                        r.extend(faces(&d));
                    }
                    r.push(relief.clone());
                }
            }
        }
        r.sort();
        r.dedup();
        r
    }
}

/// Fichiers d'une carte en cube, dans l'ordre des couches du moteur : +x, −x, +y, −y, +z, −z du corps.
pub fn faces(dossier: &str) -> [String; 6] {
    ["xp", "xm", "yp", "ym", "zp", "zm"].map(|f| format!("{dossier}/{f}.jpg"))
}

/// Les deux cartes d'un champ de nuages : couverture et sommet, puis base et épaisseur optique.
pub fn dossiers_nuages(dossier: &str) -> [String; 2] {
    ["forme", "matiere"].map(|d| format!("{dossier}/{d}"))
}

/// Manifeste d'une scène, et de ses bases, dans l'ordre de lecture.
pub fn manifestes(nom: &str, lire: Lire<'_>) -> Result<Vec<String>, ErreurContenu> {
    let lus = std::cell::RefCell::new(Vec::new());
    Scene::ouvrir(nom, &|f| {
        lus.borrow_mut().push(f.to_owned());
        lire(f)
    })?;
    Ok(lus.into_inner())
}

fn fichier(nom: &str) -> Result<String, ErreurContenu> {
    let sain = !nom.is_empty()
        && nom
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if sain {
        Ok(format!("scenes/{nom}.toml"))
    } else {
        erreur("scenes", format!("nom de scène refusé « {nom} »"))
    }
}

fn lire_date(c: &Cles<'_>) -> Result<DateUtc, ErreurContenu> {
    let lieu = c.sous("date");
    let Some(d) = c.valeur("date").and_then(Value::as_datetime) else {
        return erreur(&lieu, "date attendue, par exemple 2026-08-12T17:46:00Z");
    };
    // Une date sans fuseau serait lue différemment selon le lecteur.
    let (Some(j), Some(h), Some(toml::value::Offset::Z)) = (d.date, d.time, d.offset) else {
        return erreur(&lieu, "date et heure UTC attendues, terminées par Z");
    };
    let date = DateUtc::new(
        j.year.into(),
        j.month,
        j.day,
        h.hour,
        h.minute,
        h.second.unwrap_or(0),
    );
    match date.and_then(|d| d.vers_tai().map(|_| d)) {
        Ok(d) => Ok(d),
        Err(e) => erreur(&lieu, format!("date refusée : {e:?}")),
    }
}

fn lire_nom(c: &Cles<'_>, cle: &str) -> Result<Nom, ErreurContenu> {
    match Nom::new(c.texte(cle)?) {
        Ok(n) => Ok(n),
        Err(_) => erreur(&c.sous(cle), "nom de la forme espace:chemin attendu"),
    }
}

/// Altitude minimale d'un corps qui n'en dit rien [m].
const ALTITUDE_MIN: f64 = 100_000.0;

fn lire_corps(c: Cles<'_>) -> Result<CorpsScene, ErreurContenu> {
    let figure = Figure::new(
        Metres(c.reel("demi-grand-axe", 1.0..=1e10)?),
        c.reel("aplatissement", 0.0..=0.5)?,
    );
    let Some(figure) = figure else {
        return erreur(&c.lieu, "figure impossible");
    };
    let rotation = match c.texte("rotation")? {
        "terre" => Rotation::Terre,
        "lune" => Rotation::Lune,
        "soleil" => Rotation::Soleil,
        autre => return erreur(&c.sous("rotation"), format!("modèle inconnu « {autre} »")),
    };
    let Ok(astre) = i32::try_from(c.entier("astre")?) else {
        return erreur(&c.sous("astre"), "identifiant NAIF attendu");
    };
    let corps = CorpsScene {
        nom: lire_nom(&c, "nom")?,
        titre: c.texte("titre")?.to_owned(),
        astre: Corps(astre),
        figure,
        altitude_min: match c.valeur("altitude-min") {
            Some(_) => c.reel("altitude-min", 1.0..=1e9)?,
            None => ALTITUDE_MIN,
        },
        rotation,
        apparence: lire_apparence(c.table("apparence")?)?,
    };
    c.finir()?;
    Ok(corps)
}

fn lire_apparence(c: Cles<'_>) -> Result<Apparence, ErreurContenu> {
    let a = match c.texte("genre")? {
        "etoile" => Apparence::Etoile {
            eclairement: c.reel("eclairement", 1.0..=1e7)?,
            assombrissement: c.triplet("assombrissement", 0.0..=2.0)?,
        },
        "roche" => Apparence::Roche {
            couleur: c.chemin("couleur")?,
            relief: c.chemin("relief")?,
            albedo_geometrique: c.reel("albedo-geometrique", 0.001..=1.5)?,
            couleur_fine: c.chemin_facultatif("couleur-fine")?,
            relief_fin: c.chemin_facultatif("relief-fin")?,
        },
        "tellurique" => Apparence::Tellurique {
            jour: c.chemin("jour")?,
            nuit: c.chemin("nuit")?,
            nuages: c.chemin("nuages")?,
            relief: c.chemin("relief")?,
            eau: c.chemin("eau")?,
            jour_fin: c.chemin_facultatif("jour-fin")?,
            eau_fine: c.chemin_facultatif("eau-fine")?,
            relief_fin: c.chemin_facultatif("relief-fin")?,
            luminance_nuit: c.reel("luminance-nuit", 0.0..=1e4)?,
            altitude_nuages: c.reel("altitude-nuages", 0.0..=3e4)?,
            atmosphere: Box::new(lire_atmosphere(c.table("atmosphere")?)?),
        },
        autre => return erreur(&c.sous("genre"), format!("apparence inconnue « {autre} »")),
    };
    c.finir()?;
    Ok(a)
}

fn lire_atmosphere(c: Cles<'_>) -> Result<Atmosphere, ErreurContenu> {
    let beta = 0.0..=1e-2;
    let hauteur = 10.0..=1e6;
    let a = Atmosphere {
        sommet: c.reel("sommet", 1e3..=1e6)?,
        molecules: c.triplet("molecules", beta.clone())?,
        hauteur_molecules: c.reel("hauteur-molecules", hauteur.clone())?,
        aerosols_diffusion: c.reel("aerosols-diffusion", beta.clone())?,
        aerosols_absorption: c.reel("aerosols-absorption", beta.clone())?,
        hauteur_aerosols: c.reel("hauteur-aerosols", hauteur.clone())?,
        asymetrie: c.reel("asymetrie", 0.0..=0.98)?,
        ozone: c.triplet("ozone", beta)?,
        altitude_ozone: c.reel("altitude-ozone", 0.0..=1e6)?,
        demi_epaisseur_ozone: c.reel("demi-epaisseur-ozone", hauteur)?,
    };
    c.finir()?;
    Ok(a)
}

fn lire_vue(c: Cles<'_>, corps: &[CorpsScene]) -> Result<VueInitiale, ErreurContenu> {
    let nom = |cle: &str| {
        let n = lire_nom(&c, cle)?;
        if corps.iter().any(|x| x.nom == n) {
            Ok(n)
        } else {
            erreur(&c.sous(cle), format!("aucun corps « {n} » dans la scène"))
        }
    };
    let (ancre, cible) = (nom("ancre")?, nom("cible")?);
    let rayon = corps
        .iter()
        .find(|x| x.nom == ancre)
        .map_or(0.0, |x| x.figure.demi_grand_axe().0);
    let v = VueInitiale {
        ancre,
        cible,
        solidaire: c.booleen("solidaire")?,
        longitude: Radians::depuis_degres(c.reel("longitude", -180.0..=360.0)?),
        latitude: Radians::depuis_degres(c.reel("latitude", -90.0..=90.0)?),
        distance: Metres(c.reel("distance", rayon..=1e13)?),
        champ: Radians::depuis_degres(c.reel("champ", 0.001..=120.0)?),
        regard: (
            Radians::depuis_degres(c.reel("regard-droite", -90.0..=90.0)?),
            Radians::depuis_degres(c.reel("regard-haut", -90.0..=90.0)?),
        ),
    };
    c.finir()?;
    Ok(v)
}
