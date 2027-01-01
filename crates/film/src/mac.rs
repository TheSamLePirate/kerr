//! AVFoundation : HEVC par la puce vidéo du Mac, dans un fichier MP4 écrit par morceaux. Coupé net, il reste lisible jusqu'au dernier.

use std::path::Path;
use std::ptr::NonNull;
use std::time::Duration;

use objc2::Message as _;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus,
    AVFileTypeMPEG4, AVMediaTypeVideo, AVVideoAllowFrameReorderingKey, AVVideoAverageBitRateKey,
    AVVideoCodecKey, AVVideoCodecTypeHEVC, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimariesKey,
    AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey,
    AVVideoHeightKey, AVVideoMaxKeyFrameIntervalDurationKey, AVVideoTransferFunction_ITU_R_709_2,
    AVVideoTransferFunctionKey, AVVideoWidthKey, AVVideoYCbCrMatrix_ITU_R_709_2, AVVideoYCbCrMatrixKey,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_media::CMTime;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferPool, CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA, kCVReturnSuccess,
};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSURL, NSURLVolumeAvailableCapacityKey};

use crate::{Format, Pose};

/// Graduations d'une seconde : celles de QuickTime, où 24, 25, 30 et 60 images tombent juste, fois cent.
const ECHELLE: i32 = 60_000;
/// Un morceau toutes les deux secondes : ce qu'un arrêt brutal peut coûter.
const MORCEAU: Duration = Duration::from_secs(2);

type Reglages = NSDictionary<NSString, AnyObject>;

pub struct Ecrivain {
    ecrivain: Retained<AVAssetWriter>,
    entree: Retained<AVAssetWriterInput>,
    adaptateur: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    taille: (usize, usize),
}

pub fn place_libre(dossier: &Path) -> Option<u64> {
    // Une adresse neuve à chaque fois : elle garde en mémoire ce qu'on lui a déjà demandé.
    let url = NSURL::fileURLWithPath(&NSString::from_str(dossier.to_str()?));
    // SAFETY: lecture d'une constante du système, jamais modifiée.
    let cle = unsafe { NSURLVolumeAvailableCapacityKey };
    let valeurs = url
        .resourceValuesForKeys_error(&NSArray::from_slice(&[cle]))
        .ok()?;
    let n = valeurs.objectForKey(cle)?.downcast::<NSNumber>().ok()?;
    Some(n.as_u64())
}

fn temps(d: Duration) -> CMTime {
    let t = (d.as_secs_f64() * f64::from(ECHELLE)).round() as i64;
    // SAFETY: simple construction d'une structure à partir de deux nombres, échelle non nulle.
    unsafe { CMTime::new(t, ECHELLE) }
}

fn nombre(n: u32) -> Retained<AnyObject> {
    NSNumber::new_u32(n).into()
}

