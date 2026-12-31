use std::time::Duration;

use kerr_mesures::temps::{Duree, FLICKS_PAR_SECONDE, Instant, Monotone};

/// Horloge monotone, comptée depuis sa création.
#[derive(Clone, Copy, Debug)]
pub struct Horloge(std::time::Instant);

impl Horloge {
    #[allow(clippy::disallowed_methods, reason = "seul endroit où l'heure est lue")]
    pub fn demarrer() -> Self {
        Self(std::time::Instant::now())
    }

    pub fn maintenant(&self) -> Instant<Monotone> {
        Instant::new(convertir(self.0.elapsed()))
    }

    /// Rend la main à l'heure dite, au dixième de milliseconde. Le système réveille trop tard, d'un cinquième de l'attente sur certains Mac : on
    /// dort par parts, de plus en plus courtes, puis on veille la dernière demi-milliseconde.
    pub fn attendre(&self, heure: Instant<Monotone>) {
        loop {
            let reste = (heure - self.maintenant()).en_secondes();
            if reste <= 0.0 {
                return;
            }
            if reste > 5e-4 {
                std::thread::sleep(Duration::from_secs_f64(reste * 0.75));
            } else {
                std::hint::spin_loop();
            }
        }
    }
}

/// Au flick inférieur : une nanoseconde vaut 0,7056 flick.
fn convertir(d: Duration) -> Duree {
    // Tient sur 128 bits : 2⁶⁴ s × 7·10¹⁷ < 2¹²⁷.
    Duree::flicks((d.as_nanos() as i128) * FLICKS_PAR_SECONDE / 1_000_000_000)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn conversion_exacte() {
        assert_eq!(
            convertir(Duration::from_millis(12_345)),
            Duree::fraction(12_345, 1000).unwrap()
        );
        assert_eq!(convertir(Duration::from_nanos(10)), Duree::flicks(7));
        assert!(convertir(Duration::MAX) > Duree::secondes(i64::MAX));
    }

    #[test]
    fn elle_avance() {
        let h = Horloge::demarrer();
        let a = h.maintenant();
        std::thread::sleep(Duration::from_millis(5));
        assert!(h.maintenant() - a >= Duree::fraction(5, 1000).unwrap());
    }

    /// Jamais trop tôt, et d'ordinaire à moins d'une milliseconde. Sur Mac, un sommeil ordinaire de 25 ms en dure 29 à 31 en médiane. Les machines
    /// d'essais partagées, sous les autres systèmes, gâchent trop d'attentes pour qu'on y juge plus que la meilleure.
    #[test]
    fn reveil_a_l_heure() {
        let h = Horloge::demarrer();
        let mut retards: Vec<f64> = (0..20)
            .map(|_| {
                let heure = h.maintenant() + Duree::fraction(25, 1000).unwrap();
                h.attendre(heure);
                (h.maintenant() - heure).en_secondes()
            })
            .inspect(|r| assert!(*r >= 0.0))
            .collect();
        retards.sort_by(f64::total_cmp);
        let retard = retards[if cfg!(target_os = "macos") { 10 } else { 0 }];
        assert!(retard < 1e-3, "{retard} s de retard");
        h.attendre(Instant::new(Duree::ZERO));
    }
}
