//! Épreuves sur l'adaptateur de cette machine. Uniquement là où une API retenue existe : ailleurs, `kerr-sonde` dit
//! « NON EXÉCUTÉ » au lieu de réussir à vide.
#![cfg(any(target_os = "macos", windows))]

use kerr_rendu::epreuves::{EPREUVES, perte_et_reprise, shader_invalide};
use kerr_rendu::peripherique::{Adaptateur, ErreurGpu, Peripherique};

/// Matériel si possible, sinon le rendu logiciel du système. Un hôte sans aucun des deux échoue : c'est voulu.
fn ouvrir() -> Result<Peripherique, ErreurGpu> {
    Peripherique::ouvrir(Adaptateur::Materiel).or_else(|_| Peripherique::ouvrir(Adaptateur::Logiciel))
}

#[test]
fn chaque_epreuve_passe_et_voit_son_defaut() {
    let p = ouvrir().unwrap();
    println!("{}", p.fiche());
    for e in &EPREUVES {
        assert_eq!(e.juger(&p), Ok(()), "{}", e.nom);
    }
}

#[test]
fn les_pannes_sont_des_erreurs_pas_des_paniques() {
    let p = ouvrir().unwrap();
    assert_eq!(shader_invalide(&p), Ok(()));
    assert_eq!(p.perte(), None);
    assert_eq!(perte_et_reprise(p, ouvrir), Ok(()));
}
