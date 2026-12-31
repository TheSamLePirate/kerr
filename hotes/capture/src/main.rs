//! Image d'une scène, sans fenêtre.
//!
//!     kerr-capture <scène> <image.png> [clé=valeur…]
//!
//! Clés : taille=1920x1080, contenu=<dossier>, finesse=haute|moyenne|basse, adaptateur=logiciel, date=<UTC>,
//! ancre, cible, longitude, latitude, distance, champ, droite, haut, correction, solidaire=oui|non, bornes=non,
//! pas-nuages=<pas du volume, 0 : plats>,
//! sans=<effets éteints, séparés par des virgules : etoiles, nuages, ombres-nuages, ombres-relief, detail-lune, air, villes, reflets,
//! relief, halo>, maille-nuages=1 à 3, contraste=1.25, couleur=1.15.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use kerr_contenu::scene::Scene;
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::temps::{DateUtc, Duree};
use kerr_rendu::cartes::{Finesse, Pret, taches};
use kerr_rendu::moteur::{Archives, Demande, Effets, Moteur};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};
use kerr_vue::cliche::Cliche;
use kerr_vue::point::Point;

type Resultat<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match executer(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::FAILURE
        }
    }
}

fn date(t: &str) -> Resultat<DateUtc> {
    let n: Vec<i32> = t
        .trim_end_matches('Z')
        .split(['-', 'T', ':'])
        .map(str::parse)
        .collect::<Result<_, _>>()?;
    let [a, m, j, h, min, s] = n[..] else {
        return Err("date attendue : 2026-08-12T17:46:00Z".into());
    };
    let o = |v: i32| u8::try_from(v);
    DateUtc::new(a, o(m)?, o(j)?, o(h)?, o(min)?, o(s)?).map_err(|e| format!("{e:?}").into())
}

