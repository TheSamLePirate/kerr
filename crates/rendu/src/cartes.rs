//! Contenus décodés d'une scène, puis leur copie sur le GPU.
//!
//! Le décodage est pur et se répartit sur les fils de l'hôte : une [`Tache`] par fichier, sans ordre entre elles.

use kerr_contenu::ErreurContenu;
use kerr_contenu::etoiles::{self, Etoile};
use kerr_contenu::image::{Canaux, Image, jpeg};
use kerr_contenu::relief::{self, Relief};
use kerr_contenu::scene::{Apparence, Scene, dossiers_nuages, faces};
use kerr_contenu::texture::{Blocs, Codage, Texture, comprimer, reduire};
use kerr_mesures::math::{PI, cos, sin};

use crate::bornes::{self, Extremes};
use crate::formes::{self, Formes};
use crate::peripherique::{ErreurGpu, Peripherique};

/// Finesse des cartes. Chaque cran divise la mémoire par quatre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finesse {
    Haute,
    Moyenne,
    /// Pour les essais sur un rendu logiciel.
    Basse,
}

impl Finesse {
    fn sauter(self) -> usize {
        match self {
            Self::Haute => 0,
            Self::Moyenne => 1,
            Self::Basse => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Genre {
    Couleur(Codage),
    Grandeur(Codage),
    /// Couverture et sommet des nuages, avec le plus haut sommet par région.
    Forme,
    /// Base et éclat des nuages, avec la plus basse base par région.
    Matiere,
    /// Réflectance relative d'un corps entier, en valeurs linéaires : sa moyenne sert à l'étalonner.
    Albedo,
    /// Vrai : la mer borne les hauteurs en bas.
    Relief(bool),
    Etoiles,
    /// Pavé et grain des nuages : sculptés, sans fichier.
    Formes,
}

/// Un fichier à lire et à préparer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tache {
    pub fichier: String,
    genre: Genre,
}

/// Hauteur que rien ne dépasse sur Terre [m]. `EVEREST` dans `sol.wgsl`.
const SOMMET_TERRE: f64 = 8900.0;

#[derive(Clone, Debug)]
pub enum Pret {
    Texture(Texture),
    Albedo(Texture, f64),
    /// Carte, extrêmes par région et, pour la forme, plus bas et plus haut sommet autour de chaque point.
    Nuages(Texture, Extremes, Option<Texture>),
    /// Hauteurs, et plus haut sol de chaque région.
    Relief(Relief, Vec<bornes::Niveau>),
    Etoiles(Vec<Etoile>),
    /// Pavé des formes, et niveaux du grain.
    Formes(Box<Formes>, Vec<Vec<u8>>),
}

/// Nom de la tâche qui sculpte les nuages.
pub(crate) const FORMES: &str = "nuages sculptés";

/// Fichiers que le moteur lit pour cette scène, sans doublon.
pub fn taches(scene: &Scene) -> Vec<Tache> {
    let t = |fichier: &str, genre| Tache {
        fichier: fichier.to_owned(),
        genre,
    };
    let mut l = vec![
        t(&scene.ciel.etoiles, Genre::Etoiles),
        // Codée en logarithme : ses niveaux se moyennent mal. La carte est lisse, l'écart reste sous le bruit.
        t(&scene.ciel.voie_lactee, Genre::Couleur(Codage::Lineaire)),
    ];
    for c in &scene.corps {
        match &c.apparence {
            Apparence::Etoile { .. } => {}
            Apparence::Roche { couleur, relief, .. } => {
                l.push(t(couleur, Genre::Albedo));
                l.push(t(relief, Genre::Relief(false)));
            }
            Apparence::Tellurique {
                jour,
                nuit,
                nuages,
                relief,
                eau,
                ..
            } => {
                l.extend(faces(jour).iter().map(|f| t(f, Genre::Couleur(Codage::Srgb))));
                // Codée sRGB, sur un seul canal : aucun format compressé ne le sait, le programme défait la courbe.
                l.extend(faces(nuit).iter().map(|f| t(f, Genre::Grandeur(Codage::Srgb))));
                l.extend(faces(eau).iter().map(|f| t(f, Genre::Grandeur(Codage::Lineaire))));
                for (d, genre) in dossiers_nuages(nuages).iter().zip([Genre::Forme, Genre::Matiere]) {
                    l.extend(faces(d).iter().map(|f| t(f, genre)));
                }
                l.push(t(relief, Genre::Relief(true)));
                l.push(t(FORMES, Genre::Formes));
            }
        }
    }
    let mut uniques: Vec<Tache> = Vec::new();
    for x in l {
        if !uniques.contains(&x) {
            uniques.push(x);
        }
    }
    uniques
}

impl Tache {
    /// Vrai si la tâche se calcule sans rien lire : `preparer` ignore alors les octets.
    pub fn sans_fichier(&self) -> bool {
        self.genre == Genre::Formes
    }

    pub fn preparer(&self, octets: &[u8], finesse: Finesse) -> Result<Pret, ErreurContenu> {
        let texture = |i: Image, codage| {
            comprimer(i, codage, finesse.sauter())
                .map(Pret::Texture)
                .ok_or_else(|| ErreurContenu {
                    lieu: self.fichier.clone(),
                    motif: "côtés attendus : puissances de deux".into(),
                })
        };
        match self.genre {
            Genre::Couleur(c) => texture(jpeg(&self.fichier, octets, Canaux::Rgba)?, c),
            Genre::Grandeur(c) => texture(jpeg(&self.fichier, octets, Canaux::Gris)?, c),
            Genre::Forme | Genre::Matiere => {
                let mut i = jpeg(&self.fichier, octets, Canaux::Deux)?;
                for _ in 0..finesse.sauter() {
                    i = reduire(&i, Codage::Lineaire);
                }
                let bornes = if self.genre == Genre::Forme {
                    bornes::sommets(&i)
                } else {
                    bornes::bases(&i)
                };
                let motif = || ErreurContenu {
                    lieu: self.fichier.clone(),
                    motif: "côtés attendus : puissances de deux".into(),
                };
                let nappes = if self.genre == Genre::Forme {
                    Some(comprimer(bornes::nappes(&i), Codage::Lineaire, 0).ok_or_else(motif)?)
                } else {
                    None
                };
                let t = comprimer(i, Codage::Lineaire, 0).ok_or_else(motif)?;
                Ok(Pret::Nuages(t, bornes, nappes))
            }
            Genre::Albedo => {
                let i = jpeg(&self.fichier, octets, Canaux::Rgba)?;
                let moyenne = moyenne_visible(&i);
                match texture(i, Codage::Lineaire)? {
                    Pret::Texture(t) => Ok(Pret::Albedo(t, moyenne)),
                    autre => Ok(autre),
                }
            }
            Genre::Relief(mer) => {
                let mut r = relief::lire(&self.fichier, octets)?;
                for _ in 0..finesse.sauter() {
                    r = r.reduire();
                }
                // Une tuile fine monte plus haut que la moyenne d'une case de la carte.
                let sommets = if mer {
                    bornes::reliefs(&r, (0.0, SOMMET_TERRE), |h| {
                        if h > 0.0 { 1.25 * h + 100.0 } else { 0.0 }
                    })
                } else {
                    let (bas, haut) = r.bornes();
                    bornes::reliefs(&r, (bas.into(), haut.into()), |h| h + 700.0)
                };
                Ok(Pret::Relief(r, sommets))
            }
            Genre::Formes => Ok(Pret::Formes(Box::new(formes::sculpter()), formes::grain())),
            Genre::Etoiles => etoiles::lire(&self.fichier, octets).map(Pret::Etoiles),
        }
    }
}

/// Moyenne du disque vu de face, méridien origine au centre, chaque lieu pesant son aire apparente.
fn moyenne_visible(i: &Image) -> f64 {
    let (mut somme, mut poids) = (0.0, 0.0);
    // Une ligne et une colonne sur quatre : la moyenne est la même à un millième près.
    for y in (0..i.hauteur).step_by(4) {
        let c = sin(PI * (y as f64 + 0.5) / i.hauteur as f64);
        for x in (i.largeur / 4..3 * i.largeur / 4).step_by(4) {
            let w = c * c * cos(2.0 * PI * ((x as f64 + 0.5) / i.largeur as f64 - 0.5));
            let p = &i.octets[(y * i.largeur + x) * 4..][..3];
            let l = 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]);
            somme += w * l / 255.0;
            poids += w;
        }
    }
    somme / poids
}

