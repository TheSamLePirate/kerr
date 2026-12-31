//! Examen d'une suite d'images, sans carte graphique.
//!
//!     kerr-examen <suite>            défauts de mouvement, leur image et leur place. Échoue s'il en trouve.
//!     kerr-examen <suite> <suite>    écart entre deux suites du même trajet. Échoue si leurs vues diffèrent.
//!
//! Écrit dans `examen/`, ou `comparaison/`, de la première suite : une courbe par image et une planche par défaut.
//! `kerr-capture <scène> <suite> parcours=<fichier>` fait la suite.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use kerr_mesures::repere::Vec3;
use kerr_suite::Image;
use kerr_suite::comparer::{Ecart, comparer};
use kerr_suite::defauts::lieu;
use kerr_suite::examen::{Constat, Genre, Seuils, Zone, examiner};
use kerr_suite::fichier;
use kerr_suite::note::{Fiche, Note, TITRES};

mod planche;

type Resultat<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let fait = match &args[..] {
        [a] => examen(a),
        [a, b] => comparaison(a, b),
        _ => Err("usage : kerr-examen <suite> [suite à comparer]".into()),
    };
    match fait {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("✗ {e}");
            ExitCode::from(2)
        }
    }
}

struct Suite {
    dossier: PathBuf,
    fiche: Fiche,
    notes: Vec<Note>,
}

impl Suite {
    fn ouvrir(dossier: &Path) -> Resultat<Self> {
        let lire = |f: &str| {
            std::fs::read_to_string(dossier.join(f)).map_err(|e| format!("{}/{f} : {e}", dossier.display()))
        };
        let fiche = Fiche::lire(&lire("suite.txt")?).ok_or("suite.txt illisible, ou d'une autre version")?;
        let texte = lire("images.tsv")?;
        let mut lignes = texte.lines();
        if lignes.next() != Some(TITRES) {
            return Err("images.tsv n'a pas les titres attendus".into());
        }
        let notes = lignes
            .enumerate()
            .map(|(i, l)| Note::lire(l).ok_or_else(|| format!("images.tsv, image {i} illisible")))
            .collect::<Result<Vec<_>, _>>()?;
        match fiche.valeur::<usize>("images") {
            None => println!("! suite interrompue : {} images notées", notes.len()),
            Some(n) if n != notes.len() => {
                return Err(format!("{n} images annoncées, {} notées : canaux=non ?", notes.len()).into());
            }
            _ => {}
        }
        Ok(Self {
            dossier: dossier.into(),
            fiche,
            notes,
        })
    }

    fn image(&self, rang: usize) -> Resultat<Image> {
        let f = self
            .dossier
            .join("canaux")
            .join(fichier::nom(self.notes[rang].numero));
        let o = std::fs::read(&f).map_err(|e| format!("{} : {e}", f.display()))?;
        fichier::lire(&o).map_err(|e| format!("{} : {e}", f.display()).into())
    }

    /// Lit toutes les images dans l'ordre, plusieurs à la fois : les décoder est le plus long.
    fn lire_tout<T>(
        &self,
        suite: impl FnOnce(&mut dyn FnMut(usize) -> Resultat<Image>) -> Resultat<T>,
    ) -> Resultat<T> {
        const LECTEURS: usize = 6;
        std::thread::scope(|e| {
            let files: Vec<_> = (0..LECTEURS)
                .map(|k| {
                    let (envoi, file) = std::sync::mpsc::sync_channel(2);
                    e.spawn(move || {
                        for i in (k..self.notes.len()).step_by(LECTEURS) {
                            if envoi.send(self.image(i).map_err(|e| e.to_string())).is_err() {
                                return;
                            }
                        }
                    });
                    file
                })
                .collect();
            suite(&mut |i| Ok(files[i % LECTEURS].recv()??))
        })
    }

    /// L'image telle qu'elle se voyait, si la suite l'a gardée.
    fn vue(&self, numero: u32) -> Option<planche::Vue> {
        planche::Vue::lire(&self.dossier.join("vues").join(format!("{numero:06}.png")))
    }

