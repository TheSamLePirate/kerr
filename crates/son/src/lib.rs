//! Les sons du jeu, calculés un échantillon après l'autre. Aucun fichier, aucune carte son, aucune horloge : la même suite d'états donne les
//! mêmes échantillons, et tout s'essaie sans rien faire entendre.
//!
//! `Table::remplir` tourne dans le rappel de la carte son : ni mémoire demandée, ni verrou, ni attente.

mod bruit;

use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use bruit::{Bande, Hasard, Rose};

/// Ce que l'oreille a autour d'elle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Etat {
    /// Densité de l'air, 1 au niveau de la mer, 0 dans le vide : rien ne s'y propage.
    pub air: f32,
    /// Vitesse de l'oreille dans l'air [m/s].
    pub vitesse: f32,
    /// Hauteur au-dessus du sol [m]. Le vent y accroche le relief.
    pub hauteur: f32,
    /// Volume choisi, de 0 à 1. Zéro aussi quand le monde est arrêté ou la fenêtre derrière.
    pub volume: f32,
    /// Volume des sons d'interface, de 0 à 1.
    pub interface: f32,
}

/// Petits sons de l'interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Le choix passe à une autre ligne.
    Passer,
    Valider,
    Prevenir,
}

/// Le fil du jeu écrit, celui du son lit. Chaque valeur est seule : aucune n'a besoin des autres pour être juste.
#[derive(Debug, Default)]
pub struct Consignes {
    valeurs: [AtomicU32; 5],
    /// Nombre de demandes de chaque signal depuis le début.
    signaux: [AtomicU32; 3],
}

impl Consignes {
    pub fn donner(&self, e: &Etat) {
        for (a, v) in self
            .valeurs
            .iter()
            .zip([e.air, e.vitesse, e.hauteur, e.volume, e.interface])
        {
            a.store(if v.is_finite() { v } else { 0.0 }.to_bits(), Ordering::Relaxed);
        }
    }
    pub fn signaler(&self, s: Signal) {
        self.signaux[s as usize].fetch_add(1, Ordering::Relaxed);
    }
    fn lire(&self) -> Etat {
        let v = |i: usize| f32::from_bits(self.valeurs[i].load(Ordering::Relaxed));
        Etat {
            air: v(0).clamp(0.0, 1.5),
            vitesse: v(1).clamp(0.0, VITESSE_MAX),
            hauteur: v(2).max(0.0),
            volume: v(3).clamp(0.0, 1.0),
            interface: v(4).clamp(0.0, 1.0),
        }
    }
}

/// Au-delà [m/s], la caméra va plus vite que tout ce qui vole dans l'air : elle ne fait pas plus de bruit.
const VITESSE_MAX: f32 = 340.0;
/// Brise qui reste quand on ne bouge pas [m/s], près du sol puis en altitude.
const BRISE: (f32, f32) = (3.0, 8.0);
/// Plus fort échantillon rendu. Le reste de la marge est pour la conversion de la carte son.
const PLAFOND: f32 = 0.89;
/// Échantillons entre deux lectures des consignes.
const PAS: usize = 32;

/// Une note courte.
#[derive(Clone, Copy, Debug, Default)]
struct Note {
    phase: f32,
    pas: f32,
    force: f32,
    /// Ce qui reste de la note d'un échantillon au suivant.
    chute: f32,
    gain: f32,
}

/// Vent d'une oreille : un grondement, un souffle, un sifflement.
struct Oreille {
    hasard: Hasard,
    /// Un bruit par couche : deux couches tirées du même bruit s'annulent là où elles se croisent, et l'on entend un creux.
    roses: [Rose; 2],
    seuil: Bande,
    grave: Bande,
    souffle: Bande,
    siffle: Bande,
    /// Rafale propre à cette oreille, autour de zéro.
    rafale: f32,
}

