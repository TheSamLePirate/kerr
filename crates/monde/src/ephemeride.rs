//! Positions et vitesses des corps du système solaire, depuis un extrait de l'éphéméride DE440 du JPL.
//!
//! Le format est décrit par `contenu/fabrique/ephemerides.py`. La lecture vérifie l'empreinte, la structure et la
//! couverture : hors des dates couvertes, la réponse est une erreur, jamais une extrapolation.

use kerr_mesures::releve::Empreinte;
use kerr_mesures::repere::{Barycentrique, Deplacement, Position, Vec3, Vitesse};
use kerr_mesures::temps::{Duree, FLICKS_PAR_SECONDE, Instant, Tdb};
use kerr_mesures::unite::VITESSE_LUMIERE;

/// Identifiant NAIF d'un corps ou d'un barycentre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Corps(pub i32);

impl Corps {
    /// Barycentre du système solaire : l'origine de toutes les positions rendues ici.
    pub const BARYCENTRE: Self = Self(0);
    pub const SOLEIL: Self = Self(10);
    pub const TERRE: Self = Self(399);
    pub const LUNE: Self = Self(301);
}

/// Position et vitesse barycentriques d'un corps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Etat {
    pub position: Position<Barycentrique>,
    pub vitesse: Vitesse<Barycentrique>,
}

/// Ce que voit un observateur : la lumière reçue à l'instant t est partie plus tôt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vue {
    /// De l'observateur vers le corps, à l'instant où la lumière est partie. Sans aberration.
    pub vers: Deplacement<Barycentrique>,
    pub depart: Instant<Tdb>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurEphemeride {
    /// Le fichier n'est pas une éphéméride de cette version, ou sa structure est incohérente.
    Format(&'static str),
    /// L'empreinte ne correspond pas : fichier tronqué ou modifié.
    Alteree,
    CorpsAbsent(Corps),
    HorsCouverture,
}

#[derive(Clone, Debug)]
struct Tchebychev {
    /// Secondes TDB depuis J2000.
    debut: i64,
    pas: i64,
    quantum: f64,
    par_axe: usize,
    largeurs: Vec<usize>,
    taille: usize,
    donnees: Vec<u8>,
}

#[derive(Clone, Debug)]
enum Loi {
    Tchebychev(Tchebychev),
    Proportionnelle { suivi: Corps, facteur: f64 },
}

#[derive(Clone, Debug)]
struct Segment {
    corps: Corps,
    centre: Corps,
    loi: Loi,
}

#[derive(Clone, Debug)]
pub struct Ephemeride {
    segments: Vec<Segment>,
    debut: Instant<Tdb>,
    fin: Instant<Tdb>,
    source: String,
}

struct Lecteur<'a>(&'a [u8]);

impl<'a> Lecteur<'a> {
    fn octets(&mut self, n: usize) -> Result<&'a [u8], ErreurEphemeride> {
        let (a, b) = self
            .0
            .split_at_checked(n)
            .ok_or(ErreurEphemeride::Format("fin prématurée"))?;
        self.0 = b;
        Ok(a)
    }
    fn fixe<const N: usize>(&mut self) -> Result<[u8; N], ErreurEphemeride> {
        let mut t = [0; N];
        t.copy_from_slice(self.octets(N)?);
        Ok(t)
    }
    fn i32(&mut self) -> Result<i32, ErreurEphemeride> {
        Ok(i32::from_le_bytes(self.fixe()?))
    }
    fn i64(&mut self) -> Result<i64, ErreurEphemeride> {
        Ok(i64::from_le_bytes(self.fixe()?))
    }
    fn taille(&mut self) -> Result<usize, ErreurEphemeride> {
        Ok(u16::from_le_bytes(self.fixe()?).into())
    }
    fn reel(&mut self) -> Result<f64, ErreurEphemeride> {
        let v = f64::from_le_bytes(self.fixe()?);
        v.is_finite()
            .then_some(v)
            .ok_or(ErreurEphemeride::Format("nombre non fini"))
    }
}

