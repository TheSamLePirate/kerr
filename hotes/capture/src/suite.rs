//! Un trajet écrit devient une suite d'images : la vraie partie, avancée d'un pas exact, chaque image notée avec ses canaux.
//!
//! Un moment noté par le joueur (`vue-007-moment.txt`) se refilme par le même chemin : ses images, avec leurs vraies durées.
//!
//! Le rendu prend le temps qu'il faut. Le même trajet redonne les mêmes images, et la partie ne sait pas qu'on la filme. Plan, C06.

use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kerr_jeu::moment::{Moment, Reglages as Notes};
use kerr_jeu::parcours::{self, Etape, Parcours};
use kerr_jeu::partie::Partie;
use kerr_langue::Langue;
use kerr_mesures::releve::Empreinte;
use kerr_mesures::temps::Duree;
use kerr_rendu::canaux::Releve;
use kerr_rendu::cartes::Finesse;
use kerr_rendu::moteur::{Archives, Demande, Moteur};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};
use kerr_rendu::reglages::Reglages;
use kerr_session::IdSession;
use kerr_suite::defauts::Battement;
use kerr_suite::note::{FORMAT, Fiche, Note, TITRES};
use kerr_suite::{Image, fichier};
use kerr_vue::cliche::Cliche;

use crate::{Resultat, arriver, charger, garnir, lire_tuiles};

/// Écrivains de fichiers. Comprimer une image prend plus de temps que la calculer.
const ECRIVAINS: usize = 6;
/// Images où un défaut « saut » prive la vue de ses nouvelles tuiles, puis les fait paraître sans fondu.
const PRIVATION: u32 = 90;

/// Défauts mis exprès, pour prouver que l'analyse les voit.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Defaut {
    Aucun,
    /// Une tache au milieu de l'image bat pendant douze images, à partir de celle-ci.
    Scintillement(u32, f32),
    /// Les tuiles attendent cette image et paraissent d'un coup.
    Saut(u32),
    /// Une image filmée fait avancer la partie.
    Partie(u32),
}
impl Defaut {
    fn lire(t: &str) -> Option<Self> {
        let mut m = t.split(':');
        let genre = m.next()?;
        let image = m.next()?.parse().ok()?;
        match (genre, m.next()) {
            ("scintillement", a) => Some(Self::Scintillement(
                image,
                a.map_or(Some(0.01), |a| a.parse().ok())?,
            )),
            ("saut", None) => Some(Self::Saut(image)),
            ("partie", None) => Some(Self::Partie(image)),
            _ => None,
        }
    }
}

/// « 60 », « 24000/1001 » : la durée exacte d'une image.
fn pas_de(cadence: &str) -> Option<Duree> {
    let (n, d) = cadence.split_once('/').unwrap_or((cadence, "1"));
    Duree::fraction(d.parse().ok()?, n.parse().ok()?).filter(|p| *p > Duree::ZERO && *p <= Duree::secondes(1))
}

enum AEcrire {
    Canaux(PathBuf, Box<Image>),
    Vue(PathBuf, Vec<u8>, (u32, u32)),
}

fn ecrire(t: AEcrire) -> Resultat<()> {
    match t {
        AEcrire::Canaux(f, image) => {
            let mut octets = std::io::Cursor::new(Vec::new());
            fichier::ecrire(&image, &mut octets)?;
            // D'un bloc : un disque plein se voit ici.
            Ok(std::fs::write(f, octets.into_inner())?)
        }
        AEcrire::Vue(f, octets, taille) => Ok(std::fs::write(f, crate::png(&octets, taille)?)?),
    }
}

fn ecrivain(file: &Mutex<Receiver<AEcrire>>) -> Result<(), String> {
    loop {
        let t = file.lock().map_err(|e| e.to_string())?.recv();
        match t {
            Ok(t) => ecrire(t).map_err(|e| e.to_string())?,
            Err(_) => return Ok(()),
        }
    }
}

fn en_image(r: Releve, note: Note) -> Image {
    let un = |v: &[[f32; 4]], k: usize| v.iter().map(|p| p[k]).collect();
    let lumiere = r
        .lumiere
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| [0, 2, 4, 6].map(|i| u16::from_le_bytes([p[i], p[i + 1]])))
        .collect();
    Image {
        note,
        taille: (r.taille.0 as usize, r.taille.1 as usize),
        lumiere,
        distance: un(&r.place, 0),
        corps: un(&r.place, 1),
        part: un(&r.place, 2),
        nuages: un(&r.place, 3),
        couleur: un(&r.detail, 0),
        relief: un(&r.detail, 1),
        possible: un(&r.detail, 2),
        point: un(&r.detail, 3),
    }
}