pub struct Table {
    consignes: Arc<Consignes>,
    frequence: f32,
    oreilles: [Oreille; 2],
    commun: Hasard,
    /// Rafale commune aux deux oreilles, lente, et son but.
    rafale: f32,
    but: f32,
    /// États lissés : rien ne saute, sinon on entendrait un clic.
    vent: f32,
    vitesse: f32,
    signal: f32,
    notes: [Note; 4],
    vus: [u32; 3],
}

impl Table {
    /// `frequence` : échantillons par seconde de la carte son.
    pub fn new(consignes: Arc<Consignes>, frequence: f32) -> Self {
        let oreille = |graine| Oreille {
            hasard: Hasard::new(graine),
            roses: Default::default(),
            seuil: Bande::default(),
            grave: Bande::default(),
            souffle: Bande::default(),
            siffle: Bande::default(),
            rafale: 0.0,
        };
        let vus = std::array::from_fn(|i| consignes.signaux[i].load(Ordering::Relaxed));
        Self {
            consignes,
            frequence: frequence.max(8000.0),
            oreilles: [oreille(0x9e37_79b9), oreille(0x7f4a_7c15)],
            commun: Hasard::new(0x1234_5678),
            rafale: 0.0,
            but: 0.0,
            vent: 0.0,
            vitesse: BRISE.0,
            signal: 0.0,
            notes: [Note::default(); 4],
            vus,
        }
    }

    /// Remplit des échantillons entrelacés. Deux voix au plus ; une carte à une voix reçoit leur moyenne, les autres voix restent muettes.
    pub fn remplir(&mut self, sortie: &mut [f32], voix: usize) {
        let voix = voix.max(1);
        for bloc in sortie.chunks_mut(PAS * voix) {
            let e = self.consignes.lire();
            self.ecouter_les_signaux();
            self.regler(&e);
            let but_vent = force_du_vent(&e, self.vitesse * (1.0 + 0.35 * self.rafale)) * e.volume;
            // 60 ms pour suivre un geste, sans clic.
            let suivre = lissage(0.06, self.frequence);
            for cadre in bloc.chunks_mut(voix) {
                self.vent += (but_vent - self.vent) * suivre;
                self.signal += (e.interface - self.signal) * suivre;
                let n = self.sonner() * self.signal;
                let [g, d] = [0, 1].map(|i| {
                    let o = &mut self.oreilles[i];
                    let [a, b] = &mut o.roses;
                    let grave = o.grave.passer(a.passer(o.hasard.suivant())).bas;
                    let souffle = o.souffle.passer(b.passer(o.hasard.suivant())).milieu;
                    let siffle = o.siffle.passer(o.hasard.suivant()).milieu;
                    let air = o.seuil.passer(2.2 * grave + 1.9 * souffle + 0.14 * siffle).haut;
                    plafonner(air * self.vent * (1.0 + 0.25 * o.rafale) + n)
                });
                match cadre {
                    [x] => *x = 0.5 * (g + d),
                    [a, b, reste @ ..] => {
                        (*a, *b) = (g, d);
                        reste.fill(0.0);
                    }
                    [] => {}
                }
            }
        }
    }

    /// Rafales et couleur du vent, une fois par bloc.
    fn regler(&mut self, e: &Etat) {
        let duree = PAS as f32 / self.frequence;
        // Un nouveau but toutes les deux secondes environ : le vent ne respire jamais en mesure.
        if self.commun.entre_zero_et_un() < duree / 2.0 {
            self.but = self.commun.suivant();
        }
        self.rafale += (self.but - self.rafale) * (duree / 0.9);
        for o in &mut self.oreilles {
            o.rafale += (o.hasard.suivant() * 6.0 - o.rafale) * (duree / 0.25);
            o.rafale = o.rafale.clamp(-1.0, 1.0);
        }
        // Près du sol, le vent est freiné ; cinq cents mètres plus haut, il ne l'est plus.
        let libre = (e.hauteur / 500.0).clamp(0.0, 1.0);
        let brise = BRISE.0 + (BRISE.1 - BRISE.0) * libre;
        let v = hypot(e.vitesse, brise);
        self.vitesse += (v - self.vitesse) * (duree / 0.12).min(1.0);
        // Un tourbillon de taille donnée siffle d'autant plus haut que l'air va vite.
        let v = self.vitesse * (1.0 + 0.35 * self.rafale);
        let f = self.frequence;
        for o in &mut self.oreilles {
            // Sous 45 Hz, rien ne s'entend : cette énergie ne ferait que pousser la membrane.
            o.seuil.regler(45.0, 0.7, f);
            o.grave.regler(70.0 + 1.1 * v, 0.6, f);
            o.souffle.regler(260.0 + 5.5 * v, 0.9, f);
            o.siffle.regler(900.0 + 16.0 * v, 1.6, f);
        }
    }

