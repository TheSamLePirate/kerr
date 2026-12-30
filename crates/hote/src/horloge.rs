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
}