/// Ce qu'on filme.
enum Source {
    /// Des gestes, joués à pas exact.
    Trajet(Parcours),
    /// Des images déjà vues, reprises une à une.
    Moment(Box<Moment>),
}

/// L'image suivante, quelle que soit la source.
struct Suivante {
    cliche: Cliche,
    ecoule: Duree,
    coupe: bool,
}

/// Déroule la source : la partie, les réglages et ce que le trajet dit.
struct Deroule<'a> {
    source: &'a Source,
    partie: Partie,
    pas: Duree,
    rang: usize,
    etape: usize,
    /// Instant de l'image suivante.
    t: Duree,
    fin: f64,
    reglages: Reglages,
    notes: Option<Arc<Notes>>,
    /// Réglages demandés en ligne de commande : ils l'emportent.
    imposes: &'a BTreeMap<&'a str, &'a str>,
}
impl Deroule<'_> {
    fn poser(&mut self, c: &str, v: &str) {
        if !self.imposes.contains_key(c) {
            self.reglages.poser(c, v);
        }
    }

    /// `None` : fini.
    fn suivante(&mut self) -> Result<Option<Suivante>, String> {
        let source = self.source;
        let s = match source {
            Source::Trajet(p) => self.jouer(p)?,
            Source::Moment(m) => match m.images.get(self.rang) {
                None => None,
                Some(p) => {
                    if self.notes.as_ref() != Some(&p.reglages) {
                        for (c, v) in p.reglages.iter() {
                            self.poser(c, v);
                        }
                        self.notes = Some(Arc::clone(&p.reglages));
                    }
                    // La première image n'a pas de durée : ce qui la précède est perdu.
                    let ecoule = if self.rang == 0 { Duree::ZERO } else { p.ecoule };
                    self.t = self.t + ecoule;
                    if self.depasse() {
                        return Ok(None);
                    }
                    Some(Suivante {
                        cliche: p
                            .cliche(&self.partie)
                            .map_err(|e| format!("image {}, vue impossible : {e:?}", self.rang))?,
                        ecoule,
                        coupe: p.coupe || self.rang == 0,
                    })
                }
            },
        };
        self.rang += 1;
        Ok(s)
    }

    fn depasse(&self) -> bool {
        self.t.en_secondes() > self.fin + 1e-9
    }

    fn jouer(&mut self, p: &Parcours) -> Result<Option<Suivante>, String> {
        self.t = Duree::flicks(self.pas.en_flicks() * self.rang as i128);
        // Avant de jouer : la partie finit à la dernière image filmée, pas une plus loin.
        if self.depasse() {
            return Ok(None);
        }
        let t = self.t.en_secondes();
        while let Some((_, etape)) = p.etapes.get(self.etape).filter(|e| e.0 <= t + 1e-9) {
            self.etape += 1;
            match etape {
                Etape::Jeu(c) => self
                    .partie
                    .commander(c.clone())
                    .map_err(|r| format!("à {t:.2} s, {c:?} refusé : {r:?}"))?,
                Etape::Effet(c, v) => self.poser(c, v),
                Etape::Expliquer { fait, .. } => println!("{t:6.2} s · {fait}"),
                Etape::Note(n) => println!("{t:6.2} s · {n}"),
                Etape::Quitter => return Ok(None),
                Etape::Scene(_) | Etape::Vue(_) | Etape::Endurance(_) | Etape::Perdre | Etape::Ouvrir => {
                    return Err(format!("à {t:.2} s, {etape:?} demande la fenêtre"));
                }
                // Le film garde déjà chaque image, et rien ne se mesure ici.
                _ => {}
            }
        }
        let ecoule = if self.rang == 0 { Duree::ZERO } else { self.pas };
        self.partie.avancer(ecoule);
        let cliche = self
            .partie
            .cliche(ecoule)
            .map_err(|e| format!("à {t:.2} s, vue impossible : {e:?}"))?;
        Ok(Some(Suivante {
            cliche,
            ecoule,
            coupe: self.rang == 0,
        }))
    }
}