/// Un nom que le système publie toujours sur les versions de macOS que le jeu accepte.
fn nom(n: Option<&'static NSString>) -> Result<&'static NSString, String> {
    n.ok_or_else(|| "réglage vidéo absent de ce macOS".into())
}

impl Ecrivain {
    pub fn ouvrir(fichier: &Path, f: Format) -> Result<Self, String> {
        let chemin = fichier.to_str().ok_or("chemin de film illisible")?;
        let url = NSURL::fileURLWithPath(&NSString::from_str(chemin));
        // SAFETY: lecture de constantes du système, jamais modifiées.
        let (mp4, video) = unsafe { (AVFileTypeMPEG4, AVMediaTypeVideo) };
        let (mp4, video) = (nom(mp4)?, nom(video)?);
        // SAFETY: l'adresse est un fichier, le type un de ceux que la classe connaît.
        let ecrivain = unsafe { AVAssetWriter::assetWriterWithURL_fileType_error(&url, mp4) }
            .map_err(|e| e.localizedDescription().to_string())?;
        let reglages = reglages(f)?;
        // SAFETY: réglages faits des clés et des types que demande AVVideoSettings ; `canAddInput` les vérifie ensuite.
        let entree = unsafe {
            AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(video, Some(&reglages))
        };
        let source = source(f);
        // SAFETY: l'entrée n'a pas d'autre adaptateur, et rien n'est commencé. Les attributs sont ceux de CVPixelBuffer.
        let adaptateur = unsafe {
            entree.setExpectsMediaDataInRealTime(true);
            AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
                &entree,
                Some(&source),
            )
        };
        // SAFETY: dans l'ordre que demande AVAssetWriter : régler, ajouter l'entrée si elle est acceptée, commencer, ouvrir la séance.
        unsafe {
            ecrivain.setMovieFragmentInterval(temps(MORCEAU));
            if !ecrivain.canAddInput(&entree) {
                return Err("l'encodeur refuse ce format".into());
            }
            ecrivain.addInput(&entree);
            if !ecrivain.startWriting() {
                return Err(faute(&ecrivain));
            }
            ecrivain.startSessionAtSourceTime(temps(Duration::ZERO));
        }
        Ok(Self {
            ecrivain,
            entree,
            adaptateur,
            taille: (f.taille.0 as usize, f.taille.1 as usize),
        })
    }

    pub fn poser(&mut self, bvra: &[u8], pas: usize, instant: Duration) -> Result<Pose, String> {
        // SAFETY: simples lectures de l'état.
        let (etat, prete) = unsafe { (self.ecrivain.status(), self.entree.isReadyForMoreMediaData()) };
        if etat != AVAssetWriterStatus::Writing {
            return Err(faute(&self.ecrivain));
        }
        if !prete {
            return Ok(Pose::Refusee);
        }
        // SAFETY: la séance est ouverte, la réserve existe donc.
        let reserve = unsafe { self.adaptateur.pixelBufferPool() }.ok_or("encodeur sans mémoire d'image")?;
        let image = emprunter(&reserve)?;
        remplir(&image, (bvra, pas), self.taille)?;
        // SAFETY: l'entrée vient de se dire prête, l'image a le format annoncé, et `Ecrivain::poser` n'accepte que des instants croissants.
        let posee = unsafe {
            self.adaptateur
                .appendPixelBuffer_withPresentationTime(&image, temps(instant))
        };
        if posee {
            Ok(Pose::Ecrite)
        } else {
            Err(faute(&self.ecrivain))
        }
    }

    pub fn finir(self, fin: Duration) -> Result<(), String> {
        // SAFETY: lecture de l'état, puis la fin dans l'ordre demandé. `finishWriting` attend l'écriture : ce fil n'est pas celui du jeu.
        #[allow(deprecated)]
        let finie = unsafe {
            if self.ecrivain.status() != AVAssetWriterStatus::Writing {
                return Err(faute(&self.ecrivain));
            }
            self.entree.markAsFinished();
            self.ecrivain.endSessionAtSourceTime(temps(fin));
            self.ecrivain.finishWriting()
        };
        finie.then_some(()).ok_or_else(|| faute(&self.ecrivain))
    }
}

fn faute(e: &AVAssetWriter) -> String {
    // SAFETY: simple lecture.
    unsafe { e.error() }.map_or_else(
        || "l'encodeur s'est arrêté".into(),
        |e| e.localizedDescription().to_string(),
    )
}

/// Une image vide de la réserve, rendue d'elle-même quand on la lâche.
fn emprunter(reserve: &CVPixelBufferPool) -> Result<CFRetained<CVPixelBuffer>, String> {
    let mut p: *mut CVPixelBuffer = std::ptr::null_mut();
    // SAFETY: `p` est une place valide où la fonction écrit un pointeur, seulement si elle réussit.
    let r = unsafe { CVPixelBufferPool::create_pixel_buffer(None, reserve, NonNull::from(&mut p)) };
    match NonNull::new(p) {
        // SAFETY: la fonction rend une référence qui nous appartient.
        Some(p) if r == kCVReturnSuccess => Ok(unsafe { CFRetained::from_raw(p) }),
        _ => Err(format!("mémoire d'image refusée ({r})")),
    }
}

