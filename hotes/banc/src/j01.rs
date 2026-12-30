//! Partie de sortie du jalon J01 : une orbite basse, des ordres acceptés, refusés, annulés et révoqués.

use kerr_mesures::identite::Nom;
use kerr_mesures::releve::{Empreinte, Puits, Releve};
use kerr_mesures::repere::{Position, Vec3, Vitesse};
use kerr_mesures::temps::{DateUtc, Duree, Instant};
use kerr_mesures::unite::Unite;
use kerr_monde::figure::WGS84;
use kerr_session::*;
use kerr_simulation::corps_libre::CorpsLibre;
use kerr_simulation::deux_corps::MU_TERRE;

/// État final attendu, au bit près, sur toute cible. Le changer invalide les relectures existantes.
const EMPREINTE: &str = "3ff5f8f18bd0c50fa76857f71ec10974";
/// Empreinte du fichier de sauvegarde de cette partie : le même octet pour octet sur toute cible.
const SAUVEGARDE: &str = "4a9eb3850ef6af58cb0f1a89139d8711";

fn nom(s: &str) -> Nom {
    Nom::new(s).expect("nom valide")
}
fn auteur(canal: Canal) -> Auteur {
    let n = match canal {
        Canal::Joueur => "banc:joueur",
        Canal::Crew => "banc:crew",
        Canal::Tars => "banc:tars",
        Canal::Automatisation => "banc:automate",
    };
    Auteur { canal, nom: nom(n) }
}

/// Une étape de la partie. Les durées sont réelles : chaque hôte les découpe à sa cadence.
enum Etape {
    Attendre(i64),
    /// Ordre, délai en secondes simulées, et ce qu'on attend de lui.
    Donner(Canal, Vec<Action>, Option<i64>, Attente),
    Annuler(Canal, u64),
}
use Etape::*;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Attente {
    Accepte,
    Differe,
    Refuse,
}

fn impulsion(axe: &str, dv: f64) -> Action {
    let a = Action::new(&nom("banc:temoin"), "orbite.impulsion");
    let a = if axe == "prograde" {
        a
    } else {
        a.avec("prograde", Valeur::Nombre(0.0, Unite::Noeud))
    };
    a.avec(axe, Valeur::Nombre(dv, Unite::MetreParSeconde))
}
fn sur_session(action: &str) -> Action {
    Action::new(&cible_session(), action)
}
fn date(a: i32, m: u8, j: u8, h: u8) -> DateUtc {
    DateUtc::new(a, m, j, h, 0, 0).expect("date valide")
}

fn partie(fautif: bool) -> Vec<Etape> {
    let regime = |x| sur_session("temps.regime").avec("facteur", Valeur::Nombre(x, Unite::SansUnite));
    let pause = |p| sur_session("temps.pause").avec("active", Valeur::Booleen(p));
    let changer = |d| sur_session("date.changer").avec("date", Valeur::Date(d));
    let dv = if fautif { 35.000_001 } else { 35.0 };
    use {Attente::*, Canal::*};
    vec![
        Attendre(2),
        Donner(Joueur, vec![regime(50.0)], None, Accepte),
        Donner(Tars, vec![impulsion("prograde", dv)], Some(601), Differe),
        Donner(Tars, vec![impulsion("radiale", 80.0)], Some(700), Differe),
        Attendre(3),
        Annuler(Tars, 1),
        // Crew n'a pas le droit de piloter, et freiner autant ferait rentrer le témoin dans l'atmosphère.
        Donner(Crew, vec![impulsion("prograde", 1.0)], None, Refuse),
        Donner(
            Joueur,
            vec![changer(date(2030, 1, 1, 0)), impulsion("prograde", -3000.0)],
            None,
            Refuse,
        ),
        Attendre(20),
        Donner(Joueur, vec![impulsion("normale", 12.5)], None, Accepte),
        Donner(Joueur, vec![pause(true)], None, Accepte),
        Attendre(4),
        Donner(Joueur, vec![pause(false)], None, Accepte),
        Donner(Tars, vec![impulsion("prograde", 400.0)], Some(900), Differe),
        // Le joueur coupe tout : la manœuvre de TARS ne doit jamais partir.
        Donner(Joueur, vec![sur_session("automatismes.couper")], None, Accepte),
        Attendre(40),
        Donner(Joueur, vec![changer(date(2067, 1, 1, 6))], None, Accepte),
        Attendre(60),
    ]
}