/// `trajet` : un parcours écrit, ou un moment, qui dit lui-même sa scène.
pub fn filmer(scene: &str, dossier: &str, trajet: &str, mut cles: BTreeMap<&str, &str>) -> Resultat<()> {
    let racine = PathBuf::from(cles.remove("contenu").unwrap_or("contenu"));
    let texte = std::fs::read_to_string(trajet)?;
    let source = if Moment::est(&texte) {
        Source::Moment(Box::new(Moment::lire(&texte)?))
    } else {
        Source::Trajet(parcours::lire(&texte, &|c, v| Reglages::default().poser(c, v))?)
    };
    let (scene, titre, duree, taille_vue) = match &source {
        Source::Trajet(p) => (scene.to_owned(), p.titre.clone(), p.duree, None),
        Source::Moment(m) => (
            m.vue.scene.clone(),
            m.vue.resume(Langue::Francais),
            m.duree().en_secondes(),
            m.vue.note("taille").map(str::to_owned),
        ),
    };
    let scene = scene.as_str();
    let mut oui = |cle: &str| match cles.remove(cle) {
        None | Some("oui") => Ok(true),
        Some("non") => Ok(false),
        Some(v) => Err(format!("{cle}={v} : oui ou non attendu")),
    };
    let (canaux, vues) = (oui("canaux")?, oui("vues")?);
    let (cadence, pas) = match (&source, cles.remove("cadence")) {
        (Source::Trajet(_), c) => {
            let c = c.unwrap_or("60");
            (c, pas_de(c).ok_or("cadence=60 ou cadence=24000/1001 attendu")?)
        }
        // Un moment garde la durée de chacune de ses images : c'est elle qui montre un à-coup.
        (Source::Moment(_), None) => ("vraie", Duree::ZERO),
        (Source::Moment(_), Some(_)) => return Err("un moment a déjà sa cadence".into()),
    };
    let taille = {
        let (l, h) = cles
            .remove("taille")
            .or(taille_vue.as_deref())
            .unwrap_or("1920x1080")
            .split_once('x')
            .ok_or("taille=1920x1080 attendu")?;
        (l.parse()?, h.parse()?)
    };
    let finesse = match cles.remove("finesse").unwrap_or("haute") {
        "haute" => Finesse::Haute,
        "moyenne" => Finesse::Moyenne,
        "basse" => Finesse::Basse,
        _ => return Err("finesse inconnue".into()),
    };
    let adaptateur = match cles.remove("adaptateur") {
        Some("logiciel") => Adaptateur::Logiciel,
        _ => Adaptateur::Materiel,
    };
    let secondes = |v: Option<&str>, sinon: f64| v.map_or(Ok(sinon), str::parse::<f64>);
    let (de, a) = (
        secondes(cles.remove("de"), 0.0)?,
        secondes(cles.remove("a"), duree)?,
    );
    // Le jeu avance d'autant entre deux images gardées : un accéléré, ou une longue vérification qui ne ralentit pas le rendu.
    let une_sur: u32 = cles.remove("une-sur").unwrap_or("1").parse()?;
    if une_sur == 0 {
        return Err("une-sur=1 ou plus attendu".into());
    }
    let defaut = match cles.remove("defaut") {
        None => Defaut::Aucun,
        Some(d) => Defaut::lire(d).ok_or("defaut=scintillement:120:0.01, saut:120 ou partie:120 attendu")?,
    };
    // Les tuiles attendues à chaque image, ou servies comme dans le jeu : quelques-unes à la fois, en retard.
    let comme_le_jeu = match cles.remove("tuiles") {
        None | Some("attendues") => false,
        Some("jeu") => true,
        Some(_) => return Err("tuiles=attendues ou tuiles=jeu attendu".into()),
    };
    // Le reste règle l'image, et l'emporte sur le trajet.
    let mut reglages = Reglages::default();
    for (c, v) in &cles {
        if !reglages.poser(c, v) {
            return Err(format!("clé ou valeur inconnue : {c}={v}").into());
        }
    }

    let dossier = Path::new(dossier);
    if dossier.join("suite.txt").exists() {
        return Err(format!("{} contient déjà une suite", dossier.display()).into());
    }
    for d in ["canaux", "vues"] {
        std::fs::create_dir_all(dossier.join(d))?;
    }
    let lire = |f: &str| std::fs::read(racine.join(f));
    let partie = Partie::commencer(scene, IdSession(1), &lire).map_err(|e| format!("{e:?}"))?;
    let decor = partie.scene().clone();
    let horloge = kerr_hote::horloge::Horloge::demarrer();
    let debut = horloge.maintenant();
    let prets = charger(&decor, &racine, finesse)?;
    let gpu = Peripherique::ouvrir(adaptateur).map_err(|e| e.to_string())?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut moteur = Moteur::new(&gpu, format, &kerr_hote::equipe::ensemble).map_err(|e| e.to_string())?;
    moteur.effets = reglages.effets;
    if canaux {
        moteur
            .ouvrir_canaux(&gpu, &kerr_hote::equipe::ensemble)
            .map_err(|e| e.to_string())?;
    }
    let (tables, fautes) = kerr_hote::contenus::tables(&racine, &decor);
    for f in fautes {
        eprintln!("! {f}");
    }
    let mut fiche = Fiche::default();
    fiche.poser("format", FORMAT);
    fiche.poser("titre", &titre);
    fiche.poser("scene", scene);
    // Le nom seul : un chemin dit qui a filmé.
    let nom = Path::new(trajet)
        .file_name()
        .map_or("?".into(), |n| n.to_string_lossy());
    fiche.poser("parcours", nom);
    fiche.poser("parcours-empreinte", Empreinte::brute(texte.as_bytes()));
    fiche.poser("taille", format!("{}x{}", taille.0, taille.1));
    fiche.poser("cadence", cadence);
    fiche.poser("de", de);
    fiche.poser("a", a);
    fiche.poser("une-sur", une_sur);
    fiche.poser("finesse", format!("{finesse:?}").to_lowercase());
    fiche.poser("tuiles", if comme_le_jeu { "jeu" } else { "attendues" });
    fiche.poser("archives", tables.len());
    fiche.poser("adaptateur", &gpu.fiche().nom);
    fiche.poser("version", env!("CARGO_PKG_VERSION"));
    fiche.poser("revision", kerr_hote::REVISION);
    fiche.poser("systeme", std::env::consts::OS);
    fiche.poser(
        "corps",
        decor
            .corps
            .iter()
            .map(|c| c.nom.to_string())
            .collect::<Vec<_>>()
            .join(" "),
    );
    fiche.poser("reglages", reglages.ecrire().trim());
    fiche.poser("defaut", format!("{defaut:?}").to_lowercase());
    std::fs::write(dossier.join("suite.txt"), fiche.ecrire())?;
    let mut liste = std::io::BufWriter::new(std::fs::File::create(dossier.join("images.tsv"))?);
    writeln!(liste, "{TITRES}")?;

    let archives = Archives { tables, pile: 256 };
    let mut s = moteur
        .atelier()
        .charger(&gpu, &decor, &|f| prets.get(f).cloned(), &archives)
        .map_err(|e| e.to_string())?;
    let image = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("suite"),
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
    let cible = image.create_view(&wgpu::TextureViewDescriptor::default());
    println!(
        "prêt en {:.1} s, {}",
        Duree::en_secondes(horloge.maintenant() - debut),
        gpu.fiche().nom
    );

    let mut deroule = Deroule {
        source: &source,
        partie,
        pas,
        rang: 0,
        etape: 0,
        t: Duree::ZERO,
        fin: a,
        reglages,
        notes: None,
        imposes: &cles,
    };
    let (envoi, file) = sync_channel::<AEcrire>(ECRIVAINS);
    let file = Arc::new(Mutex::new(file));
    let filmees = std::thread::scope(|e| -> Resultat<u32> {
        let equipe: Vec<_> = (0..ECRIVAINS)
            .map(|_| {
                let file = file.clone();
                e.spawn(move || ecrivain(&file))
            })
            .collect();
        // Seuls les écrivains tiennent la file : morts, l'envoi échoue au lieu d'attendre toujours.
        drop(file);
        let mut en_route = VecDeque::new();
        let mut numero = 0u32;
        let mut battement = None;
        let mut rang = 0u32;
        let mene = loop {
            let Suivante {
                cliche,
                ecoule,
                coupe,
            } = match deroule.suivante() {
                Ok(Some(s)) => s,
                Ok(None) => break Ok(()),
                Err(e) => break Err(e),
            };
            moteur.effets = deroule.reglages.effets;
            let t = deroule.t.en_secondes();
            let dt = Duration::from_secs_f64(ecoule.en_secondes().max(0.0));
            let filme = t + 1e-9 >= de && rang.is_multiple_of(une_sur);
            let calculee = moteur.effets.taille(taille);
            let (prive, brusque) = match defaut {
                Defaut::Saut(n) => (
                    (n.saturating_sub(PRIVATION)..n).contains(&numero) && filme,
                    (n..n + 30).contains(&numero) && filme,
                ),
                _ => (false, false),
            };
            let tuiles = if prive {
                Ok(())
            } else if comme_le_jeu && rang > 0 {
                for (d, t) in &arriver(&mut en_route, rang) {
                    s.poser(&gpu, d.carte, d.cle, t.as_ref());
                }
                let demandes = s.demander(&cliche, calculee);
                lire_tuiles(&racine, demandes)
                    .map(|l| en_route.extend(l.into_iter().map(|(d, t)| (rang, d, t))))
            } else {
                garnir(&gpu, &mut s, &cliche, calculee, &racine).map(|_| ())
            };
            if let Err(e) = tuiles {
                break Err(e.to_string());
            }
            let demande = Demande {
                cliche: &cliche,
                vers: &cible,
                taille,
                // Dix secondes d'un coup : un fondu y est déjà fini.
                dt: if brusque { Duration::from_secs(10) } else { dt },
                coupe,
            };
            if let Err(e) = moteur.dessiner(&gpu, &mut s, &demande) {
                break Err(e.to_string());
            }
            if let Some(h) = s.survol(&cliche, deroule.partie.rang_ancre()) {
                deroule.partie.survoler(h);
            }
            rang += 1;
            if !filme {
                continue;
            }
            if defaut == Defaut::Partie(numero) {
                deroule.partie.avancer(ecoule);
            }
            let mut faire = || -> Resultat<()> {
                if let Some(r) = moteur.relever(&gpu).map_err(|e| e.to_string())? {
                    let note = Note::new(numero, ecoule.en_flicks(), r.exposition, &cliche);
                    writeln!(liste, "{}", note.ecrire())?;
                    let mut i = en_image(r, note);
                    if let Defaut::Scintillement(n, amplitude) = defaut
                        && (n..n + 12).contains(&numero)
                    {
                        if battement.is_none() {
                            battement = Battement::au_milieu(&i, amplitude);
                        }
                        if let Some(b) = &battement {
                            b.appliquer(&mut i);
                        }
                    }
                    let f = dossier.join("canaux").join(fichier::nom(numero));
                    envoi.send(AEcrire::Canaux(f, Box::new(i)))?;
                } else {
                    // Sans canaux non plus, aucune image n'est sans numéro ni instant.
                    let (facteur, _) = moteur.exposition(&gpu).map_err(|e| e.to_string())?;
                    let note = Note::new(numero, ecoule.en_flicks(), facteur, &cliche);
                    writeln!(liste, "{}", note.ecrire())?;
                }
                if vues {
                    let octets = gpu.lire_image(&image).map_err(|e| e.to_string())?;
                    let f = dossier.join("vues").join(format!("{numero:06}.png"));
                    envoi.send(AEcrire::Vue(f, octets, taille))?;
                }
                Ok(())
            };
            if let Err(e) = faire() {
                break Err(e.to_string());
            }
            numero += 1;
        };
        drop(envoi);
        for f in equipe {
            f.join().map_err(|_| "un écrivain a paniqué")??;
        }
        mene?;
        Ok(numero)
    })?;
    liste.flush()?;
    let duree = Duree::en_secondes(horloge.maintenant() - debut);
    fiche.poser("images", filmees);
    fiche.poser("calculee", {
        let (l, h) = moteur.effets.taille(taille);
        format!("{l}x{h}")
    });
    // La partie telle qu'elle finit : la même, filmée ou non.
    let fin = Empreinte::brute(&deroule.partie.sauvegarder());
    fiche.poser("partie", fin);
    std::fs::write(dossier.join("suite.txt"), fiche.ecrire())?;
    println!(
        "{filmees} images en {duree:.0} s, {:.0} ms chacune. Partie {fin}",
        duree * 1e3 / f64::from(filmees.max(1))
    );
    Ok(())
}
