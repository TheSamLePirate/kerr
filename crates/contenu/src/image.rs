//! Photographies : JPEG décodé en octets, valeurs encores codées sRGB.

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::{ErreurContenu, erreur};

/// Côté le plus long admis : au-delà, une image hostile viderait la mémoire.
const COTE_MAX: usize = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Canaux {
    Gris,
    /// Deux grandeurs sans rapport.
    Deux,
    /// Quatre octets par point, le dernier à 255.
    Rgba,
}

impl Canaux {
    pub fn nombre(self) -> usize {
        match self {
            Self::Gris => 1,
            Self::Deux => 2,
            Self::Rgba => 4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub largeur: usize,
    pub hauteur: usize,
    pub canaux: Canaux,
    pub octets: Vec<u8>,
}

pub fn jpeg(nom: &str, octets: &[u8], canaux: Canaux) -> Result<Image, ErreurContenu> {
    let sortie = match canaux {
        Canaux::Gris => ColorSpace::Luma,
        Canaux::Deux => return paire(nom, octets),
        Canaux::Rgba => ColorSpace::RGBA,
    };
    let options = DecoderOptions::default()
        .set_max_width(COTE_MAX)
        .set_max_height(COTE_MAX)
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(sortie);
    let mut d = JpegDecoder::new_with_options(ZCursor::new(octets), options);
    let pixels = match d.decode() {
        Ok(p) => p,
        Err(e) => return erreur(nom, format!("{e:?}")),
    };
    let Some((largeur, hauteur)) = d.dimensions() else {
        return erreur(nom, "dimensions absentes");
    };
    if pixels.len() != largeur * hauteur * canaux.nombre() {
        return erreur(nom, "taille inattendue");
    }
    Ok(Image {
        largeur,
        hauteur,
        canaux,
        octets: pixels,
    })
}

/// Deux grandeurs rangées l'une sous l'autre dans une image grise : un JPEG en couleurs les mélangerait.
fn paire(nom: &str, octets: &[u8]) -> Result<Image, ErreurContenu> {
    let i = jpeg(nom, octets, Canaux::Gris)?;
    if !i.hauteur.is_multiple_of(2) {
        return erreur(nom, "deux grandeurs attendues, l'une sous l'autre");
    }
    let (haut, bas) = i.octets.split_at(i.octets.len() / 2);
    Ok(Image {
        largeur: i.largeur,
        hauteur: i.hauteur / 2,
        canaux: Canaux::Deux,
        octets: haut.iter().zip(bas).flat_map(|(&a, &b)| [a, b]).collect(),
    })
}
