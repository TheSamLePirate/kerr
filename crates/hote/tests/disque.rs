use kerr_hote::disque::Dossier;
use kerr_services::stockage::{Disque, Source, publier, relire};

/// Dossier propre à l'essai, dont le nom contient une espace et un accent.
fn dossier(nom: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("kerr essai été {nom} {}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn publication_sur_un_vrai_disque() {
    let chemin = dossier("publier");
    let mut d = Dossier::ouvrir(&chemin).unwrap();
    let lire = |o: &[u8]| (!o.is_empty() && o[0] != b'?').then(|| o.to_vec());
    let valide = |o: &[u8]| !o.is_empty() && o[0] != b'?';
    for v in [&b"un"[..], b"deux", b"trois"] {
        publier(&mut d, "partie.kerr", "1", v, valide).unwrap();
        assert_eq!(
            relire(&d, "partie.kerr", lire),
            Some((v.to_vec(), Source::Courante))
        );
    }
    assert_eq!(d.lire("partie.kerr.precedent").unwrap(), b"deux");
    // Abîmée de l'extérieur : la précédente est rendue, et la suivante ne l'écrase pas avec l'abîmée.
    std::fs::write(chemin.join("partie.kerr"), "?").unwrap();
    assert_eq!(
        relire(&d, "partie.kerr", lire),
        Some((b"deux".to_vec(), Source::Precedente))
    );
    publier(&mut d, "partie.kerr", "1", b"quatre", valide).unwrap();
    assert_eq!(d.lire("partie.kerr.precedent").unwrap(), b"deux");
    // Aucun fichier temporaire ne reste.
    assert_eq!(std::fs::read_dir(&chemin).unwrap().count(), 2);
    std::fs::remove_dir_all(&chemin).unwrap();
}

#[test]
fn supprimer_retire_le_fichier() {
    let chemin = dossier("supprimer");
    let mut d = Dossier::ouvrir(&chemin).unwrap();
    d.ecrire("a", b"x").unwrap();
    d.supprimer("a").unwrap();
    assert_eq!(d.lire("a").unwrap_err().kind(), std::io::ErrorKind::NotFound);
    assert!(d.supprimer("a").is_err() && d.synchroniser("a").is_err());
    std::fs::remove_dir_all(&chemin).unwrap();
}

#[test]
fn un_nom_ne_sort_pas_du_dossier() {
    let chemin = dossier("noms");
    let mut d = Dossier::ouvrir(&chemin).unwrap();
    for nom in ["", "..", "../x", "a/b", "a\\b", "C:x", ".cache", "a\0b"] {
        assert_eq!(
            d.ecrire(nom, b"x").unwrap_err().kind(),
            std::io::ErrorKind::InvalidInput,
            "{nom:?}"
        );
    }
    assert_eq!(std::fs::read_dir(&chemin).unwrap().count(), 0);
    std::fs::remove_dir_all(&chemin).unwrap();
}