/// Petite impulsion du joueur, préparée sous les générations courantes.
pub fn impulsion_du_joueur(s: &Session, numero: u64) -> Ordre {
    Ordre {
        id: IdOrdre {
            auteur: auteur(Canal::Joueur),
            numero,
        },
        session: s.id(),
        actions: vec![impulsion("normale", 0.1)],
        quand: Quand::Maintenant,
        expire: None,
        attendu: Attendu {
            monde: Some(s.generation_monde()),
            autorite: Some(s.generation_autorite()),
        },
    }
}

pub fn ouvrir(id: u64) -> Session {
    let t0 = date(2026, 12, 30, 20).vers_tai().expect("après 1972").0.vers_tt();
    let mut s = Session::new(IdSession(id), t0);
    use Permission::*;
    s.accorder(auteur(Canal::Joueur), [Temps, Monde, Pilotage, Securite]);
    s.accorder(auteur(Canal::Tars), [Temps, Pilotage]);
    s.accorder(auteur(Canal::Crew), [Temps]);
    // 420 km, inclinaison 51,6° : l'orbite de l'ISS, circulaire.
    let r = WGS84.demi_grand_axe().0 + 420_000.0;
    let v = (MU_TERRE / r).sqrt();
    let i = 51.6f64.to_radians();
    let (ci, si) = (kerr_mesures::math::cos(i), kerr_mesures::math::sin(i));
    let temoin = CorpsLibre::new(
        nom("sol:terre"),
        MU_TERRE,
        WGS84.demi_grand_axe().0 + 100_000.0,
        Instant::ORIGINE,
        Position::new(Vec3::new(r, 0.0, 0.0)),
        Vitesse::new(Vec3::new(0.0, v * ci, v * si)),
    )
    .expect("orbite valide");
    s.inscrire(nom("banc:temoin"), Box::new(temoin))
        .expect("session vide");
    s
}

/// Un hôte : sa session, sa cadence d'affichage, ses compteurs d'ordres.
struct Hote {
    session: Session,
    hz: i64,
    numeros: [u64; 4],
}

impl Hote {
    fn new(id: u64, hz: i64) -> Self {
        Self {
            session: ouvrir(id),
            hz,
            numeros: [0; 4],
        }
    }

    fn jouer(&mut self, etape: &Etape) -> Result<(), String> {
        let s = &mut self.session;
        match etape {
            Attendre(secondes) => {
                let image = Duree::fraction(1, self.hz).ok_or("cadence inexacte")?;
                for _ in 0..secondes * self.hz {
                    s.avancer(image);
                    // Une vue à chaque image, comme en jeu : publier ne modifie rien.
                    s.publier();
                }
            }
            Donner(canal, actions, delai, attente) => {
                let numero = &mut self.numeros[*canal as usize];
                let ordre = Ordre {
                    id: IdOrdre {
                        auteur: auteur(*canal),
                        numero: *numero,
                    },
                    session: s.id(),
                    actions: actions.clone(),
                    quand: delai.map_or(Quand::Maintenant, |d| Quand::A(s.instant() + Duree::secondes(d))),
                    expire: None,
                    attendu: Attendu {
                        monde: Some(s.generation_monde()),
                        autorite: Some(s.generation_autorite()),
                    },
                };
                *numero += 1;
                let avant = s.releve_complet();
                let issue = s.soumettre(ordre);
                let obtenu = match issue {
                    Issue::Accepte { .. } => Attente::Accepte,
                    Issue::Differe { .. } => Attente::Differe,
                    Issue::Refuse(_) | Issue::Annule => Attente::Refuse,
                };
                if obtenu != *attente {
                    return Err(format!("{actions:?} : attendu {attente:?}, obtenu {issue:?}"));
                }
                if obtenu == Attente::Refuse
                    && let Some(champ) = avant.premier_ecart(&s.releve_complet())
                {
                    return Err(format!("un refus a modifié {champ}"));
                }
            }
            Annuler(canal, numero) => {
                if !s.annuler(&IdOrdre {
                    auteur: auteur(*canal),
                    numero: *numero,
                }) {
                    return Err(format!("ordre {numero} de {canal:?} introuvable à l'annulation"));
                }
            }
        }
        Ok(())
    }
}