fn format(t: &Texture) -> wgpu::TextureFormat {
    match (t.blocs, t.codage) {
        (Blocs::Bc7, Codage::Srgb) => wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        (Blocs::Bc7, Codage::Lineaire) => wgpu::TextureFormat::Bc7RgbaUnorm,
        (Blocs::Bc4, _) => wgpu::TextureFormat::Bc4RUnorm,
        (Blocs::Bc5, _) => wgpu::TextureFormat::Bc5RgUnorm,
    }
}

/// Texture sur le GPU et octets qu'elle occupe.
pub(crate) struct Carte {
    pub vue: wgpu::TextureView,
    pub octets: u64,
}

fn creer(
    p: &Peripherique,
    (largeur, hauteur, couches): (usize, usize, u32),
    niveaux: usize,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    p.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: largeur as u32,
            height: hauteur as u32,
            depth_or_array_layers: couches,
        },
        mip_level_count: niveaux as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Une image, ou les six faces d'un cube de même forme.
pub(crate) fn envoyer(p: &Peripherique, faces: &[&Texture]) -> Result<Carte, ErreurGpu> {
    let premiere = faces[0];
    let forme = |t: &Texture| (t.largeur, t.hauteur, t.blocs, t.codage, t.niveaux.len());
    if faces.iter().any(|f| forme(f) != forme(premiere)) {
        return Err(ErreurGpu::Validation(
            "faces de cube de formes différentes".into(),
        ));
    }
    let (l, h) = (premiere.largeur, premiere.hauteur);
    let t = creer(
        p,
        (l, h, faces.len() as u32),
        premiere.niveaux.len(),
        format(premiere),
    );
    let mut octets = 0;
    for (couche, f) in faces.iter().enumerate() {
        for (niveau, donnees) in f.niveaux.iter().enumerate() {
            // Une texture en blocs se remplit par blocs entiers, même au dernier niveau.
            let (l, h) = (
                (l >> niveau).max(1).next_multiple_of(4),
                (h >> niveau).max(1).next_multiple_of(4),
            );
            copier_niveau(
                p,
                &t,
                (niveau, couche),
                (l, h),
                (l / 4 * premiere.blocs.octets(), h / 4),
                donnees,
            );
            octets += donnees.len() as u64;
        }
        // Rend tout de suite la mémoire de transit : une scène entière en demanderait un demi-gigaoctet.
        p.queue.submit([]);
    }
    let vue = t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(if faces.len() == 6 {
            wgpu::TextureViewDimension::Cube
        } else {
            wgpu::TextureViewDimension::D2
        }),
        ..Default::default()
    });
    Ok(Carte { vue, octets })
}

