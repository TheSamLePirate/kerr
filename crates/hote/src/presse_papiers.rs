//! Presse-papiers du système, par l'outil que chacun fournit. Rien à lier, aucun code non sûr.

use std::io::Write;
use std::process::{Command, Stdio};

/// Remplace le contenu du presse-papiers par ce texte.
pub fn copier(texte: &str) -> std::io::Result<()> {
    // `clip` lit l'UTF-16 quand il porte sa marque. `pbcopy` suit la langue du terminal, absente d'un double-clic.
    let (outil, octets) = if cfg!(windows) {
        let o = std::iter::once(0xfeff).chain(texte.encode_utf16());
        ("clip", o.flat_map(u16::to_le_bytes).collect())
    } else {
        ("pbcopy", texte.as_bytes().to_vec())
    };
    let mut p = Command::new(outil)
        .env("LANG", "fr_FR.UTF-8")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut entree) = p.stdin.take() {
        entree.write_all(&octets)?;
    }
    let s = p.wait()?;
    if s.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("{outil} : {s}")))
    }
}
