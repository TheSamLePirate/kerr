//! Une image dans un fichier OpenEXR : sans perte, avec sa note, le sens de chaque canal et l'empreinte de ce qu'il doit contenir.

use std::io::{Cursor, Seek, Write};

use exr::prelude::{
    AnyChannel, AnyChannels, AttributeValue, Blocks, Compression, Encoding, FlatSamples, Image as Exr, Layer,
    LayerAttributes, LineOrder, ReadChannels, ReadLayers, Text, WritableImage, f16, read,
};

use crate::note::Note;
use crate::{CANAUX, Image};

/// Rouge, vert, bleu exposés, puis ciel.
const LUMIERE: [&str; 4] = ["R", "G", "B", "ciel"];
const NOTE: &str = "kerr.image";
const EMPREINTE: &str = "kerr.empreinte";

#[derive(Debug, PartialEq)]
pub enum Faute {
    /// Le fichier ne se lit pas.
    Illisible(String),
    /// Il se lit, sans ce qu'une suite y met.
    Incomplet(&'static str),
    /// Son contenu n'est pas celui que le moteur avait.
    Altere,
}
impl std::fmt::Display for Faute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Illisible(e) => write!(f, "fichier illisible : {e}"),
            Self::Incomplet(q) => write!(f, "il manque {q}"),
            Self::Altere => write!(f, "contenu différent de celui du moteur"),
        }
    }
}
impl std::error::Error for Faute {}

pub fn nom(numero: u32) -> String {
    format!("{numero:06}.exr")
}

/// Écrit l'image. Rend l'empreinte de son contenu, notée aussi dans le fichier.
pub fn ecrire(image: &Image, vers: impl Write + Seek) -> Result<String, Faute> {
    let empreinte = image.empreinte().to_string();
    let mut canaux: Vec<_> = LUMIERE
        .iter()
        .enumerate()
        .map(|(k, n)| {
            let v = image.lumiere.iter().map(|p| f16::from_bits(p[k])).collect();
            AnyChannel::new(*n, FlatSamples::F16(v))
        })
        .collect();
    let mut fiche = LayerAttributes::named("kerr");
    let mut dire = |cle: &str, valeur: &str| {
        fiche
            .other
            .insert(Text::from(cle), AttributeValue::Text(Text::from(valeur)));
    };
    dire(NOTE, &image.note.ecrire());
    dire(EMPREINTE, &empreinte);
    dire(
        "kerr.lumiere",
        "R, G, B : luminance [cd/m2] multipliée par l'exposition de kerr.image. ciel : part du ciel visible",
    );
    for (n, sens, v) in image.canaux() {
        dire(&format!("kerr.{n}"), sens);
        canaux.push(AnyChannel::new(n, FlatSamples::F32(v.clone())));
    }
    let codage = Encoding {
        compression: Compression::ZIP16,
        blocks: Blocks::ScanLines,
        line_order: LineOrder::Increasing,
    };
    let couche = Layer::new(image.taille, fiche, codage, AnyChannels::sort(canaux.into()));
    Exr::from_layer(couche)
        .write()
        .non_parallel()
        .to_buffered(vers)
        .map_err(|e| Faute::Illisible(e.to_string()))?;
    Ok(empreinte)
}

/// Relit une image et vérifie son empreinte.
pub fn lire(octets: &[u8]) -> Result<Image, Faute> {
    let lue = read()
        .no_deep_data()
        .largest_resolution_level()
        .all_channels()
        .first_valid_layer()
        .all_attributes()
        .non_parallel()
        .from_buffered(Cursor::new(octets))
        .map_err(|e| Faute::Illisible(e.to_string()))?;
    let couche = lue.layer_data;
    let texte = |cle: &str| match couche.attributes.other.get(&Text::from(cle)) {
        Some(AttributeValue::Text(t)) => Some(t.to_string()),
        _ => None,
    };
    let note = texte(NOTE)
        .and_then(|t| Note::lire(&t))
        .ok_or(Faute::Incomplet("la note de l'image"))?;
    let empreinte = texte(EMPREINTE).ok_or(Faute::Incomplet("l'empreinte"))?;
    let canal = |n: &str| {
        couche
            .channel_data
            .list
            .iter()
            .find(|c| c.name == *n)
            .map(|c| &c.sample_data)
    };
    let mut lumiere = vec![[0; 4]; couche.size.area()];
    for (k, n) in LUMIERE.iter().enumerate() {
        let Some(FlatSamples::F16(v)) = canal(n) else {
            return Err(Faute::Incomplet("un canal de lumière"));
        };
        for (p, v) in lumiere.iter_mut().zip(v) {
            p[k] = v.to_bits();
        }
    }
    let mut pleins = CANAUX.map(|(n, _)| match canal(n) {
        Some(FlatSamples::F32(v)) => Some(v.clone()),
        _ => None,
    });
    let mut un = |k: usize| pleins[k].take().ok_or(Faute::Incomplet("un canal d'analyse"));
    let image = Image {
        note,
        taille: (couche.size.width(), couche.size.height()),
        lumiere,
        distance: un(0)?,
        corps: un(1)?,
        part: un(2)?,
        nuages: un(3)?,
        couleur: un(4)?,
        relief: un(5)?,
        possible: un(6)?,
        point: un(7)?,
    };
    if image.empreinte().to_string() != empreinte {
        return Err(Faute::Altere);
    }
    Ok(image)
}