    fn ecouter_les_signaux(&mut self) {
        for (i, s) in [Signal::Passer, Signal::Valider, Signal::Prevenir]
            .into_iter()
            .enumerate()
        {
            let n = self.consignes.signaux[i].load(Ordering::Relaxed);
            if n == self.vus[i] {
                continue;
            }
            // Dix demandes d'un coup n'en font qu'une.
            self.vus[i] = n;
            let notes: &[(f32, f32, f32)] = match s {
                Signal::Passer => &[(1180.0, 0.035, 0.05)],
                Signal::Valider => &[(660.0, 0.09, 0.08), (990.0, 0.14, 0.06)],
                Signal::Prevenir => &[(330.0, 0.16, 0.10), (311.0, 0.22, 0.08)],
            };
            for &(hauteur, duree, force) in notes {
                self.jouer(hauteur, duree, force);
            }
        }
    }

    fn jouer(&mut self, hauteur: f32, duree: f32, force: f32) {
        // La plus éteinte laisse sa place.
        let Some(n) = self
            .notes
            .iter_mut()
            .min_by(|a, b| (a.gain * a.force).total_cmp(&(b.gain * b.force)))
        else {
            return;
        };
        *n = Note {
            phase: 0.0,
            pas: TAU * hauteur / self.frequence,
            force,
            chute: 1.0 - lissage(duree, self.frequence),
            gain: 1.0,
        };
    }

    fn sonner(&mut self) -> f32 {
        let mut s = 0.0;
        for n in &mut self.notes {
            if n.gain < 1e-4 {
                n.gain = 0.0;
                continue;
            }
            // La montée se lit dans la phase : elle part de zéro, sans marche.
            s += n.phase.sin() * n.gain * n.force;
            n.phase += n.pas;
            if n.phase > TAU {
                n.phase -= TAU;
            }
            n.gain *= n.chute;
        }
        s
    }
}

/// Force du vent, de 0 à 1, par la pression qu'il exerce : ½ρv². L'oreille compte en rapports, d'où le logarithme.
fn force_du_vent(e: &Etat, v: f32) -> f32 {
    let pression = 0.5 * 1.225 * e.air * v * v;
    // Une brise s'entend à peine, 70 000 pascals remplissent tout : trente décibels d'écart, moins que dans la réalité.
    let db = -44.0 + 6.4 * (1.0 + 2.0 * pression).log10();
    let audible = (pression / 0.05).min(1.0);
    10.0_f32.powf(db / 20.0) * audible
}

/// Part du chemin faite à chaque échantillon pour arriver aux deux tiers en `duree` secondes.
fn lissage(duree: f32, frequence: f32) -> f32 {
    1.0 - (-1.0 / (duree * frequence)).exp()
}

fn hypot(a: f32, b: f32) -> f32 {
    (a * a + b * b).sqrt()
}

/// Laisse passer les sons ordinaires, arrondit les plus forts au lieu de les casser.
fn plafonner(x: f32) -> f32 {
    const DOUX: f32 = 0.6;
    if x.abs() <= DOUX {
        return x;
    }
    let reste = PLAFOND - DOUX;
    (DOUX + reste * ((x.abs() - DOUX) / reste).tanh()).copysign(x)
}

#[cfg(test)]
mod essais;
