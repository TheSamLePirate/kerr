use kerr_mesures::temps::{Duree, Instant, Monotone};

/// Horloge monotone, comptée depuis sa création.
#[derive(Clone, Copy, Debug)]
pub struct Horloge(std::time::Instant);

impl Horloge {
    #[allow(clippy::disallowed_methods, reason = "seul endroit où l'heure est lue")]
    pub fn demarrer() -> Self {
        Self(std::time::Instant::now())
    }

    pub fn maintenant(&self) -> Instant<Monotone> {
        let d = self.0.elapsed();
        // 1 flick = 1/705,6 µs : la nanoseconde s'arrondit au flick inférieur.
        let flicks = i128::from(d.subsec_nanos()) * kerr_mesures::temps::FLICKS_PAR_SECONDE / 1_000_000_000;
        Instant::new(Duree::secondes(d.as_secs().min(i64::MAX as u64) as i64) + Duree::flicks(flicks))
    }
}
