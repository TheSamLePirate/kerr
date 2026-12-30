//! Suite de gestes datés, pour rejouer un trajet et le mesurer sur la vraie application.

use kerr_jeu::commande::Commande;

#[derive(Clone, Debug, PartialEq)]
pub enum Etape {
    Jeu(Commande),
    /// L'image seule, puis l'image avec les textes.
    Photo(String),
    Ecran(String),
    Sauver,
    Ouvrir,
    /// Charge une scène par son nom, même si elle partage tout avec la précédente.
    Scene(String),
    /// Écrit les mesures depuis le dernier bilan, sous ce nom, puis les oublie.
    Bilan(String),
    /// Oublie les mesures faites jusque-là.
    Mesurer,
    Note(String),
    /// Change de scène autant de fois, puis compare les objets graphiques vivants.
    Endurance(u32),
    Quitter,
}

/// Lignes « seconde geste ». Les secondes comptent depuis la première image de la scène. `#` commence un commentaire.
pub fn lire(texte: &str) -> Result<Vec<(f64, Etape)>, String> {
    let mut etapes = Vec::new();
    let mut avant = 0.0;
    for (i, l) in texte.lines().enumerate() {
        let l = l.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let faute = || format!("ligne {} : « {l} » illisible", i + 1);
        let (t, geste) = l.split_once(char::is_whitespace).ok_or_else(faute)?;
        let t: f64 = t.parse().map_err(|_| faute())?;
        if !t.is_finite() || t < avant {
            return Err(format!("ligne {} : les secondes doivent croître", i + 1));
        }
        avant = t;
        let geste = geste.trim();
        let (verbe, reste) = geste.split_once(char::is_whitespace).unwrap_or((geste, ""));
        let etape = match (verbe, reste.trim()) {
            ("photo", f) if !f.is_empty() => Etape::Photo(f.into()),
            ("ecran", f) if !f.is_empty() => Etape::Ecran(f.into()),
            ("scene", s) if !s.is_empty() => Etape::Scene(s.into()),
            ("endurance", n) => Etape::Endurance(n.parse().map_err(|_| faute())?),
            ("bilan", n) if !n.is_empty() => Etape::Bilan(n.into()),
            ("note", n) => Etape::Note(n.into()),
            ("sauver", "") => Etape::Sauver,
            ("ouvrir", "") => Etape::Ouvrir,
            ("mesurer", "") => Etape::Mesurer,
            ("quitter", "") => Etape::Quitter,
            _ => Etape::Jeu(Commande::lire(geste).ok_or_else(faute)?),
        };
        etapes.push((t, etape));
    }
    Ok(etapes)
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn parcours_lisibles_et_fautifs() {
        let p = lire("# essai\n0 pause oui\n\n1.5 photo a b.png # vue\n2 scene eclipse-2026\n2 quitter\n")
            .unwrap();
        assert_eq!(p.len(), 4);
        assert_eq!(p[1], (1.5, Etape::Photo("a b.png".into())));
        assert_eq!(p[0], (0.0, Etape::Jeu(Commande::Pause(true))));
        for faux in [
            "pause oui",
            "0",
            "x pause oui",
            "0 voler",
            "2 quitter\n1 quitter",
            "0 photo",
            "nan quitter",
            "0 sauver ici",
        ] {
            assert!(lire(faux).is_err(), "{faux}");
        }
    }
}