fn comparer(a: &Session, b: &Session) -> Result<(), String> {
    let (mut x, mut y) = (Releve::default(), Releve::default());
    a.decrire(&mut x);
    b.decrire(&mut y);
    match x.premier_ecart(&y) {
        None => Ok(()),
        Some(champ) => Err(format!(
            "sessions {:?} et {:?} divergent sur {champ}",
            a.id(),
            b.id()
        )),
    }
}

/// Contenus que cet hôte sait relire.
pub fn fabriques() -> Fabriques {
    Fabriques::from([(CorpsLibre::GENRE, CorpsLibre::relire as Fabrique)])
}

/// La partie J01 à 60 Hz, avec un point de contrôle par étape. `fautif` altère un ordre d'un micromètre par
/// seconde après l'enregistrement : un relecteur doit le voir.
pub fn enregistrer(fautif: bool) -> Result<Vec<u8>, String> {
    let mut hote = Hote::new(1, 60);
    let mut e = Enregistreur::new(&hote.session);
    for etape in partie(false) {
        hote.jouer(&etape)?;
        e.controler(&hote.session).map_err(|e| format!("{e:?}"))?;
    }
    let octets = e.clore(&hote.session).map_err(|e| format!("{e:?}"))?;
    if !fautif {
        return Ok(octets);
    }
    let mut d = Champ::decoder(&octets).map_err(|e| format!("{e:?}"))?;
    if remplacer(&mut d, 35.0, 35.000_001) {
        Ok(d.encoder())
    } else {
        Err("ordre à altérer introuvable".into())
    }
}

/// Remplace la première valeur réelle égale à `de`.
fn remplacer(c: &mut Champ, de: f64, par: f64) -> bool {
    match c {
        Champ::Reel(x) if *x == de => {
            *x = par;
            true
        }
        Champ::Liste(l) => l.iter_mut().any(|c| remplacer(c, de, par)),
        Champ::Objet(o) => o.values_mut().any(|c| remplacer(c, de, par)),
        _ => false,
    }
}

pub fn controler(fautif: bool) -> Result<String, String> {
    // Deux hôtes dans le même processus, à 60 et 144 images par seconde, une étape chacun.
    let (mut a, mut b) = (Hote::new(1, 60), Hote::new(2, 144));
    let depart = a.session.copier(IdSession(3));
    let debut = a.session.journal().suivant();
    for (x, y) in partie(false).iter().zip(&partie(fautif)) {
        a.jouer(x)?;
        b.jouer(y)?;
    }
    comparer(&a.session, &b.session)?;

    // La partie se rejoue depuis son journal.
    let mut relecture = depart;
    let evenements = a
        .session
        .journal()
        .depuis(debut)
        .map_err(|l| format!("journal tronqué : {l:?}"))?;
    relecture
        .rejouer(evenements, a.session.instant())
        .map_err(|e| format!("relecture : {e:?}"))?;
    comparer(&a.session, &relecture)?;

    // Fermée puis rouverte, elle reprend au même point. Le fichier est le même sur chaque hôte.
    let octets = a.session.sauvegarder();
    let ouverture = Session::ouvrir(&octets, IdSession(4), &fabriques()).map_err(|e| format!("{e:?}"))?;
    if !ouverture.absentes.is_empty() {
        return Err(format!("entités illisibles : {:?}", ouverture.absentes));
    }
    comparer(&a.session, &ouverture.session)?;
    let mut fichier = Empreinte::default();
    fichier.octets("sauvegarde", &octets);
    if fichier.to_string() != SAUVEGARDE {
        return Err(format!("sauvegarde {fichier}, attendue {SAUVEGARDE}"));
    }

    let empreinte = a.session.empreinte().to_string();
    if empreinte != EMPREINTE {
        return Err(format!("empreinte {empreinte}, attendue {EMPREINTE}"));
    }
    let vue = a.session.publier();
    let mobile = &vue.mobiles[&nom("banc:temoin")][0];
    let (date, qualite) = DateUtc::depuis_tai(vue.date.vers_tai()).map_err(|e| format!("{e:?}"))?;
    Ok(format!(
        "J01 conforme : 60 Hz, 144 Hz et relecture identiques\n\
         instant accepté {} s, date {date} ({qualite:?})\n\
         position {:.3?} m\nempreinte {empreinte}\nsauvegarde {} octets, {fichier}",
        a.session.instant().depuis_origine().en_secondes(),
        mobile.position.v,
        octets.len()
    ))
}
