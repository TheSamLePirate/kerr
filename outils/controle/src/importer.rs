//! Lecture des annexes du plan. Chaque compte est confronté au nombre annoncé par l'annexe elle-même.

use std::collections::BTreeMap;
use std::path::Path;

use crate::registre::Entree;
use crate::{GEL, Resultat, lire};

pub fn importer(plan: &Path, racine: &Path) -> Resultat {
    let annexe = |n: &str| lire(&plan.join("annexes").join(n));
    let mut e = Vec::new();
    e.extend(reglages(&annexe("A-reglages-scenes.md")?));
    e.extend(actions(&annexe("B-actions.md")?));
    e.extend(automatisation(&annexe("C-automatisation.md")?));
    e.extend(dettes(&annexe("E-dettes.md")?));
    e.extend(preuves(&annexe("F-preuves.md")?));
    e.extend(arguments(&annexe("G-arguments.md")?));
    e.extend(epreuves(&annexe("I-parcours-visuels.md")?));
    e.extend(ressources(&annexe("J-ressources.md")?));

    // Nombres publiés par le plan directeur, au 30 décembre 2026.
    let annonces = [
        ("REG", 523),
        ("SC", 109),
        ("TARS", 90),
        ("CREW", 117),
        ("UI", 244),
        ("BH", 298 + 944),
        ("DG", 361),
        ("DL", 2),
        ("EXP", 50),
        ("TST", 1841),
        ("ARG", 556),
        ("EPR", 109),
        ("RES", 36),
    ];
    let mut comptes: BTreeMap<&str, usize> = BTreeMap::new();
    for x in &e {
        *comptes.entry(x.famille()).or_default() += 1;
    }
    let fautes: Vec<_> = annonces
        .iter()
        .filter(|(f, n)| comptes.get(f) != Some(n))
        .map(|(f, n)| format!("{f} : {n} annoncées, {} lues", comptes.get(f).unwrap_or(&0)))
        .collect();
    if !fautes.is_empty() {
        return Err(fautes);
    }
    let mut texte =
        format!("# Engendré par `kerr-controle importer` depuis les annexes du plan, révision {GEL}.\n");
    texte.push_str("# id\tlibelle\tsource\trepere\n");
    for x in &e {
        texte.push_str(&format!("{}\t{}\t{}\t{}\n", x.id, x.libelle, x.source, x.repere));
    }
    std::fs::write(racine.join("registre/inventaire.tsv"), texte).map_err(|e| vec![e.to_string()])?;
    Ok(format!("{} entrées importées : {comptes:?}", e.len()))
}

/// Premier texte entre accents graves.
fn code(s: &str) -> Option<&str> {
    let s = &s[s.find('`')? + 1..];
    Some(&s[..s.find('`')?])
}

/// `…/blob/<gel>/chemin#L12` ou lien relatif au jeu, rendu en `chemin#L12`.
fn source(s: &str) -> Option<String> {
    if let Some(i) = s.find(GEL) {
        let s = &s[i + GEL.len() + 1..];
        return Some(s[..s.find(')')?].to_owned());
    }
    let s = &s[s.find("black-hole-gpu/docs/")? + "black-hole-gpu/".len()..];
    Some(format!("local:{}", &s[..s.find(')')?]))
}

fn ligne_de(source: &str) -> &str {
    source.rsplit_once('#').map_or("", |s| s.1)
}

fn entree(id: String, libelle: &str, source: String, repere: &str) -> Entree {
    Entree {
        id: id.replace(char::is_whitespace, "_"),
        libelle: libelle.trim().replace('\t', " "),
        source,
        repere: repere.replace('\t', " "),
    }
}

/// Lignes d'une annexe avec le titre de leur section.
fn sections(texte: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut titre = "";
    texte.lines().map(move |l| {
        if l.starts_with('#') {
            titre = l.trim_start_matches('#').trim();
        }
        (titre, l)
    })
}

fn reglages(t: &str) -> Vec<Entree> {
    t.lines()
        .filter_map(|l| {
            let c = code(l)?;
            let s = source(l)?;
            if l.starts_with("| SC-") {
                Some(entree(l[2..8].to_owned(), c, s, c))
            } else if l.starts_with("| `") {
                Some(entree(format!("REG-{c}"), c, s, c))
            } else {
                None
            }
        })
        .collect()
}

