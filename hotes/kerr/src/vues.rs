//! Vues notées par la touche V, numérotées, dans le dossier `vues` des sauvegardes : la vue, deux images, et le moment qui y mène, à refilmer
//! par `kerr-capture vue-007-moment.txt <dossier>`.

use std::io::Write;
use std::path::Path;

use kerr_jeu::moment::Moment;

/// Écrit la vue, ses images, et met de quoi la citer dans le presse-papiers. Rend le message à montrer.
/// `images` : sans les textes, puis avec.
pub fn garder(
    dossier: &Path,
    m: &Moment,
    taille: (u32, u32),
    images: &(Vec<u8>, Vec<u8>),
) -> Result<String, String> {
    let faute = |e: std::io::Error| format!("Vue non notée : {e}");
    std::fs::create_dir_all(dossier).map_err(faute)?;
    // Le premier numéro libre. Le créer le réserve : une autre fenêtre ne le prendra pas.
    let (numero, mut fichier) = (1..100_000)
        .find_map(|n| {
            let f = dossier.join(format!("vue-{n:03}.txt"));
            let ouvert = std::fs::OpenOptions::new().write(true).create_new(true).open(f);
            match ouvert {
                Ok(o) => Some(Ok((n, o))),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                Err(e) => Some(Err(e)),
            }
        })
        .ok_or("Vue non notée : trop de vues")?
        .map_err(faute)?;
    let v = &m.vue;
    fichier.write_all(v.ecrire().as_bytes()).map_err(faute)?;
    drop(fichier);
    let nom = |suite: &str| dossier.join(format!("vue-{numero:03}{suite}"));
    crate::application::enregistrer(&images.0, taille, &nom(".png").display().to_string())?;
    crate::application::enregistrer(&images.1, taille, &nom("-ecran.png").display().to_string())?;
    std::fs::write(nom("-moment.txt"), m.ecrire()).map_err(faute)?;
    let citation = format!(
        "Vue {numero} de Kerr : {}. Fichier : {}. Les {:.0} s d'avant : vue-{numero:03}-moment.txt, à côté",
        v.resume(),
        sans_nom(&nom(".txt")),
        m.duree().en_secondes()
    );
    Ok(match kerr_hote::presse_papiers::copier(&citation) {
        Ok(()) => format!("Vue {numero} notée et copiée : il suffit de coller"),
        Err(_) => format!("Vue {numero} notée dans {}", sans_nom(dossier)),
    })
}

/// Le chemin avec « ~ » pour le dossier personnel : il porte le nom de la personne.
fn sans_nom(f: &Path) -> String {
    let chez = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    chez.and_then(|h| Some(format!("~/{}", f.strip_prefix(h).ok()?.display())))
        .unwrap_or_else(|| f.display().to_string())
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn un_chemin_cite_ne_dit_pas_qui_joue() {
        let chez = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap();
        let cite = sans_nom(&Path::new(&chez).join("Kerr").join("vue-001.txt"));
        assert!(cite.starts_with("~/Kerr") && !cite.contains(&chez), "{cite}");
        assert_eq!(sans_nom(Path::new("ailleurs/x.txt")), "ailleurs/x.txt");
    }
}