    /// Secondes du trajet.
    fn instant(&self, numero: u32) -> f64 {
        let n = self.notes.iter().find(|n| n.numero == numero);
        let pas = n.map_or(0.0, |n| n.pas as f64 / 705_600_000.0);
        self.fiche.valeur::<f64>("de").unwrap_or(0.0) + f64::from(numero) * pas
    }
}

/// Longitude et latitude [°] du centre d'une zone, et le corps qu'elle montre.
fn place(suite: &Suite, image: &Image, (x, y, l, h): Zone) -> String {
    let i = (y + h / 2) * image.taille.0 + x + l / 2;
    let Some((corps, p)) = lieu(image, i) else {
        return "dans le ciel".into();
    };
    let nom = suite
        .fiche
        .texte("corps")
        .and_then(|t| t.split(' ').nth(corps - 1))
        .unwrap_or("?");
    let Vec3 { x, y, z } = p;
    let lon = kerr_mesures::math::atan2(y, x).to_degrees();
    let lat = kerr_mesures::math::atan2(z, kerr_mesures::math::hypot(x, y)).to_degrees();
    format!(
        "{nom}, longitude {lon:.4}, latitude géocentrique {lat:.4}, à {:.0} m",
        image.distance[i]
    )
}

fn dire(suite: &Suite, c: &Constat) -> Resultat<String> {
    let unite = match c.genre {
        Genre::Scintillement => format!("± {:.2} % de lumière", 100.0 * c.ampleur),
        Genre::SautDeLumiere | Genre::SautDExposition => format!("{:.1} % de lumière", 100.0 * c.ampleur),
        Genre::SautDeDetail => format!("{:.2} niveau", c.ampleur),
        Genre::SautDePlace => format!("{:.0} points", c.ampleur),
        Genre::Suite | Genre::Repetee => String::new(),
    };
    let mut t = format!("{} : image {} ({:.2} s)", c.genre, c.pire, suite.instant(c.pire));
    if c.derniere > c.premiere {
        write!(t, ", de {} à {}", c.premiere, c.derniere)?;
    }
    if !unite.is_empty() {
        write!(t, ", {unite}")?;
    }
    if let (Some(z), Some(rang)) = (c.zone, suite.notes.iter().position(|n| n.numero == c.pire)) {
        let image = suite.image(rang)?;
        write!(
            t,
            ", zone {}x{} en {},{} : {}",
            z.2,
            z.3,
            z.0,
            z.1,
            place(suite, &image, z)
        )?;
    }
    Ok(t)
}

fn examen(dossier: &Path) -> Resultat<bool> {
    let suite = Suite::ouvrir(dossier)?;
    let sortie = dossier.join("examen");
    std::fs::create_dir_all(&sortie)?;
    let e = suite.lire_tout(|lire| examiner(&suite.notes, &Seuils::default(), lire))?;
    let mut t =
        String::from("image\tsecondes\tsuivie\tbattement\tgrain\tniveau\tmanque\tmouvement\texposition\n");
    for m in &e.courbe {
        let exposition = suite
            .notes
            .iter()
            .find(|n| n.numero == m.numero)
            .map_or(0.0, |n| n.exposition);
        writeln!(
            t,
            "{}\t{:.4}\t{:.4}\t{:.6}\t{:.6}\t{:.4}\t{:.4}\t{:.3}\t{exposition:e}",
            m.numero,
            suite.instant(m.numero),
            m.suivie,
            m.battement,
            m.grain,
            m.niveau,
            m.manque,
            m.mouvement
        )?;
    }
    std::fs::write(sortie.join("courbe.tsv"), t)?;
    let pire = |f: &dyn Fn(&kerr_suite::examen::Mesure) -> f64| {
        e.courbe
            .iter()
            .map(|m| (f(m), m.numero))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap_or((0.0, 0))
    };
    println!(
        "{} images, {}",
        suite.notes.len(),
        suite.fiche.texte("titre").unwrap_or("sans titre")
    );
    for (nom, (v, i), unite) in [
        (
            "écart d'un carré à sa ligne droite",
            pire(&|m| 100.0 * f64::from(m.battement)),
            "%",
        ),
        ("grain moyen", pire(&|m| 100.0 * f64::from(m.grain)), "%"),
        ("changement de finesse", pire(&|m| f64::from(m.niveau)), "niveau"),
        ("finesse manquante", pire(&|m| f64::from(m.manque)), "niveau"),
        ("déplacement par image", pire(&|m| m.mouvement), "points"),
    ] {
        println!("  {nom} : {v:.3} {unite} au pire, image {i}");
    }
    let mut rapport = String::new();
    for (k, c) in e.constats.iter().enumerate() {
        let l = dire(&suite, c)?;
        println!("✗ {l}");
        writeln!(rapport, "{l}")?;
        if let (Some(v), true) = (suite.vue(c.pire), k < 40) {
            let genre = c.genre.to_string().replace([' ', '\''], "-");
            let taille = suite
                .notes
                .iter()
                .position(|n| n.numero == c.pire)
                .map(|r| suite.image(r))
                .transpose()?
                .map(|i| i.taille);
            planche::defaut(&v, c.zone, taille).ecrire(&sortie.join(format!("{:06}-{genre}.png", c.pire)))?;
        }
    }
    std::fs::write(sortie.join("constats.txt"), rapport)?;
    if e.sain() {
        println!("✓ aucun défaut");
    }
    Ok(e.sain())
}

