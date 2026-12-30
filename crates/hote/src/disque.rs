use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;

use kerr_services::stockage::Disque;

/// Un dossier réel.
pub struct Dossier(PathBuf);

impl Dossier {
    pub fn ouvrir(chemin: impl Into<PathBuf>) -> io::Result<Self> {
        let chemin = chemin.into();
        fs::create_dir_all(&chemin)?;
        Ok(Self(chemin))
    }

    /// Un nom de fichier simple : ni chemin, ni remontée hors du dossier.
    fn chemin(&self, nom: &str) -> io::Result<PathBuf> {
        let interdit = nom.is_empty() || nom.starts_with('.') || nom.contains(['/', '\\', ':', '\0']);
        if interdit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("nom de fichier refusé : {nom:?}"),
            ));
        }
        Ok(self.0.join(nom))
    }
}

impl Disque for Dossier {
    fn lire(&self, nom: &str) -> io::Result<Vec<u8>> {
        fs::read(self.chemin(nom)?)
    }
    fn ecrire(&mut self, nom: &str, octets: &[u8]) -> io::Result<()> {
        File::create(self.chemin(nom)?)?.write_all(octets)
    }
    fn synchroniser(&mut self, nom: &str) -> io::Result<()> {
        File::options().write(true).open(self.chemin(nom)?)?.sync_all()
    }
    fn renommer(&mut self, de: &str, vers: &str) -> io::Result<()> {
        fs::rename(self.chemin(de)?, self.chemin(vers)?)
    }
    fn synchroniser_dossier(&mut self) -> io::Result<()> {
        // Windows n'ouvre pas un dossier comme un fichier : NTFS journalise lui-même ses renommages.
        if cfg!(windows) {
            Ok(())
        } else {
            File::open(&self.0)?.sync_all()
        }
    }
    fn supprimer(&mut self, nom: &str) -> io::Result<()> {
        fs::remove_file(self.chemin(nom)?)
    }
}
