//! Un ordre suivi du geste à l'image, par la seule identité qu'il porte. Temps virtuel : résultat exact.

use kerr_mesures::temps::{Duree, Instant};
use kerr_services::trace::{Latences, Traces};
use kerr_session::{IdOrdre, Issue, Nature};

use crate::j01::{impulsion_du_joueur, ouvrir};

/// Joue `images` images à 60 Hz. Un geste arrive `avance` millisecondes avant chaque dixième image. `retard` est le
/// nombre d'images entre un instantané et son affichage. `Err` si une image montre un ordre trop tôt.
pub fn mesurer(images: i64, avance: i64, retard: usize) -> Result<Latences, String> {
    let mut s = ouvrir(1);
    let mut traces: Traces<IdOrdre> = Traces::new(256);
    let mut file = std::collections::VecDeque::new();
    let image = Duree::fraction(1, 60).ok_or("cadence")?;
    let mut numero = 0;
    for i in 1..=images {
        let t = Instant::new(Duree::flicks(image.en_flicks() * i128::from(i)));
        if i % 10 == 0 {
            let ordre = impulsion_du_joueur(&s, numero);
            numero += 1;
            let id = ordre.id.clone();
            traces.recevoir(id.clone(), t + -Duree::fraction(avance, 1000).ok_or("avance")?);
            let avant = s.journal().suivant();
            match s.soumettre(ordre) {
                Issue::Accepte { .. } => {
                    let engagement = s
                        .journal()
                        .depuis(avant)
                        .map_err(|l| format!("{l:?}"))?
                        .find(|e| {
                            matches!(e.nature, Nature::OrdreAccepte(_)) && e.cause.as_ref() == Some(&id)
                        })
                        .ok_or("engagement absent du journal")?;
                    traces.engager(&id, engagement.numero, t);
                }
                autre => return Err(format!("{autre:?}")),
            }
        }
        s.avancer(image);
        file.push_back(s.publier());
        if file.len() > retard {
            let vue = file.pop_front().ok_or("file vide")?;
            traces.presenter(vue.evenements, t);
        }
    }
    if let Some(p) = traces
        .parcours()
        .find(|p| p.presente < p.engage || p.engage < p.recu)
    {
        return Err(format!("parcours impossible : {p:?}"));
    }
    traces.latences().ok_or_else(|| "aucun ordre présenté".into())
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn la_latence_compte_les_images_de_retard() {
        for retard in 0..4 {
            let l = mesurer(600, 5, retard).unwrap();
            // 5 ms d'attente avant l'image, puis exactement `retard` images.
            let attendu = Duree::fraction(5, 1000).unwrap() + Duree::fraction(retard as i64, 60).unwrap();
            assert_eq!((l.mediane, l.max), (attendu, attendu), "{retard} images");
            assert_eq!(l.nombre, if retard == 0 { 60 } else { 59 });
        }
    }
}