fn remplir(
    image: &CVPixelBuffer,
    (bvra, pas_lu): (&[u8], usize),
    (l, h): (usize, usize),
) -> Result<(), String> {
    let drapeaux = CVPixelBufferLockFlags(0);
    // SAFETY: l'image est à nous seuls ; chaque verrou réussi est rendu plus bas, sur tous les chemins.
    if unsafe { CVPixelBufferLockBaseAddress(image, drapeaux) } != kCVReturnSuccess {
        return Err("mémoire d'image inaccessible".into());
    }
    let (base, pas) = (
        CVPixelBufferGetBaseAddress(image).cast::<u8>(),
        CVPixelBufferGetBytesPerRow(image),
    );
    let juste = !base.is_null() && pas >= 4 * l && pas_lu >= 4 * l && bvra.len() == pas_lu * h;
    if juste {
        for (y, rangee) in bvra.chunks_exact(pas_lu).enumerate() {
            // SAFETY: l'image a été créée avec `h` rangées de `pas` octets, et `pas` en contient au moins `4 * l`.
            let vers = unsafe { std::slice::from_raw_parts_mut(base.add(y * pas), 4 * l) };
            vers.copy_from_slice(&rangee[..4 * l]);
        }
    }
    // SAFETY: rend le verrou pris plus haut, avec les mêmes drapeaux.
    unsafe { CVPixelBufferUnlockBaseAddress(image, drapeaux) };
    juste
        .then_some(())
        .ok_or_else(|| "mémoire d'image d'une autre taille".into())
}

/// Couleurs de l'écran, sRGB : mêmes primaires que la télévision, décrites ainsi pour que tous les lecteurs les reconnaissent.
fn reglages(f: Format) -> Result<Retained<Reglages>, String> {
    // SAFETY: lecture de constantes du système, jamais modifiées.
    let couleurs = unsafe {
        [
            (AVVideoColorPrimariesKey, AVVideoColorPrimaries_ITU_R_709_2),
            (AVVideoTransferFunctionKey, AVVideoTransferFunction_ITU_R_709_2),
            (AVVideoYCbCrMatrixKey, AVVideoYCbCrMatrix_ITU_R_709_2),
        ]
    };
    // SAFETY: même chose.
    let compression = unsafe {
        [
            (AVVideoAverageBitRateKey, f.debit),
            (AVVideoExpectedSourceFrameRateKey, f.cadence),
            // Une image entière par seconde : on avance et on recule vite dans le film.
            (AVVideoMaxKeyFrameIntervalDurationKey, 1),
            (AVVideoAllowFrameReorderingKey, 0),
        ]
    };
    // SAFETY: même chose.
    let [codec, hevc, largeur, hauteur, a, b] = unsafe {
        [
            AVVideoCodecKey,
            AVVideoCodecTypeHEVC,
            AVVideoWidthKey,
            AVVideoHeightKey,
            AVVideoColorPropertiesKey,
            AVVideoCompressionPropertiesKey,
        ]
    };
    let mut t = Vec::new();
    for (c, v) in couleurs {
        t.push((nom(c)?, nom(v)?.retain().into()));
    }
    let couleurs = table(&t);
    let mut t = Vec::new();
    for (c, v) in compression {
        t.push((nom(c)?, nombre(v)));
    }
    let compression = table(&t);
    Ok(table(&[
        (nom(codec)?, nom(hevc)?.retain().into()),
        (nom(largeur)?, nombre(f.taille.0)),
        (nom(hauteur)?, nombre(f.taille.1)),
        (nom(a)?, couleurs.into()),
        (nom(b)?, compression.into()),
    ]))
}

/// Images en mémoire : huit bits par couleur, bleu d'abord, comme l'écran.
fn source(f: Format) -> Retained<Reglages> {
    // SAFETY: lecture de constantes du système, jamais modifiées.
    let cles = unsafe {
        [
            kCVPixelBufferPixelFormatTypeKey,
            kCVPixelBufferWidthKey,
            kCVPixelBufferHeightKey,
        ]
    };
    let [format, largeur, hauteur] = cles.map(en_objet);
    table(&[
        (format, nombre(kCVPixelFormatType_32BGRA)),
        (largeur, nombre(f.taille.0)),
        (hauteur, nombre(f.taille.1)),
    ])
}

fn en_objet(s: &'static CFString) -> &'static NSString {
    // SAFETY: CFString et NSString sont le même objet pour Apple (« toll-free bridged »), et cette constante ne meurt jamais.
    unsafe { &*std::ptr::from_ref(s).cast::<NSString>() }
}

fn table(t: &[(&NSString, Retained<AnyObject>)]) -> Retained<Reglages> {
    let cles: Vec<&NSString> = t.iter().map(|x| x.0).collect();
    let valeurs: Vec<&AnyObject> = t.iter().map(|x| &*x.1).collect();
    NSDictionary::from_slices(&cles, &valeurs)
}