fn executer(args: &[String]) -> Resultat<()> {
    let [nom, sortie, reste @ ..] = args else {
        return Err("usage : kerr-capture <scène> <image.png> [clé=valeur…]".into());
    };
    let mut cles = BTreeMap::new();
    for a in reste {
        let (k, v) = a.split_once('=').ok_or("clé=valeur attendu")?;
        cles.insert(k, v);
    }
    let racine = PathBuf::from(cles.remove("contenu").unwrap_or("contenu"));
    let lire = |f: &str| std::fs::read(racine.join(f));
    let scene = Scene::ouvrir(nom, &lire).map_err(|e| e.to_string())?;
    let systeme = scene.systeme(&lire).map_err(|e| e.to_string())?;
    let v = &scene.vue;
    let mut p = Point {
        ancre: v.ancre.clone(),
        cible: v.cible.clone(),
        solidaire: v.solidaire,
        longitude: v.longitude,
        latitude: v.latitude,
        distance: v.distance,
        champ: v.champ,
        ecart: v.regard,
        correction: 0.0,
    };
    let (mut taille, mut finesse, mut adaptateur, mut quand) =
        ((1920, 1080), Finesse::Haute, Adaptateur::Materiel, scene.date);
    let mut mesurees = 0u32;
    let mut libre = false;
    let mut effets = Effets::default();
    for (k, v) in cles {
        let degres = || v.parse().map(Radians::depuis_degres);
        let corps = || Nom::new(&format!("kerr:{v}")).map_err(|_| "nom de corps refusé");
        match k {
            "taille" => {
                let (l, h) = v.split_once('x').ok_or("taille=1920x1080 attendu")?;
                taille = (l.parse()?, h.parse()?);
            }
            "finesse" => {
                finesse = match v {
                    "haute" => Finesse::Haute,
                    "moyenne" => Finesse::Moyenne,
                    "basse" => Finesse::Basse,
                    _ => return Err("finesse inconnue".into()),
                }
            }
            "adaptateur" if v == "logiciel" => adaptateur = Adaptateur::Logiciel,
            "pas-nuages" => effets.pas_nuages = v.parse()?,
            "contraste" => effets.contraste = v.parse()?,
            "couleur" => effets.couleur = v.parse()?,
            "maille-nuages" => effets.maille_nuages = v.parse()?,
            "sans" => {
                for e in v.split(',') {
                    *match e {
                        "etoiles" => &mut effets.etoiles,
                        "nuages" => &mut effets.nuages,
                        "ombres-nuages" => &mut effets.ombres_nuages,
                        "ombres-relief" => &mut effets.ombres_relief,
                        "air" => &mut effets.air,
                        "villes" => &mut effets.villes,
                        "reflets" => &mut effets.reflets,
                        "relief" => &mut effets.relief,
                        "detail-lune" => &mut effets.detail_lune,
                        "halo" => &mut effets.halo,
                        _ => return Err(format!("effet inconnu : {e}").into()),
                    } = false;
                }
            }
            "mesurer" => mesurees = v.parse()?,
            "date" => quand = date(v)?,
            "ancre" => p.ancre = corps()?,
            "cible" => p.cible = corps()?,
            "solidaire" => p.solidaire = v == "oui",
            "longitude" => p.longitude = degres()?,
            "latitude" => p.latitude = degres()?,
            "champ" => p.champ = degres()?,
            "droite" => p.ecart.0 = degres()?,
            "haut" => p.ecart.1 = degres()?,
            "bornes" => libre = v == "non",
            "distance" => p.distance = Metres(v.parse()?),
            "correction" => p.correction = v.parse()?,
            _ => return Err(format!("clé inconnue : {k}").into()),
        }
    }
    let secours = p.clone();
    // Au ras du sol, sous les nuages : hors de ce que le joueur peut faire aujourd'hui, pour préparer la descente.
    if !libre {
        p.borner(&systeme, &secours);
    }
    let t = quand.vers_tai().map_err(|e| format!("{e:?}"))?.0;
    let camera = p.camera(&systeme, t).map_err(|e| format!("{e:?}"))?;
    let cliche = Cliche::prendre(&systeme, &camera, p.correction, t).map_err(|e| format!("{e:?}"))?;

    let horloge = kerr_hote::horloge::Horloge::demarrer();
    let debut = horloge.maintenant();
    let depuis = || Duree::en_secondes(horloge.maintenant() - debut);
    let prets = charger(&scene, &racine, finesse)?;
    println!("contenus prêts en {:.2} s", depuis());
    let gpu = Peripherique::ouvrir(adaptateur).map_err(|e| e.to_string())?;
    println!("{}", gpu.fiche());
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut moteur = Moteur::new(&gpu, format).map_err(|e| e.to_string())?;
    moteur.effets = effets;
    let (tables, fautes) = kerr_hote::contenus::tables(&racine, &scene);
    for f in fautes {
        eprintln!("! {f}");
    }
    let archives = Archives { tables, pile: 256 };
    let mut s = moteur
        .atelier()
        .charger(&gpu, &scene, &|f| prets.get(f).cloned(), &archives)
        .map_err(|e| e.to_string())?;
    println!("scène sur le GPU en {:.2} s, {} Mio", depuis(), s.octets() >> 20);
    let image = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: wgpu::Extent3d {
            width: taille.0,
            height: taille.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut tuiles = 0;
    loop {
        let demandes = s.demander(&cliche, taille);
        if demandes.is_empty() {
            break;
        }
        tuiles += demandes.len();
        let lues = std::thread::scope(|e| {
            let fils: Vec<_> = demandes
                .iter()
                .map(|d| e.spawn(|| kerr_hote::contenus::tuile(&racine, &d.archive, d.place, d.nature)))
                .collect();
            fils.into_iter().map(|f| f.join().ok()).collect::<Vec<_>>()
        });
        for (d, t) in demandes.iter().zip(lues) {
            let t = t.ok_or("une tuile a paniqué")?.map_err(|e| e.to_string())?;
            s.poser(&gpu, d.carte, d.cle, Some(&t));
        }
    }
    println!("{tuiles} tuiles fines");
    let demande = Demande {
        cliche: &cliche,
        vers: &image.create_view(&wgpu::TextureViewDescriptor::default()),
        taille,
        dt: Duration::ZERO,
        coupe: true,
    };
    moteur
        .dessiner(&gpu, &mut s, &demande)
        .map_err(|e| e.to_string())?;
    // Même image, encore et encore, une à la fois : le plus court est le moins gêné par les autres programmes.
    let mut durees: Vec<_> = (0..mesurees)
        .filter_map(|_| {
            let fluide = Demande {
                coupe: false,
                ..demande
            };
            moteur.dessiner(&gpu, &mut s, &fluide).ok()?;
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
            moteur.durees()
        })
        .collect();
    if !durees.is_empty() {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        for (k, n) in kerr_rendu::moteur::ETAPES.iter().enumerate() {
            durees.sort_by_key(|d| d[k]);
            print!(
                "{n} {:.2} ({:.2})  ",
                ms(durees[0][k]),
                ms(durees[durees.len() / 2][k])
            );
        }
        durees.sort_by_key(|d| d.iter().sum::<Duration>());
        let total = |i: usize| ms(durees[i].iter().sum());
        println!(
            "total {:.2} ms au plus court, {:.2} médiane",
            total(0),
            total(durees.len() / 2)
        );
    }
    let octets = gpu.lire_image(&image).map_err(|e| e.to_string())?;
    let (facteur, mesure) = moteur.exposition(&gpu).map_err(|e| e.to_string())?;
    println!("exposition {facteur:.3e}, luminance de référence {mesure:.3e} cd/m²");
    let mut fichier = Vec::new();
    let mut e = png::Encoder::new(&mut fichier, taille.0, taille.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut w = e.write_header()?;
    w.write_image_data(&octets)?;
    w.finish()?;
    // D'un bloc : un disque plein se voit ici, pas à la fermeture silencieuse d'un tampon.
    std::fs::write(sortie, fichier)?;
    println!("{sortie} en {:.2} s", depuis());
    Ok(())
}

/// Un fil par cœur, chacun prenant le fichier suivant.
fn charger(
    scene: &Scene,
    racine: &std::path::Path,
    finesse: Finesse,
) -> Resultat<BTreeMap<String, Arc<Pret>>> {
    let liste = taches(scene);
    let suivante = std::sync::atomic::AtomicUsize::new(0);
    let fils = std::thread::available_parallelism()?.get().min(liste.len());
    let rendus = std::thread::scope(|s| {
        let travail = || {
            let mut faits = Vec::new();
            while let Some(t) = liste.get(suivante.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let r = std::fs::read(racine.join(&t.fichier))
                    .map_err(|e| format!("{} : {e}", t.fichier))
                    .and_then(|o| t.preparer(&o, finesse).map_err(|e| e.to_string()));
                faits.push((t.fichier.clone(), r));
            }
            faits
        };
        let equipe: Vec<_> = (0..fils).map(|_| s.spawn(travail)).collect();
        equipe.into_iter().map(|f| f.join()).collect::<Vec<_>>()
    });
    let mut prets = BTreeMap::new();
    for r in rendus {
        for (f, p) in r.map_err(|_| "un fil de chargement a paniqué")? {
            prets.insert(f, Arc::new(p?));
        }
    }
    Ok(prets)
}