fn comparaison(a: &Path, b: &Path) -> Resultat<bool> {
    let (sa, sb) = (Suite::ouvrir(a)?, Suite::ouvrir(b)?);
    let sortie = a.join("comparaison");
    std::fs::create_dir_all(&sortie)?;
    let mut t =
        String::from("image\tidentique\tmeme_vue\tecart_moyen\tecart_pire\tzone\tdistance\tdetail_gagne\n");
    let mut ecarts: Vec<Ecart> = Vec::new();
    sa.lire_tout(|a| {
        sb.lire_tout(|b| {
            for i in 0..sa.notes.len().min(sb.notes.len()) {
                let e = comparer(&a(i)?, &b(i)?).ok_or("les deux suites n'ont pas la même taille")?;
                let (x, y, l, h) = e.zone;
                writeln!(
                    t,
                    "{}\t{}\t{}\t{:.6}\t{:.6}\t{x},{y},{l},{h}\t{:.2e}\t{:.4}",
                    e.numero, e.identique, e.meme_vue, e.moyen, e.pire, e.distance, e.detail
                )?;
                ecarts.push(e);
            }
            Ok(())
        })
    })?;
    std::fs::write(sortie.join("comparaison.tsv"), t)?;
    let memes = ecarts.iter().filter(|e| e.identique).count();
    let vues = ecarts.iter().filter(|e| e.meme_vue).count();
    println!(
        "{} images contre {} : {memes} identiques au bit près, {vues} de même vue",
        sa.notes.len(),
        sb.notes.len()
    );
    if let Some(p) = ecarts.iter().max_by(|a, b| a.pire.total_cmp(&b.pire)) {
        let n = ecarts.len() as f64;
        println!(
            "  écart de lumière : {:.4} % en moyenne, {:.3} % dans le pire carré, image {} en {},{}",
            100.0 * ecarts.iter().map(|e| e.moyen).sum::<f64>() / n,
            100.0 * p.pire,
            p.numero,
            p.zone.0,
            p.zone.1
        );
        println!(
            "  finesse gagnée par la seconde : {:.3} niveau en moyenne",
            ecarts.iter().map(|e| e.detail).sum::<f64>() / n
        );
        if let (false, Some(u), Some(v)) = (p.identique, sa.vue(p.numero), sb.vue(p.numero)) {
            planche::cote_a_cote(&u, &v).ecrire(&sortie.join(format!("{:06}.png", p.numero)))?;
        }
    }
    let partie = |s: &Suite| s.fiche.texte("partie").map(str::to_owned);
    let meme_partie = partie(&sa).is_some() && partie(&sa) == partie(&sb);
    println!(
        "  partie finale : {}",
        if meme_partie { "la même" } else { "différente" }
    );
    Ok(vues == ecarts.len() && sa.notes.len() == sb.notes.len() && meme_partie)
}
