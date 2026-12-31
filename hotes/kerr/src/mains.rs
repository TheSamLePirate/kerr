//! Touches tenues enfoncées. Elles se lisent par leur place sur le clavier : ZQSD en AZERTY, WASD en QWERTY.

use std::collections::BTreeSet;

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
