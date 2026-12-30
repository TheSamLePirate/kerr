//! Durées exactes et instants attachés à une échelle de temps.
//!
//! L'unité est le « flick » : 1/705 600 000 s. Les cadences d'image (24, 25, 30, 48, 50, 60, 90, 100, 120,
//! 144 Hz) et les fréquences audio (44,1, 48, 96 kHz) y tombent sur des nombres entiers : aucun cumul
//! d'arrondi, quel que soit le découpage.

use core::fmt;
use core::marker::PhantomData;
use core::ops::{Add, Neg, Sub};

use crate::math;

pub const FLICKS_PAR_SECONDE: i128 = 705_600_000;
const SECONDES_PAR_JOUR: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Duree(i128);

impl Duree {
    pub const ZERO: Self = Self(0);

    pub const fn flicks(n: i128) -> Self {
        Self(n)
    }
    pub const fn en_flicks(self) -> i128 {
        self.0
    }
    pub const fn secondes(s: i64) -> Self {
        Self(s as i128 * FLICKS_PAR_SECONDE)
    }
    /// `num / den` seconde, seulement si le résultat est exact.
    pub const fn fraction(num: i64, den: i64) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let n = num as i128 * FLICKS_PAR_SECONDE;
        if n % den as i128 == 0 {
            Some(Self(n / den as i128))
        } else {
            None
        }
    }
    /// Au flick le plus proche. `None` si la valeur n'est pas finie ou dépasse dix milliards d'années.
    pub fn depuis_secondes(s: f64) -> Option<Self> {
        if !s.is_finite() || s.abs() > 3.2e17 {
            return None;
        }
        // Partie entière et fraction séparées : le produit direct perdrait des flicks au-delà de 2^53.
        let entier = s.trunc();
        let fraction = ((s - entier) * FLICKS_PAR_SECONDE as f64).round();
        Some(Self(entier as i128 * FLICKS_PAR_SECONDE + fraction as i128))
    }
    pub fn en_secondes(self) -> f64 {
        let entier = self.0.div_euclid(FLICKS_PAR_SECONDE);
        let reste = self.0.rem_euclid(FLICKS_PAR_SECONDE);
        entier as f64 + reste as f64 / FLICKS_PAR_SECONDE as f64
    }
}

