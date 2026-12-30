//! Contributions d'essai. Elles éprouvent les contrats du noyau, elles ne préfigurent aucun appareil.
#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use kerr_mesures::identite::Nom;
use kerr_mesures::releve::Puits;
use kerr_mesures::temps::{DateUtc, Duree, Instant, Tt};
use kerr_mesures::unite::{Dimension, Unite};
use kerr_session::*;

pub fn nom(s: &str) -> Nom {
    Nom::new(s).unwrap()
}
pub fn date(a: i32, m: u8, j: u8) -> DateUtc {
    DateUtc::new(a, m, j, 12, 0, 0).unwrap()
}
pub fn tt(d: DateUtc) -> Instant<Tt> {
    d.vers_tai().unwrap().0.vers_tt()
}
pub fn auteur(canal: Canal) -> Auteur {
    let n = match canal {
        Canal::Joueur => "essai:joueur",
        Canal::Crew => "essai:crew",
        Canal::Tars => "essai:tars",
        Canal::Automatisation => "essai:automate",
    };
    Auteur { canal, nom: nom(n) }
}
pub const TOUT: [Permission; 4] = [
    Permission::Temps,
    Permission::Monde,
    Permission::Pilotage,
    Permission::Securite,
];

pub fn session(id: u64) -> Session {
    let mut s = Session::new(IdSession(id), tt(date(2026, 12, 30)));
    for c in [Canal::Joueur, Canal::Crew, Canal::Tars, Canal::Automatisation] {
        s.accorder(auteur(c), TOUT);
    }
    s
}

/// Un ordre immédiat, préparé sous les générations courantes de la session.
pub fn ordre(s: &Session, canal: Canal, numero: u64, actions: Vec<Action>) -> Ordre {
    Ordre {
        id: IdOrdre {
            auteur: auteur(canal),
            numero,
        },
        session: s.id(),
        actions,
        quand: Quand::Maintenant,
        expire: None,
        attendu: Attendu {
            monde: Some(s.generation_monde()),
            autorite: Some(s.generation_autorite()),
        },
    }
}
pub fn a(mut o: Ordre, t: Instant<kerr_mesures::temps::Simulation>) -> Ordre {
    o.quand = Quand::A(t);
    o
}
pub fn sim(secondes: f64) -> Instant<kerr_mesures::temps::Simulation> {
    Instant::new(Duree::depuis_secondes(secondes).unwrap())
}
pub fn pause(active: bool) -> Action {
    Action::new(&cible_session(), "temps.pause").avec("active", Valeur::Booleen(active))
}
pub fn regime(x: f64) -> Action {
    Action::new(&cible_session(), "temps.regime").avec("facteur", Valeur::Nombre(x, Unite::SansUnite))
}
pub fn changer_date(d: DateUtc) -> Action {
    Action::new(&cible_session(), "date.changer").avec("date", Valeur::Date(d))
}
pub fn couper() -> Action {
    Action::new(&cible_session(), "automatismes.couper")
}

/// Machine intégrée pas à pas : elle révèle tout découpage du temps qui dépendrait de l'affichage.
#[derive(Clone)]
pub struct Machine {
    pub x: f64,
    pub v: f64,
    pub consigne: f64,
    pub aide: bool,
    pub carburant: f64,
    pub treuil: bool,
    /// Témoin fautif : compteur partagé modifié pendant la préparation.
    pub fuite: Option<Arc<AtomicU64>>,
}

impl Machine {
    pub fn new(treuil: bool) -> Self {
        Self {
            x: 1.0,
            v: 0.0,
            consigne: 0.0,
            aide: false,
            carburant: 300.0,
            treuil,
            fuite: None,
        }
    }
}

const MACHINE: &[DescripteurAction] = &[
    DescripteurAction {
        nom: "machine.consigne",
        version: 1,
        permission: Permission::Pilotage,
        parametres: &[Parametre {
            nom: "altitude",
            genre: Genre::Nombre {
                dimension: Dimension::Longueur,
                min: -100.0,
                max: 5000.0,
            },
            requis: true,
        }],
    },
    DescripteurAction {
        nom: "machine.secours",
        version: 1,
        permission: Permission::Pilotage,
        parametres: &[],
    },
    DescripteurAction {
        nom: "machine.equiper",
        version: 2,
        permission: Permission::Pilotage,
        parametres: &[],
    },
];