/// Un cube à deux grandeurs, dont chaque niveau est calculé, pas moyenné.
pub(crate) fn envoyer_bornes(p: &Peripherique, niveaux: &[bornes::Niveau]) -> Carte {
    let cote = niveaux[0][0].len().isqrt();
    let t = creer(p, (cote, cote, 6), niveaux.len(), wgpu::TextureFormat::Rg8Unorm);
    let mut octets = 0;
    for (n, faces) in niveaux.iter().enumerate() {
        for (couche, f) in faces.iter().enumerate() {
            let l = cote >> n;
            copier_niveau(p, &t, (n, couche), (l, l), (2 * l, l), f.as_flattened());
            octets += 2 * f.len() as u64;
        }
    }
    let vue = t.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    });
    Carte { vue, octets }
}

/// Copie un niveau d'une couche. `(ligne, lignes)` : octets par ligne et lignes, en blocs pour un format compressé.
pub(crate) fn copier_niveau(
    p: &Peripherique,
    t: &wgpu::Texture,
    (niveau, couche): (usize, usize),
    (l, h): (usize, usize),
    (ligne, lignes): (usize, usize),
    donnees: &[u8],
) {
    p.queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: niveau as u32,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: couche as u32,
            },
            aspect: wgpu::TextureAspect::All,
        },
        donnees,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(ligne as u32),
            rows_per_image: Some(lignes as u32),
        },
        wgpu::Extent3d {
            width: l as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        },
    );
}