impl Tchebychev {
    /// `ecart` compte depuis le début du segment. L'appelant a vérifié la couverture.
    fn etat(&self, ecart: Duree) -> (Vec3, Vec3) {
        let pas = i128::from(self.pas) * FLICKS_PAR_SECONDE;
        let f = ecart.en_flicks();
        let dernier = (self.donnees.len() / self.taille) as i128 - 1;
        let i = f.div_euclid(pas).clamp(0, dernier);
        // Reste entier exact : l'argument du polynôme ne perd rien loin de l'an 2000.
        let demi = Duree::flicks(pas / 2).en_secondes();
        let x = Duree::flicks(f - i * pas - pas / 2).en_secondes() / demi;
        let mut reste = &self.donnees[i as usize * self.taille..][..self.taille];
        let mut axes = [(0.0, 0.0); 3];
        let mut c = [0.0; 32];
        for (axe, largeurs) in axes.iter_mut().zip(self.largeurs.chunks_exact(self.par_axe)) {
            for (v, &l) in c.iter_mut().zip(largeurs) {
                let (a, b) = reste.split_at(l);
                reste = b;
                let signe = if a[l - 1] & 0x80 == 0 { 0 } else { 0xff };
                let mut t = [signe; 8];
                t[..l].copy_from_slice(a);
                *v = i64::from_le_bytes(t) as f64 * self.quantum;
            }
            *axe = clenshaw(&c[..self.par_axe], x);
        }
        let [a, b, c] = axes;
        (Vec3::new(a.0, b.0, c.0), Vec3::new(a.1, b.1, c.1) * (1.0 / demi))
    }
}

/// Somme des c_n T_n(x) et sa dérivée en x.
fn clenshaw(c: &[f64], x: f64) -> (f64, f64) {
    let (mut b1, mut b2, mut d1, mut d2) = (0.0, 0.0, 0.0, 0.0);
    for &k in c[1..].iter().rev() {
        let d = 2.0 * x * d1 - d2 + 2.0 * b1;
        (d2, d1) = (d1, d);
        let b = 2.0 * x * b1 - b2 + k;
        (b2, b1) = (b1, b);
    }
    (x * b1 - b2 + c[0], x * d1 - d2 + b1)
}

impl Ephemeride {
    pub fn lire(octets: &[u8]) -> Result<Self, ErreurEphemeride> {
        use ErreurEphemeride::Format;
        let (contenu, empreinte) = octets.split_last_chunk::<16>().ok_or(Format("fin prématurée"))?;
        let mut l = Lecteur(contenu);
        if &l.fixe::<4>()? != b"KEPH" {
            return Err(Format("ce n'est pas une éphéméride"));
        }
        if l.taille()? != 1 {
            return Err(Format("version inconnue"));
        }
        if Empreinte::brute(contenu).valeur().to_le_bytes() != *empreinte {
            return Err(ErreurEphemeride::Alteree);
        }
        let n = l.taille()?;
        let (debut, fin) = (l.i64()?, l.i64()?);
        if debut >= fin {
            return Err(Format("couverture vide"));
        }
        let longueur = l.taille()?;
        let source = std::str::from_utf8(l.octets(longueur)?)
            .map_err(|_| Format("source illisible"))?
            .to_owned();
        let mut segments: Vec<Segment> = Vec::new();
        for _ in 0..n {
            let (corps, centre) = (Corps(l.i32()?), Corps(l.i32()?));
            // Un corps se rattache au barycentre ou à un corps déjà lu : aucune boucle possible.
            if corps == Corps::BARYCENTRE || segments.iter().any(|s| s.corps == corps) {
                return Err(Format("corps en double"));
            }
            if centre != Corps::BARYCENTRE && !segments.iter().any(|s| s.corps == centre) {
                return Err(Format("centre inconnu"));
            }
            let loi = match l.octets(1)?[0] {
                0 => Loi::Tchebychev(Self::lire_tchebychev(&mut l, debut, fin)?),
                1 => {
                    let (suivi, facteur) = (Corps(l.i32()?), l.reel()?);
                    if !segments.iter().any(|s| s.corps == suivi && s.centre == centre) {
                        return Err(Format("corps suivi inconnu"));
                    }
                    Loi::Proportionnelle { suivi, facteur }
                }
                _ => return Err(Format("genre de segment inconnu")),
            };
            segments.push(Segment { corps, centre, loi });
        }
        if !l.0.is_empty() {
            return Err(Format("octets en trop"));
        }
        Ok(Self {
            segments,
            debut: Instant::new(Duree::secondes(debut)),
            fin: Instant::new(Duree::secondes(fin)),
            source,
        })
    }