impl Add for Duree {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self(self.0 + o.0)
    }
}
impl Sub for Duree {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self(self.0 - o.0)
    }
}
impl Neg for Duree {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

/// Une échelle de temps. Le zéro de chacune est sa lecture « 2000-01-01 12:00:00 ».
pub trait Echelle: Copy + fmt::Debug + PartialEq + Eq + PartialOrd + Ord {
    const NOM: &'static str;
}

macro_rules! echelle {
    ($(#[$doc:meta])* $nom:ident, $texte:literal) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub struct $nom;
        impl Echelle for $nom { const NOM: &'static str = $texte; }
    };
}
echelle!(
    /// Temps atomique international.
    Tai,
    "TAI"
);
echelle!(
    /// Temps terrestre : TAI + 32,184 s.
    Tt,
    "TT"
);
echelle!(
    /// Temps dynamique barycentrique : l'argument des éphémérides.
    Tdb,
    "TDB"
);
echelle!(
    /// Temps universel : l'angle de rotation de la Terre. Irrégulier, connu par la mesure seulement.
    Ut1,
    "UT1"
);
echelle!(
    /// Temps accepté d'une session, compté depuis son ouverture.
    Simulation,
    "SIM"
);
echelle!(
    /// Horloge de service de l'hôte : ne recule pas, ne suit pas le temps simulé.
    Monotone,
    "MONO"
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant<E: Echelle> {
    depuis_origine: Duree,
    echelle: PhantomData<E>,
}

impl<E: Echelle> Instant<E> {
    pub const ORIGINE: Self = Self::new(Duree::ZERO);

    pub const fn new(depuis_origine: Duree) -> Self {
        Self {
            depuis_origine,
            echelle: PhantomData,
        }
    }
    pub const fn depuis_origine(self) -> Duree {
        self.depuis_origine
    }
}

impl<E: Echelle> Add<Duree> for Instant<E> {
    type Output = Self;
    fn add(self, d: Duree) -> Self {
        Self::new(self.depuis_origine + d)
    }
}
impl<E: Echelle> Sub for Instant<E> {
    type Output = Duree;
    fn sub(self, o: Self) -> Duree {
        self.depuis_origine - o.depuis_origine
    }
}

/// TT − TAI = 32,184 s, soit un nombre entier de flicks.
const TT_MOINS_TAI: Duree = Duree(32_184 * FLICKS_PAR_SECONDE / 1000);

impl Instant<Tai> {
    pub fn vers_tt(self) -> Instant<Tt> {
        Instant::new(self.depuis_origine + TT_MOINS_TAI)
    }
}

impl Instant<Tt> {
    pub fn vers_tai(self) -> Instant<Tai> {
        Instant::new(self.depuis_origine - TT_MOINS_TAI)
    }
    /// Terme périodique du noyau NAIF `naif0012.tls` (K = 1,657 ms). Écart au modèle complet : dizaines de µs.
    pub fn vers_tdb(self) -> Instant<Tdb> {
        let m = 6.239996 + 1.99096871e-7 * self.depuis_origine.en_secondes();
        let e = m + 1.671e-2 * math::sin(m);
        let ecart = Duree::depuis_secondes(1.657e-3 * math::sin(e)).unwrap_or(Duree::ZERO);
        Instant::new(self.depuis_origine + ecart)
    }
}

/// Date civile UTC. `seconde` vaut 60 pendant une seconde intercalaire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateUtc {
    annee: i32,
    mois: u8,
    jour: u8,
    heure: u8,
    minute: u8,
    seconde: u8,
    /// Fraction de seconde, en flicks.
    fraction: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErreurDate {
    /// Champ hors calendrier, ou seconde 60 un jour sans seconde intercalaire.
    Invalide,
    /// Avant 1972, UTC n'avançait pas par secondes entières : aucun décalage exact n'est défini ici.
    AvantUtcModerne,
}

/// Confiance d'une conversion UTC ↔ TAI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualiteUtc {
    /// Décalage publié par l'IERS.
    Etablie,
    /// Après la dernière annonce : le dernier décalage connu est prolongé.
    Extrapolee,
}

/// Premier jour (UTC) de chaque décalage TAI − UTC [s]. Source : NAIF `naif0012.tls`.
const DECALAGES: [(i32, u8, i64); 28] = [
    (1972, 1, 10),
    (1972, 7, 11),
    (1973, 1, 12),
    (1974, 1, 13),
    (1975, 1, 14),
    (1976, 1, 15),
    (1977, 1, 16),
    (1978, 1, 17),
    (1979, 1, 18),
    (1980, 1, 19),
    (1981, 7, 20),
    (1982, 7, 21),
    (1983, 7, 22),
    (1985, 7, 23),
    (1988, 1, 24),
    (1990, 1, 25),
    (1991, 1, 26),
    (1992, 7, 27),
    (1993, 7, 28),
    (1994, 7, 29),
    (1996, 1, 30),
    (1997, 7, 31),
    (1999, 1, 32),
    (2006, 1, 33),
    (2009, 1, 34),
    (2012, 7, 35),
    (2015, 7, 36),
    (2017, 1, 37),
];
/// Premier jour non couvert : le Bulletin C 72 (6 juillet 2026) exclut un saut fin décembre 2026, le suivant
/// possible étant fin juin 2027.
const FIN_ETABLIE: (i32, u8) = (2027, 7);

/// Jours depuis le 2000-01-01 (calendrier grégorien prolongé).
const fn jours(annee: i32, mois: u8, jour: u8) -> i64 {
    let (m, d) = (mois as i64, jour as i64);
    let a = annee as i64 - if m <= 2 { 1 } else { 0 };
    let ere = a.div_euclid(400);
    let ae = a.rem_euclid(400);
    let ja = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    ere * 146_097 + ae * 365 + ae / 4 - ae / 100 + ja - 730_425
}

const fn civil(j: i64) -> (i32, u8, u8) {
    let z = j + 730_425;
    let ere = z.div_euclid(146_097);
    let je = z.rem_euclid(146_097);
    let ae = (je - je / 1460 + je / 36_524 - je / 146_096) / 365;
    let ja = je - (365 * ae + ae / 4 - ae / 100);
    let mp = (5 * ja + 2) / 153;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let annee = ae + ere * 400 + if mois <= 2 { 1 } else { 0 };
    (annee as i32, mois as u8, (ja - (153 * mp + 2) / 5 + 1) as u8)
}

/// Décalage en vigueur un jour donné, et ce jour se termine-t-il par une seconde intercalaire ?
fn decalage(j: i64) -> Option<(i64, bool)> {
    let i = DECALAGES.iter().rposition(|&(a, m, _)| jours(a, m, 1) <= j)?;
    let saut = DECALAGES
        .get(i + 1)
        .is_some_and(|&(a, m, _)| jours(a, m, 1) == j + 1);
    Some((DECALAGES[i].2, saut))
}

fn qualite(j: i64) -> QualiteUtc {
    if j < jours(FIN_ETABLIE.0, FIN_ETABLIE.1, 1) {
        QualiteUtc::Etablie
    } else {
        QualiteUtc::Extrapolee
    }
}

impl DateUtc {
    pub fn new(
        annee: i32,
        mois: u8,
        jour: u8,
        heure: u8,
        minute: u8,
        seconde: u8,
    ) -> Result<Self, ErreurDate> {
        let ok = (-9999..=9999).contains(&annee)
            && (1..=12).contains(&mois)
            && jour >= 1
            && civil(jours(annee, mois, jour)) == (annee, mois, jour)
            && heure < 24
            && minute < 60
            && (seconde < 60
                || (seconde == 60
                    && (heure, minute) == (23, 59)
                    && decalage(jours(annee, mois, jour)).is_some_and(|d| d.1)));
        if ok {
            Ok(Self {
                annee,
                mois,
                jour,
                heure,
                minute,
                seconde,
                fraction: 0,
            })
        } else {
            Err(ErreurDate::Invalide)
        }
    }

    /// Même date avec une fraction de seconde, en flicks.
    pub fn avec_fraction(self, flicks: u32) -> Result<Self, ErreurDate> {
        if i128::from(flicks) < FLICKS_PAR_SECONDE {
            Ok(Self {
                fraction: flicks,
                ..self
            })
        } else {
            Err(ErreurDate::Invalide)
        }
    }

    /// Année, mois, jour, heure, minute, seconde, puis fraction en flicks : l'inverse de [`DateUtc::new`] et
    /// [`DateUtc::avec_fraction`].
    pub fn champs(self) -> ([i32; 6], u32) {
        let c = [self.mois, self.jour, self.heure, self.minute, self.seconde].map(i32::from);
        ([self.annee, c[0], c[1], c[2], c[3], c[4]], self.fraction)
    }

    pub fn vers_tai(self) -> Result<(Instant<Tai>, QualiteUtc), ErreurDate> {
        let j = jours(self.annee, self.mois, self.jour);
        let (dat, _) = decalage(j).ok_or(ErreurDate::AvantUtcModerne)?;
        let s = i64::from(self.heure) * 3600 + i64::from(self.minute) * 60 + i64::from(self.seconde);
        // L'origine des échelles est à midi.
        let total = j * SECONDES_PAR_JOUR + s - SECONDES_PAR_JOUR / 2 + dat;
        Ok((
            Instant::new(Duree::secondes(total) + Duree(i128::from(self.fraction))),
            qualite(j),
        ))
    }

    pub fn depuis_tai(t: Instant<Tai>) -> Result<(Self, QualiteUtc), ErreurDate> {
        let f = t.depuis_origine().en_flicks();
        let fraction = f.rem_euclid(FLICKS_PAR_SECONDE) as u32;
        let s = i64::try_from(f.div_euclid(FLICKS_PAR_SECONDE)).map_err(|_| ErreurDate::Invalide)?
            + SECONDES_PAR_JOUR / 2;
        // Hors du calendrier admis (± 9 999 ans), avant tout calcul sur l'année.
        if s.abs() > 400_000_000_000 {
            return Err(ErreurDate::Invalide);
        }
        // Le jour civil est celui dont [début, fin[ en TAI contient l'instant. Le décalage n'excède pas
        // quelques dizaines de secondes : le bon jour est celui de s, ou la veille.
        let candidat = s.div_euclid(SECONDES_PAR_JOUR);
        for j in [candidat, candidat - 1] {
            let Some((dat, saut)) = decalage(j) else { continue };
            let dans_jour = s - dat - j * SECONDES_PAR_JOUR;
            if (0..SECONDES_PAR_JOUR + i64::from(saut)).contains(&dans_jour) {
                let (annee, mois, jour) = civil(j);
                if !(-9999..=9999).contains(&annee) {
                    return Err(ErreurDate::Invalide);
                }
                let (h, m, sec) = if dans_jour == SECONDES_PAR_JOUR {
                    (23, 59, 60)
                } else {
                    (dans_jour / 3600, dans_jour / 60 % 60, dans_jour % 60)
                };
                let d = Self {
                    annee,
                    mois,
                    jour,
                    heure: h as u8,
                    minute: m as u8,
                    seconde: sec as u8,
                    fraction,
                };
                return Ok((d, qualite(j)));
            }
        }
        Err(ErreurDate::AvantUtcModerne)
    }
}

impl fmt::Display for DateUtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = i128::from(self.fraction) * 1000 / FLICKS_PAR_SECONDE;
        let Self {
            annee,
            mois,
            jour,
            heure,
            minute,
            seconde,
            ..
        } = self;
        write!(
            f,
            "{annee:04}-{mois:02}-{jour:02}T{heure:02}:{minute:02}:{seconde:02}.{ms:03}Z"
        )
    }
}