/// Hauteurs en mètres, en demi-flottants filtrables, avec leurs niveaux.
pub(crate) fn envoyer_relief(p: &Peripherique, r: &Relief) -> Carte {
    let niveaux = r.largeur.min(r.hauteur).ilog2() as usize;
    let t = creer(
        p,
        (r.largeur, r.hauteur, 1),
        niveaux,
        wgpu::TextureFormat::R16Float,
    );
    let mut octets = 0;
    let mut courant = r.clone();
    for niveau in 0..niveaux {
        let donnees: Vec<u8> = courant
            .metres
            .iter()
            .flat_map(|&m| demi(m.into()).to_le_bytes())
            .collect();
        let (l, h) = (courant.largeur, courant.hauteur);
        copier_niveau(p, &t, (niveau, 0), (l, h), (l * 2, h), &donnees);
        octets += donnees.len() as u64;
        courant = courant.reduire();
    }
    Carte {
        vue: t.create_view(&wgpu::TextureViewDescriptor::default()),
        octets,
    }
}

/// Demi-flottant le plus proche, pour les valeurs normales. Un relief en mètres entiers n'en sort pas.
fn demi(v: f32) -> u16 {
    let b = v.to_bits();
    let signe = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 127 + 15;
    if e <= 0 {
        return signe;
    }
    if e >= 31 {
        return signe | 0x7bff;
    }
    let m = b & 0x7f_ffff;
    // Arrondi au pair : la retenue passe d'elle-même dans l'exposant.
    let brut = (e as u32) << 10 | m >> 13;
    let reste = m & 0x1fff;
    let plus = u32::from(reste > 0x1000 || (reste == 0x1000 && brut & 1 == 1));
    signe | (brut + plus).min(0x7bff) as u16
}

/// Valeur d'un demi-flottant. Les infinis et les non-nombres le restent.
pub(crate) fn depuis_demi(h: u16) -> f32 {
    let signe = if h & 0x8000 == 0 { 1.0 } else { -1.0 };
    let (e, m) = (h >> 10 & 31, f32::from(h & 0x3ff));
    signe
        * match e {
            0 => m * f32::from_bits(0x3380_0000),
            31 if m == 0.0 => f32::INFINITY,
            31 => f32::NAN,
            _ => f32::from_bits((u32::from(e) + 112) << 23 | u32::from(h & 0x3ff) << 13),
        }
}

#[cfg(test)]
mod essais {
    use super::*;

    #[test]
    fn moyenne_du_disque() {
        let image = |f: &dyn Fn(usize) -> u8| Image {
            largeur: 64,
            hauteur: 32,
            canaux: Canaux::Rgba,
            octets: (0..64 * 32 * 4).map(|k| f(k / 4 % 64)).collect(),
        };
        assert!((moyenne_visible(&image(&|_| 255)) - 1.0).abs() < 1e-6);
        // La face cachée ne compte pas.
        assert_eq!(
            moyenne_visible(&image(&|x| if (16..48).contains(&x) { 0 } else { 255 })),
            0.0
        );
    }

    #[test]
    fn demi_flottants() {
        for (v, a) in [
            (0.0, 0),
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (8848.0, 0x7052),
            (65504.0, 0x7bff),
            (1e9, 0x7bff),
        ] {
            assert_eq!(demi(v), a, "{v}");
        }
        for h in 0..0x7c00u16 {
            let v = depuis_demi(h);
            // Les plus petites valeurs ne servent pas au relief : l'écriture les ramène à zéro.
            assert_eq!(demi(v), if h < 0x400 { 0 } else { h }, "{v}");
            assert_eq!(depuis_demi(h | 0x8000), -v);
        }
        assert!(depuis_demi(0x7c00).is_infinite() && depuis_demi(0x7e00).is_nan());
        // Entre 2 048 et 4 096, un pas de deux mètres, arrondi au pair.
        assert_eq!(demi(2049.0), demi(2048.0));
        assert_eq!(demi(2051.0), demi(2052.0));
    }
}
