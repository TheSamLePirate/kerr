//! Image d'une scène, sans fenêtre.
//!
//!     kerr-capture <scène> <image.png> [clé=valeur…]
//!
//! Clés : taille=1920x1080, contenu=<dossier>, finesse=haute|moyenne|basse, adaptateur=logiciel, date=<UTC>,
//! ancre, cible, longitude, latitude, distance, champ, droite, haut, cap, correction, solidaire=oui|non, bornes=non,
//! sol=<hauteur au-dessus du sol sous la caméra, en mètres : remplace la distance>,
//! pas-nuages=<pas du volume, 0 : plats>,
//! sans=<effets éteints, séparés par des virgules : etoiles, nuages, ombres-nuages, ombres-air, ombres-relief, detail-lune, detail-sol, air, villes, reflets,
//! relief, halo>, maille-nuages=1 à 4, contraste=1.25, couleur=1.15,
//! definition=0.5 à 1 : part du côté de l'image réellement calculée, le reste est agrandi.
//!
//!     kerr-capture <vue-007.txt> <image.png> [clé=valeur…]
//!
//! Une vue notée par la touche V du jeu : même scène, même instant, même caméra, mêmes réglages, même taille. Les clés l'emportent.
//! Si l'image du joueur est à côté du fichier, l'écart entre les deux est donné.
//!
//!     kerr-capture <vue-007-moment.txt> <dossier> [clé=valeur…]
//!
//! Les secondes qui ont mené à une vue, refilmées image par image avec leurs vraies durées. La sortie est une suite, comme ci-dessous.
//!
//! Suite : parcours=<fichier>. La sortie est alors un dossier : la vraie partie joue ce trajet à pas exact, et chaque image est gardée avec
//! ses canaux, pour `kerr-examen`. `suite.rs`. Clés : taille, finesse, adaptateur, contenu, cadence=60 ou 24000/1001, de et a en secondes
//! du trajet, une-sur=<n> (une image gardée sur n), canaux=non, vues=non, tuiles=jeu (en retard, comme dans le jeu), un réglage de l'image par sa clé (definition=1), et
//! defaut=scintillement:<image>:<part>, saut:<image> ou partie:<image>, mis exprès.
//!
//! Film : film=<images> et fin-longitude, fin-latitude, fin-distance, fin-haut, fin-droite, fin-cap, fin-champ. La sortie est alors une
//! suite d'images brutes RGBA, à donner à ffmpeg.
//! rythme=<images par seconde> : les tuiles arrivent comme dans le jeu, en retard et quelques-unes par image, et le flou qui en
//! résulte se mesure. Sans lui, chaque image attend toutes les siennes, à soixante par seconde.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use kerr_contenu::scene::Scene;
use kerr_contenu::tuiles::Tuile;
use kerr_jeu::vue::Vue;
use kerr_langue::Langue;
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::temps::{DateUtc, Duree};
use kerr_rendu::cartes::{Finesse, Pret, taches};
use kerr_rendu::moteur::{Archives, Demande, Effets, Moteur, SceneGpu};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};
use kerr_rendu::reglages::Reglages;
use kerr_rendu::tuiles::DemandeTuile;
use kerr_vue::cliche::Cliche;
use kerr_vue::point::Point;