fn actions(t: &str) -> Vec<Entree> {
    sections(t)
        .filter_map(|(titre, l)| {
            if !(l.starts_with("| `") || l.starts_with("- ")) {
                return None;
            }
            let (c, s) = (code(l)?, source(l)?);
            let n = ligne_de(&s).to_owned();
            Some(match titre {
                x if x.starts_with("TARS") => entree(format!("TARS-{c}"), c, s, c),
                x if x.starts_with("Crew") => entree(format!("CREW-{c}"), c, s, c),
                x if x.starts_with("Axes") => entree(format!("AXE-{c}"), c, s, c),
                x if x.starts_with("Identifiants") => entree(format!("UI-{c}-{n}"), c, s, c),
                _ => {
                    // La ligne d'aide : son texte sans le lien ni la liaison.
                    let texte = l.split_once(" · ").map_or(l, |x| x.1);
                    entree(
                        format!("CLA-{n}"),
                        &format!("{titre} : {}", texte.replace('`', "")),
                        s,
                        "",
                    )
                }
            })
        })
        .collect()
}

fn automatisation(t: &str) -> Vec<Entree> {
    let mut e = Vec::new();
    let mut titre: Option<&str> = None;
    for l in t.lines() {
        if let Some(x) = l.strip_prefix("### ") {
            titre = Some(x.trim_matches('`'));
        } else if l.starts_with("[L")
            && let (Some(x), Some(s)) = (titre.take(), source(l))
        {
            e.push(entree(format!("BH-{}", ligne_de(&s)), x, s, ""));
        } else if l.starts_with("- `")
            && let (Some(c), Some(s)) = (code(l), source(l))
        {
            e.push(entree(format!("BH-{}", ligne_de(&s)), c, s, ""));
        }
    }
    e
}

fn dettes(t: &str) -> Vec<Entree> {
    t.lines()
        .filter(|l| l.starts_with("| DG-") || l.starts_with("| DL-"))
        .filter_map(|l| {
            let c: Vec<&str> = l.split(" | ").collect();
            let id = c[0].trim_start_matches("| ").to_owned();
            Some(entree(id, &format!("[{}] {}", c[1], c[2]), source(l)?, ""))
        })
        .collect()
}

fn preuves(t: &str) -> Vec<Entree> {
    sections(t)
        .flat_map(|(titre, l)| -> Vec<Entree> {
            if !l.starts_with("- `") {
                return Vec::new();
            }
            if titre.starts_with("Explorateurs") {
                let (Some(c), Some(s)) = (code(l), source(l)) else {
                    return Vec::new();
                };
                return vec![entree(format!("EXP-{c}"), c, s, c)];
            }
            let dossier = titre.split(" · ").next().unwrap_or("");
            l.split('`')
                .skip(1)
                .step_by(2)
                .map(|f| entree(format!("TST-{dossier}/{f}"), f, format!("{dossier}/{f}"), ""))
                .collect()
        })
        .collect()
}

fn arguments(t: &str) -> Vec<Entree> {
    let (mut outil, mut lien) = ("", String::new());
    let mut e = Vec::new();
    for l in t.lines() {
        if l.starts_with("## `") {
            outil = code(l).unwrap_or("");
            lien = source(l).unwrap_or_default();
        } else if l.starts_with("- `")
            && let Some(c) = code(l)
        {
            e.push(entree(
                format!("ARG-{outil}.{c}"),
                l[2..].replace('`', "").as_str(),
                lien.clone(),
                "",
            ));
        }
    }
    e
}

fn epreuves(t: &str) -> Vec<Entree> {
    t.lines()
        .filter(|l| l.starts_with("| [SC-"))
        .filter_map(|l| {
            let c: Vec<&str> = l.split(" | ").collect();
            Some(entree(
                format!("EPR-{}", &l[6..9]),
                c.get(1)?,
                source(l)?,
                code(l)?,
            ))
        })
        .collect()
}

fn ressources(t: &str) -> Vec<Entree> {
    t.lines()
        .filter(|l| l.starts_with("| ["))
        .filter_map(|l| {
            let nom = &l[3..l.find(']')?];
            let but = l.trim_end_matches(" |").rsplit(" | ").next()?;
            Some(entree(format!("RES-{nom}"), but, format!("assets/{nom}"), ""))
        })
        .collect()
}