impl Contribution for Machine {
    fn cloner(&self) -> Box<dyn Contribution> {
        Box::new(self.clone())
    }
    fn catalogue(&self) -> &'static [DescripteurAction] {
        MACHINE
    }
    fn preparer(&self, _: &Contexte, action: &ActionValidee) -> Result<Preparation, Refus> {
        if let Some(f) = &self.fuite {
            f.fetch_add(1, Ordering::Relaxed);
        }
        let mut suivant = self.clone();
        let effet = match action.nom {
            "machine.consigne" => {
                suivant.consigne = action.arguments.nombre("altitude").unwrap();
                suivant.aide = true;
                "machine.consigne_prise"
            }
            "machine.equiper" => {
                suivant.treuil = true;
                "machine.equipee"
            }
            // Le plein et le placement précèdent volontairement la garde, comme dans l'ancien jeu.
            "machine.secours" => {
                suivant.carburant = 400.0;
                suivant.x = 0.0;
                if !self.treuil {
                    return Err(Refus::choix("secours.treuil_absent", vec!["h145"]));
                }
                "secours.commence"
            }
            _ => unreachable!("action validée par le catalogue"),
        };
        Ok(Preparation {
            suivant: Box::new(suivant),
            effets: vec![effet],
        })
    }
    fn avancer(&mut self, pas: &Pas) {
        let dt = pas.duree().en_secondes();
        let but = if self.aide { self.consigne } else { self.x };
        self.v += ((but - self.x) - 0.3 * self.v * self.v.abs()) * dt;
        self.x += self.v * dt;
        self.carburant -= 0.05 * dt;
    }
    fn pas_max(&self) -> Option<Duree> {
        Duree::fraction(1, 120)
    }
    fn regime_max(&self) -> Option<Regime> {
        Regime::milliemes(8_000)
    }
    fn couper_automatismes(&mut self) {
        self.aide = false;
    }
    fn decrire(&self, p: &mut dyn Puits) {
        for (c, x) in [
            ("x", self.x),
            ("v", self.v),
            ("consigne", self.consigne),
            ("carburant", self.carburant),
        ] {
            p.reel(c, x);
        }
        p.booleen("aide", self.aide);
        p.booleen("treuil", self.treuil);
        if let Some(f) = &self.fuite {
            p.entier("fuite", f.load(Ordering::Relaxed).into());
        }
    }
    fn sauver(&self) -> Bloc {
        let r = Champ::Reel;
        Bloc {
            genre: "essai:machine",
            version: 1,
            champs: Champ::objet([
                ("x", r(self.x)),
                ("v", r(self.v)),
                ("consigne", r(self.consigne)),
                ("aide", Champ::Booleen(self.aide)),
                ("carburant", r(self.carburant)),
                ("treuil", Champ::Booleen(self.treuil)),
            ]),
        }
    }
    fn publier(&self, _: &Contexte) -> Vec<EtatMobile> {
        Vec::new()
    }
}

pub fn consigne(cible: &str, x: f64, u: Unite) -> Action {
    Action::new(&nom(cible), "machine.consigne").avec("altitude", Valeur::Nombre(x, u))
}
pub fn secours(cible: &str) -> Action {
    Action::new(&nom(cible), "machine.secours")
}

/// Mobile vertical soumis à une pesanteur constante : son pas est exact, donc l'instant du contact aussi.
#[derive(Clone)]
pub struct Balle {
    pub z: f64,
    pub v: f64,
    pub posee: bool,
    /// Mobile à suivre : lu au début de chaque pas.
    pub suit: Vec<Nom>,
    pub vu: f64,
    /// Témoin fautif : décalage ajouté à l'instant annoncé, en flicks.
    pub defaut: Option<i128>,
}

pub const PESANTEUR: f64 = -10.0;
pub const AXES_BALLE: &[DescripteurAxe] = &[DescripteurAxe {
    nom: "poussee",
    min: -1.0,
    max: 1.0,
    neutre: 0.0,
    permission: Permission::Pilotage,
    expiration: Duree::secondes(1),
}];

impl Balle {
    pub fn new(z: f64) -> Self {
        Self {
            z,
            v: 0.0,
            posee: false,
            suit: Vec::new(),
            vu: 0.0,
            defaut: None,
        }
    }
    fn acceleration(&self, pas: &Pas) -> f64 {
        PESANTEUR + 5.0 * pas.axe("poussee").unwrap().valeur
    }
}