mod suite;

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
    if let Some(trajet) = cles.remove("parcours") {
        return suite::filmer(nom, sortie, trajet, cles);
    }
    if nom.ends_with(".txt") && kerr_jeu::moment::Moment::est(&std::fs::read_to_string(nom)?) {
        return suite::filmer("", sortie, nom, cles);
    }
    let racine = PathBuf::from(cles.remove("contenu").unwrap_or("contenu"));
    let lire = |f: &str| std::fs::read(racine.join(f));
    let notee = if nom.ends_with(".txt") {
        Some(Vue::lire(&std::fs::read_to_string(nom)?)?)
    } else {
        None
    };
    let nom = notee.as_ref().map_or(nom, |v| &v.scene);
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
        cap: Radians(0.0),
        correction: 0.0,
    };
    let (mut taille, mut finesse, mut adaptateur, mut quand) =
        ((1920, 1080), Finesse::Haute, Adaptateur::Materiel, scene.date);
    let mut mesurees = 0u32;
    let mut libre = false;
    let mut sol = None;
    // Film : images calculées en mouvement, de la pose donnée à celle des clés `fin-…`.
    let mut film = 0u32;
    let mut rythme = None;
    let mut fin = std::collections::BTreeMap::new();
    let mut effets = Effets::default();
    let mut instant = None;
    if let Some(v) = &notee {
        println!("{}", v.resume(Langue::Francais));
        p = v.point.clone();
        // Elle a été vue : la caméra pouvait y être.
        libre = true;
        instant = Some(v.instant);
        let mut r = Reglages::default();
        for (c, valeur) in &v.reglages {
            if !r.poser(c, valeur) {
                eprintln!("! réglage inconnu ici : {c} {valeur}");
            }
        }
        effets = r.effets;
        if let Some((l, h)) = v.note("taille").and_then(|t| t.split_once('x')) {
            taille = (l.parse()?, h.parse()?);
        }
    }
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
            "air-par-point" => effets.air_par_point = v.parse()?,
            "contraste" => effets.contraste = v.parse()?,
            "couleur" => effets.couleur = v.parse()?,
            "maille-nuages" => effets.maille_nuages = v.parse()?,
            "definition" => effets.definition = v.parse()?,
            "sans" => {
                for e in v.split(',') {
                    *match e {
                        "etoiles" => &mut effets.etoiles,
                        "nuages" => &mut effets.nuages,
                        "ombres-nuages" => &mut effets.ombres_nuages,
                        "ombres-air" => &mut effets.ombres_air,
                        "ombres-relief" => &mut effets.ombres_relief,
                        "air" => &mut effets.air,
                        "villes" => &mut effets.villes,
                        "reflets" => &mut effets.reflets,
                        "relief" => &mut effets.relief,
                        "detail-lune" => &mut effets.detail_lune,
                        "detail-sol" => &mut effets.detail_sol,
                        "halo" => &mut effets.halo,
                        _ => return Err(format!("effet inconnu : {e}").into()),
                    } = false;
                }
            }
            "mesurer" => mesurees = v.parse()?,
            "date" => (quand, instant) = (date(v)?, None),
            "ancre" => p.ancre = corps()?,
            "cible" => p.cible = corps()?,
            "solidaire" => p.solidaire = v == "oui",
            "longitude" => p.longitude = degres()?,
            "latitude" => p.latitude = degres()?,
            "champ" => p.champ = degres()?,
            "droite" => p.ecart.0 = degres()?,
            "haut" => p.ecart.1 = degres()?,
            "cap" => p.cap = degres()?,
            "film" => film = v.parse()?,
            "rythme" => rythme = Some(v.parse::<f64>()?).filter(|r| *r >= 1.0),
            "fin-longitude" | "fin-latitude" | "fin-distance" | "fin-haut" | "fin-droite" | "fin-champ"
            | "fin-cap" => {
                fin.insert(&k[4..], v.parse::<f64>()?);
            }
            "bornes" => libre = v == "non",
            "sol" => sol = Some(v.parse::<f64>()?),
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
    let t = match instant {
        Some(t) => t,
        None => quand.vers_tai().map_err(|e| format!("{e:?}"))?.0,
    };
    let prendre = |p: &Point| {
        let camera = p.camera(&systeme, t).map_err(|e| format!("{e:?}"))?;
        Cliche::prendre(&systeme, &camera, p.correction, t).map_err(|e| format!("{e:?}"))
    };
    let mut cliche = prendre(&p)?;

    let horloge = kerr_hote::horloge::Horloge::demarrer();
    let debut = horloge.maintenant();
    let depuis = || Duree::en_secondes(horloge.maintenant() - debut);
    let prets = charger(&scene, &racine, finesse)?;
    println!("contenus prêts en {:.2} s", depuis());
    let gpu = Peripherique::ouvrir(adaptateur).map_err(|e| e.to_string())?;
    println!("{}", gpu.fiche());
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut moteur = Moteur::new(&gpu, format, &kerr_hote::equipe::ensemble).map_err(|e| e.to_string())?;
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
    let mut tuiles = garnir(&gpu, &mut s, &cliche, taille, &racine)?;
    // Chaque descente fait venir un sol plus fin, qui dit mieux où s'arrêter.
    for _ in 0..if sol.is_some() { 5 } else { 0 } {
        let corps = systeme.rang(&p.ancre).ok_or("ancre inconnue")?;
        let hauteur = s.survol(&cliche, corps).ok_or("aucun sol connu sous la caméra")?;
        p.distance.0 += sol.unwrap_or(hauteur) - hauteur;
        cliche = prendre(&p)?;
        tuiles += garnir(&gpu, &mut s, &cliche, taille, &racine)?;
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
    println!("volumes et images de travail : {} Mio", moteur.octets() >> 20);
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
    if film > 0 {
        let depart = p.clone();
        let mut flux = std::io::BufWriter::new(std::fs::File::create(sortie)?);
        let mut pire = Vec::new();
        let mut en_route = VecDeque::new();
        let (mut retards, mut processeur) = (Vec::new(), Vec::new());
        for i in 0..film {
            let part = f64::from(i) / f64::from((film - 1).max(1));
            // Départ et arrivée en douceur.
            let part = part * part * (3.0 - 2.0 * part);
            let mut p = depart.clone();
            for (k, &v) in &fin {
                let entre = |a: Radians| Radians(a.0 + (v.to_radians() - a.0) * part);
                match *k {
                    "longitude" => p.longitude = entre(p.longitude),
                    "latitude" => p.latitude = entre(p.latitude),
                    "haut" => p.ecart.1 = entre(p.ecart.1),
                    "droite" => p.ecart.0 = entre(p.ecart.0),
                    "cap" => p.cap = entre(p.cap),
                    "champ" => p.champ = entre(p.champ),
                    // Au-dessus du sol, chaque seconde divise l'altitude d'autant.
                    _ => {
                        let sol = 6_378_137.0 - 200.0;
                        let (a, b) = (depart.distance.0 - sol, v - sol);
                        p.distance =
                            Metres(sol + a * kerr_mesures::math::exp(part * kerr_mesures::math::ln(b / a)));
                    }
                }
            }
            if !libre {
                p.borner(&systeme, &depart);
            }
            let camera = p.camera(&systeme, t).map_err(|e| format!("{e:?}"))?;
            let cliche = Cliche::prendre(&systeme, &camera, p.correction, t).map_err(|e| format!("{e:?}"))?;
            if rythme.is_some() && i > 0 {
                let arrivees = arriver(&mut en_route, i);
                let avant = horloge.maintenant();
                for (d, t) in &arrivees {
                    s.poser(&gpu, d.carte, d.cle, t.as_ref());
                }
                let demandes = s.demander(&cliche, taille);
                processeur.push(Duree::en_secondes(horloge.maintenant() - avant) * 1e3);
                en_route.extend(
                    lire_tuiles(&racine, demandes)?
                        .into_iter()
                        .map(|(d, t)| (i, d, t)),
                );
                retards.push(s.retards());
            } else {
                garnir(&gpu, &mut s, &cliche, taille, &racine)?;
            }
            let suivante = Demande {
                cliche: &cliche,
                dt: Duration::from_secs_f64(1.0 / rythme.unwrap_or(60.0)),
                coupe: i == 0,
                ..demande
            };
            moteur
                .dessiner(&gpu, &mut s, &suivante)
                .map_err(|e| e.to_string())?;
            let octets = gpu.lire_image(&image).map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut flux, &octets)?;
            if let Some(d) = moteur.durees() {
                pire.push((d.iter().sum::<Duration>().as_secs_f64() * 1e3, i));
            }
        }
        std::io::Write::flush(&mut flux)?;
        pire.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(m), Some(p)) = (pire.get(pire.len() / 2), pire.last()) {
            println!(
                "film de {film} images, {:.2} ms médiane, {:.2} au pire (image {})",
                m.0, p.0, p.1
            );
        }
        // Après le premier dixième du film, le temps que le retard s'installe.
        retards.drain(..retards.len() / 10);
        let milieu = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            (
                v.get(v.len() / 2).copied().unwrap_or(0.0),
                v.last().copied().unwrap_or(0.0),
            )
        };
        for carte in 0..retards.first().map_or(0, Vec::len) {
            let (m, pire) = milieu(retards.iter().map(|r| r[carte]).collect());
            println!("tuiles {carte} : {m:.2} niveau manquant en médiane, {pire:.2} au pire");
        }
        if !processeur.is_empty() {
            let (m, pire) = milieu(processeur);
            println!("poser et choisir les tuiles : {m:.2} ms de processeur en médiane, {pire:.2} au pire");
        }
        println!("{sortie} en {:.2} s, {}x{} en rgba", depuis(), taille.0, taille.1);
        return Ok(());
    }
    let octets = gpu.lire_image(&image).map_err(|e| e.to_string())?;
    let (facteur, mesure) = moteur.exposition(&gpu).map_err(|e| e.to_string())?;
    println!("exposition {facteur:.3e}, luminance de référence {mesure:.3e} cd/m²");
    // D'un bloc : un disque plein se voit ici, pas à la fermeture silencieuse d'un tampon.
    std::fs::write(sortie, png(&octets, taille)?)?;
    println!("{sortie} en {:.2} s", depuis());
    if let Some(sienne) = notee
        .is_some()
        .then(|| lire_png(&args[0].replace(".txt", ".png")))
        .flatten()
    {
        match comparer(&sienne, &octets) {
            Some((moyen, loin)) => println!(
                "écart à l'image du joueur : {moyen:.2} niveau sur 255 en moyenne, {:.2} % des points à plus de huit",
                100.0 * loin
            ),
            None => println!("image du joueur d'une autre taille : pas comparée"),
        }
    }
    Ok(())
}

