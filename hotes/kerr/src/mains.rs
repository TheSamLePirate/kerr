//! Touches tenues enfoncées. Elles se lisent par leur place sur le clavier : ZQSD en AZERTY, WASD en QWERTY.

use std::collections::BTreeSet;

use kerr_langue::Langue;
use kerr_vue::elan::Elan;
use winit::keyboard::KeyCode;

/// Touche, axe et sens. Les trois premiers axes déplacent, les deux derniers tournent le regard.
const TENUES: [(KeyCode, usize, f64); 10] = [
    (KeyCode::KeyW, 0, 1.0),
    (KeyCode::KeyS, 0, -1.0),
    (KeyCode::KeyD, 1, 1.0),
    (KeyCode::KeyA, 1, -1.0),
    (KeyCode::KeyE, 2, 1.0),
    (KeyCode::KeyQ, 2, -1.0),
    (KeyCode::ArrowRight, 3, 1.0),
    (KeyCode::ArrowLeft, 3, -1.0),
    (KeyCode::ArrowUp, 4, 1.0),
    (KeyCode::ArrowDown, 4, -1.0),
];

/// Places dont l'aide dit la lettre, nommées comme sur un clavier américain.
const PLACES: [(KeyCode, &str); 8] = [
    (KeyCode::KeyW, "[W]"),
    (KeyCode::KeyA, "[A]"),
    (KeyCode::KeyS, "[S]"),
    (KeyCode::KeyD, "[D]"),
    (KeyCode::KeyQ, "[Q]"),
    (KeyCode::KeyE, "[E]"),
    (KeyCode::KeyX, "[X]"),
    (KeyCode::KeyZ, "[Z]"),
];
/// Ce que portent ces places sur les claviers courants : français, américain, allemand.
const CLAVIERS: [[char; 8]; 3] = [
    ['Z', 'Q', 'S', 'D', 'A', 'E', 'X', 'W'],
    ['W', 'A', 'S', 'D', 'Q', 'E', 'X', 'Z'],
    ['W', 'A', 'S', 'D', 'Q', 'E', 'X', 'Y'],
];

/// Les lettres du clavier de la personne, pour lui parler des siennes. Le système ne les dit pas d'avance : chaque appui en apprend une.
#[derive(Clone, Debug, Default)]
pub struct Lettres([Option<char>; 8]);

impl Lettres {
    pub fn apprendre(&mut self, place: KeyCode, lettre: &str) {
        let mut c = lettre.chars().flat_map(char::to_uppercase);
        if let (Some(i), Some(c), None) = (PLACES.iter().position(|p| p.0 == place), c.next(), c.next())
            && c.is_alphabetic()
        {
            self.0[i] = Some(c);
        }
    }
    /// Remplace chaque place d'un texte par sa lettre. Tant qu'aucun appui ne l'a démenti, le clavier est celui de la langue.
    pub fn placer(&self, l: Langue, texte: &str) -> String {
        let convient = |c: &&[char; 8]| self.0.iter().zip(*c).all(|(a, b)| a.is_none_or(|a| a == *b));
        let premier = match l {
            Langue::Francais => 0,
            Langue::Anglais => 1,
        };
        let choisi = CLAVIERS[premier..]
            .iter()
            .chain(&CLAVIERS[..premier])
            .find(convient)
            .unwrap_or(&CLAVIERS[premier]);
        (0..PLACES.len()).fold(texte.to_owned(), |t, i| {
            t.replace(PLACES[i].1, &self.0[i].unwrap_or(choisi[i]).to_string())
        })
    }
}

#[derive(Debug, Default)]
pub struct Mains {
    tenues: BTreeSet<KeyCode>,
    vite: bool,
}

impl Mains {
    /// Note une touche enfoncée ou relâchée. Faux : cette touche ne se tient pas.
    pub fn noter(&mut self, touche: KeyCode, enfoncee: bool) -> bool {
        if !TENUES.iter().any(|t| t.0 == touche) {
            return false;
        }
        if enfoncee {
            self.tenues.insert(touche);
        } else {
            self.tenues.remove(&touche);
        }
        true
    }
    pub fn accelerer(&mut self, vite: bool) {
        self.vite = vite;
    }
    /// Une touche relâchée pendant qu'une autre fenêtre a le clavier ne se voit pas : on lâche tout.
    pub fn lacher(&mut self) {
        self.tenues.clear();
    }
    pub fn elan(&self) -> Elan {
        let mut axes = [0.0; 5];
        for (t, axe, sens) in TENUES {
            if self.tenues.contains(&t) {
                axes[axe] += sens;
            }
        }
        let [a, b, c, d, e] = axes;
        Elan {
            deplacement: [a, b, c],
            rotation: [d, e],
            // Sans touche tenue, Maj seule ne demande rien.
            vite: self.vite && !self.tenues.is_empty(),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn l_aide_dit_les_lettres_du_clavier() {
        let t = "[W] [A] [S] [D]  [Q] [E]  [X] [Z]";
        let mut c = Lettres::default();
        assert_eq!(c.placer(Langue::Francais, t), "Z Q S D  A E  X W");
        assert_eq!(c.placer(Langue::Anglais, t), "W A S D  Q E  X Z");
        // Jeu en anglais, clavier français : la première touche suffit à le voir.
        c.apprendre(KeyCode::KeyW, "z");
        assert_eq!(c.placer(Langue::Anglais, t), "Z Q S D  A E  X W");
        // Jeu en français, clavier allemand.
        let mut c = Lettres::default();
        c.apprendre(KeyCode::KeyZ, "y");
        assert_eq!(c.placer(Langue::Francais, t), "W A S D  Q E  X Y");
        // Ni les accents composés, ni les autres touches ne trompent.
        let mut c = Lettres::default();
        c.apprendre(KeyCode::KeyW, "");
        c.apprendre(KeyCode::KeyW, "12");
        c.apprendre(KeyCode::KeyW, "&");
        c.apprendre(KeyCode::KeyH, "b");
        assert_eq!(c.placer(Langue::Francais, "[W]"), "Z");
    }

    #[test]
    fn les_touches_tenues_se_composent_et_se_lachent() {
        let mut m = Mains::default();
        m.accelerer(true);
        assert_eq!(m.elan(), Elan::default());
        assert!(!m.noter(KeyCode::KeyH, true));
        for t in [KeyCode::KeyW, KeyCode::KeyW, KeyCode::KeyA, KeyCode::ArrowUp] {
            assert!(m.noter(t, true));
        }
        let e = Elan {
            deplacement: [1.0, -1.0, 0.0],
            rotation: [0.0, 1.0],
            vite: true,
        };
        assert_eq!(m.elan(), e);
        // Deux touches contraires s'annulent. En lâcher une rend l'autre.
        m.noter(KeyCode::KeyD, true);
        assert_eq!(m.elan().deplacement, [1.0, 0.0, 0.0]);
        m.noter(KeyCode::KeyA, false);
        assert_eq!(m.elan().deplacement, [1.0, 1.0, 0.0]);
        m.lacher();
        assert_eq!(m.elan(), Elan::default());
    }
}