impl Contribution for Balle {
    fn cloner(&self) -> Box<dyn Contribution> {
        Box::new(self.clone())
    }
    fn catalogue(&self) -> &'static [DescripteurAction] {
        &[]
    }
    fn preparer(&self, _: &Contexte, a: &ActionValidee) -> Result<Preparation, Refus> {
        Err(Refus::ActionInconnue(a.nom.into()))
    }
    fn axes(&self) -> &'static [DescripteurAxe] {
        AXES_BALLE
    }
    fn lectures(&self) -> &[Nom] {
        &self.suit
    }
    fn pas_max(&self) -> Option<Duree> {
        Duree::fraction(1, 50)
    }
    fn avancer(&mut self, pas: &Pas) {
        if let Some(cible) = self.suit.first() {
            self.vu = pas.voir(cible).map_or(-1.0, |e| e[0].position.v.z);
        }
        assert!(pas.axe("inconnu").is_none());
        if !self.posee {
            let (a, dt) = (self.acceleration(pas), pas.duree().en_secondes());
            self.z += self.v * dt + a * dt * dt / 2.0;
            self.v += a * dt;
        }
    }
    fn prochain_evenement(&self, pas: &Pas) -> Option<Instant<kerr_mesures::temps::Simulation>> {
        if let Some(d) = self.defaut {
            return Some(pas.debut.instant + Duree::flicks(d));
        }
        // Racine positive de z + v t + a t²/2, écrite sans soustraction de valeurs voisines.
        let a = self.acceleration(pas);
        let d = self.v * self.v - 2.0 * a * self.z;
        if self.posee || a >= 0.0 || d < 0.0 {
            return None;
        }
        let q = -(self.v + d.sqrt().copysign(self.v));
        let t = if self.v >= 0.0 { q / a } else { 2.0 * self.z / q };
        Duree::depuis_secondes(t)
            .map(|t| pas.debut.instant + t)
            .filter(|t| *t > pas.debut.instant && *t <= pas.fin.instant)
    }
    fn evenement(&mut self, _: &Contexte) -> Vec<&'static str> {
        self.z = 0.0;
        self.v *= -0.5;
        self.posee = self.v < 0.5;
        if self.posee {
            vec!["balle.contact", "balle.posee"]
        } else {
            vec!["balle.contact"]
        }
    }
    fn couper_automatismes(&mut self) {}
    fn decrire(&self, p: &mut dyn Puits) {
        for (c, x) in [("z", self.z), ("v", self.v), ("vu", self.vu)] {
            p.reel(c, x);
        }
        p.booleen("posee", self.posee);
    }
    fn sauver(&self) -> Bloc {
        let champs = Champ::objet([
            ("z", Champ::Reel(self.z)),
            ("v", Champ::Reel(self.v)),
            ("posee", Champ::Booleen(self.posee)),
        ]);
        Bloc {
            genre: "essai:balle",
            version: 1,
            champs,
        }
    }
    fn publier(&self, _: &Contexte) -> Vec<EtatMobile> {
        use kerr_mesures::repere::{Position, Vec3, Vitesse};
        vec![EtatMobile {
            corps: nom("essai:sol"),
            position: Position::new(Vec3::new(0.0, 0.0, self.z)),
            vitesse: Vitesse::new(Vec3::new(0.0, 0.0, self.v)),
        }]
    }
}

pub fn tenue(s: &Session, canal: Canal, cible: &str, valeur: Option<f64>) -> Tenue {
    Tenue {
        session: s.id(),
        auteur: auteur(canal),
        cible: nom(cible),
        axe: "poussee".into(),
        valeur,
        autorite: Some(s.generation_autorite()),
    }
}
pub fn hauteur(s: &Session, cible: &str) -> f64 {
    s.publier().mobiles[&nom(cible)][0].position.v.z
}

pub fn relire_machine(version: u32, c: &Champ) -> Option<Box<dyn Contribution>> {
    let m = Machine {
        x: c.reel("x")?,
        v: c.reel("v")?,
        consigne: c.reel("consigne")?,
        aide: c.booleen("aide")?,
        carburant: c.reel("carburant")?,
        treuil: c.booleen("treuil")?,
        fuite: None,
    };
    (version == 1).then(|| Box::new(m) as Box<dyn Contribution>)
}
pub fn relire_balle(version: u32, c: &Champ) -> Option<Box<dyn Contribution>> {
    let b = Balle {
        v: c.reel("v")?,
        posee: c.booleen("posee")?,
        ..Balle::new(c.reel("z")?)
    };
    (version == 1).then(|| Box::new(b) as Box<dyn Contribution>)
}
pub fn fabriques() -> Fabriques {
    Fabriques::from([
        ("essai:machine", relire_machine as Fabrique),
        ("essai:balle", relire_balle),
    ])
}