fn lire_png(f: &str) -> Option<Vec<u8>> {
    let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).ok()?));
    let mut l = d.read_info().ok()?;
    let mut o = vec![0; l.output_buffer_size()?];
    l.next_frame(&mut o).ok()?;
    Some(o)
}

/// Écart moyen, et part des points qui s'écartent de plus de huit niveaux. `None` : tailles différentes.
fn comparer(a: &[u8], b: &[u8]) -> Option<(f64, f64)> {
    if a.len() != b.len() {
        return None;
    }
    let ecarts = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y));
    let somme: u64 = ecarts.clone().map(u64::from).sum();
    let loin = a
        .as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0)
        .filter(|(p, q)| p.iter().zip(*q).any(|(x, y)| x.abs_diff(*y) > 8))
        .count();
    let points = a.len() as f64 / 4.0;
    // Trois couleurs, l'opacité est toujours la même.
    Some((somme as f64 / (3.0 * points), loin as f64 / points))
}

fn png(octets: &[u8], taille: (u32, u32)) -> Resultat<Vec<u8>> {
    let mut fichier = Vec::new();
    let mut e = png::Encoder::new(&mut fichier, taille.0, taille.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
    let mut w = e.write_header()?;
    w.write_image_data(octets)?;
    w.finish()?;
    Ok(fichier)
}

type Lue = (DemandeTuile, Option<Tuile>);

/// Tuiles posées par une image du jeu, au plus. La même que dans `application.rs`.
const PAR_IMAGE: usize = 8;
/// Images entre une demande et son arrivée : lue, décodée, puis prise au début d'une image.
const DELAI: u32 = 2;

/// Tuiles que le jeu recevrait à l'image `i`.
fn arriver(en_route: &mut VecDeque<(u32, DemandeTuile, Option<Tuile>)>, i: u32) -> Vec<Lue> {
    let mut o = Vec::new();
    while o.len() < PAR_IMAGE && en_route.front().is_some_and(|t| t.0 + DELAI <= i) {
        o.extend(en_route.pop_front().map(|(_, d, t)| (d, t)));
    }
    o
}

/// Lit des tuiles, toutes à la fois.
fn lire_tuiles(racine: &std::path::Path, demandes: Vec<DemandeTuile>) -> Resultat<Vec<Lue>> {
    let lues = std::thread::scope(|e| {
        let fils: Vec<_> = demandes
            .iter()
            .map(|d| e.spawn(|| kerr_hote::contenus::tuile(racine, &d.archive, d.place, d.nature)))
            .collect();
        fils.into_iter().map(|f| f.join().ok()).collect::<Vec<_>>()
    });
    demandes
        .into_iter()
        .zip(lues)
        .map(|(d, t)| {
            let t = t.ok_or("une tuile a paniqué")?.map_err(|e| e.to_string())?;
            Ok((d, Some(t)))
        })
        .collect()
}

/// Lit les tuiles que cette vue demande, jusqu'à la dernière.
fn garnir(
    gpu: &Peripherique,
    s: &mut SceneGpu,
    cliche: &Cliche,
    taille: (u32, u32),
    racine: &std::path::Path,
) -> Resultat<usize> {
    let mut tuiles = 0;
    loop {
        let demandes = s.demander(cliche, taille);
        if demandes.is_empty() {
            return Ok(tuiles);
        }
        // Une vue tient dans la mémoire : bien au-delà, des tuiles se chassent l'une l'autre.
        if tuiles > 5000 {
            return Err("les tuiles se redemandent sans fin".into());
        }
        tuiles += demandes.len();
        for (d, t) in lire_tuiles(racine, demandes)? {
            s.poser(gpu, d.carte, d.cle, t.as_ref());
        }
    }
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
                let lus = if t.sans_fichier() {
                    Ok(Vec::new())
                } else {
                    std::fs::read(racine.join(&t.fichier))
                };
                let r = lus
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