    fn lire_tchebychev(l: &mut Lecteur<'_>, debut: i64, fin: i64) -> Result<Tchebychev, ErreurEphemeride> {
        use ErreurEphemeride::Format;
        let pas = i64::from(u32::from_le_bytes(l.fixe()?));
        let depart = l.i64()?;
        let n = u32::from_le_bytes(l.fixe()?);
        let par_axe = usize::from(l.octets(1)?[0]);
        let quantum = l.reel()?;
        if pas == 0 || quantum <= 0.0 || !(2..=32).contains(&par_axe) {
            return Err(Format("segment incohérent"));
        }
        let largeurs: Vec<usize> = l.octets(3 * par_axe)?.iter().map(|&o| o.into()).collect();
        if largeurs.iter().any(|w| !(1..=8).contains(w)) {
            return Err(Format("largeur de colonne"));
        }
        let couvre = i128::from(depart) + i128::from(pas) * i128::from(n);
        if depart > debut || couvre < i128::from(fin) {
            return Err(Format("segment plus court que la couverture"));
        }
        let taille: usize = largeurs.iter().sum();
        let total = taille
            .checked_mul(n as usize)
            .ok_or(Format("segment trop grand"))?;
        Ok(Tchebychev {
            debut: depart,
            pas,
            quantum,
            par_axe,
            largeurs,
            taille,
            donnees: l.octets(total)?.to_vec(),
        })
    }

    /// Provenance écrite dans le fichier.
    pub fn source(&self) -> &str {
        &self.source
    }
    /// Dates admises, bornes comprises.
    pub fn couverture(&self) -> (Instant<Tdb>, Instant<Tdb>) {
        (self.debut, self.fin)
    }
    pub fn corps(&self) -> impl Iterator<Item = Corps> + '_ {
        self.segments.iter().map(|s| s.corps)
    }

    fn segment(&self, corps: Corps) -> Result<&Segment, ErreurEphemeride> {
        self.segments
            .iter()
            .find(|s| s.corps == corps)
            .ok_or(ErreurEphemeride::CorpsAbsent(corps))
    }

    fn relatif(&self, s: &Segment, t: Instant<Tdb>) -> Result<(Vec3, Vec3), ErreurEphemeride> {
        match &s.loi {
            Loi::Tchebychev(c) => Ok(c.etat(t.depuis_origine() - Duree::secondes(c.debut))),
            Loi::Proportionnelle { suivi, facteur } => {
                let (p, v) = self.relatif(self.segment(*suivi)?, t)?;
                Ok((p * *facteur, v * *facteur))
            }
        }
    }

    pub fn etat(&self, corps: Corps, t: Instant<Tdb>) -> Result<Etat, ErreurEphemeride> {
        if t < self.debut || t > self.fin {
            return Err(ErreurEphemeride::HorsCouverture);
        }
        let (mut position, mut vitesse) = (Vec3::NUL, Vec3::NUL);
        let mut c = corps;
        while c != Corps::BARYCENTRE {
            let s = self.segment(c)?;
            let (p, v) = self.relatif(s, t)?;
            (position, vitesse) = (position + p, vitesse + v);
            c = s.centre;
        }
        Ok(Etat {
            position: Position::new(position),
            vitesse: Vitesse::new(vitesse),
        })
    }

    /// Le corps tel que sa lumière arrive à `observateur` à l'instant `t`.
    pub fn vue(
        &self,
        corps: Corps,
        observateur: Position<Barycentrique>,
        t: Instant<Tdb>,
    ) -> Result<Vue, ErreurEphemeride> {
        let (mut depart, mut trajet) = (t, 0.0);
        loop {
            let vers = self.etat(corps, depart)?.position - observateur;
            let nouveau = vers.v.norme() / VITESSE_LUMIERE;
            // Chaque tour divise l'erreur par c / v, dix mille au moins.
            if (nouveau - trajet).abs() < 1e-9 {
                return Ok(Vue { vers, depart });
            }
            trajet = nouveau;
            let d = Duree::depuis_secondes(trajet).ok_or(ErreurEphemeride::HorsCouverture)?;
            depart = t + -d;
        }
    }
}

/// Direction apparente pour un observateur en mouvement (aberration relativiste). `direction` est unitaire.
pub fn aberration(direction: Vec3, vitesse: Vitesse<Barycentrique>) -> Vec3 {
    let b = vitesse.v * (1.0 / VITESSE_LUMIERE);
    let inverse_gamma = kerr_mesures::math::racine((1.0 - b.scalaire(b)).max(0.0));
    let d = direction.scalaire(b);
    let k = 1.0 + d / (1.0 + inverse_gamma);
    (direction * inverse_gamma + b * k) * (1.0 / (1.0 + d))
}
