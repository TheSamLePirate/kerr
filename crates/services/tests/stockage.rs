//! Coupures simulées à chaque opération, avec tout ce qu'un disque peut avoir gardé ou perdu.

use std::collections::BTreeMap;
use std::io;

use kerr_services::stockage::*;

#[derive(Clone, Default)]
struct Fichier {
    memoire: Vec<u8>,
    /// Contenu garanti par la dernière synchronisation.
    durable: Option<Vec<u8>>,
}

/// Disque dont les écritures et les noms non synchronisés peuvent disparaître.
#[derive(Clone, Default)]
struct DisqueFragile {
    fichiers: Vec<Fichier>,
    noms: BTreeMap<String, usize>,
    /// Noms durables, puis chaque changement encore en attente, dans l'ordre.
    noms_durables: BTreeMap<String, usize>,
    en_attente: Vec<BTreeMap<String, usize>>,
    /// Opérations restantes avant la coupure.
    reste: Option<usize>,
    plein: bool,
    /// Témoin fautif : ce disque prétend synchroniser et ne fait rien.
    menteur: bool,
}

fn coupure() -> io::Error {
    io::Error::other("coupure")
}

impl DisqueFragile {
    fn compter(&mut self) -> io::Result<()> {
        match &mut self.reste {
            Some(0) => Err(coupure()),
            Some(n) => {
                *n -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
    fn id(&self, nom: &str) -> io::Result<usize> {
        self.noms.get(nom).copied().ok_or(io::ErrorKind::NotFound.into())
    }
    /// Tous les états possibles après redémarrage : n'importe quel préfixe des renommages en attente, et chaque
    /// fichier non synchronisé vide, coupé à moitié ou entier.
    fn apres_coupure(&self) -> Vec<DisqueFragile> {
        let mut noms = vec![self.noms_durables.clone()];
        noms.extend(self.en_attente.iter().cloned());
        let contenus = |f: &Fichier| {
            let mut v = vec![f.durable.clone().unwrap_or_default()];
            if f.durable.as_ref() != Some(&f.memoire) {
                v.extend([f.memoire[..f.memoire.len() / 2].to_vec(), f.memoire.clone()]);
            }
            v
        };
        let mut etats: Vec<Vec<Fichier>> = vec![vec![]];
        for f in &self.fichiers {
            etats = etats
                .iter()
                .flat_map(|debut| {
                    contenus(f).into_iter().map(|m| {
                        let mut e = debut.clone();
                        e.push(Fichier {
                            durable: Some(m.clone()),
                            memoire: m,
                        });
                        e
                    })
                })
                .collect();
        }
        noms.iter()
            .flat_map(|n| {
                etats.iter().map(|f| DisqueFragile {
                    fichiers: f.clone(),
                    noms: n.clone(),
                    noms_durables: n.clone(),
                    ..Default::default()
                })
            })
            .collect()
    }
}

impl Disque for DisqueFragile {
    fn lire(&self, nom: &str) -> io::Result<Vec<u8>> {
        Ok(self.fichiers[self.id(nom)?].memoire.clone())
    }
    fn ecrire(&mut self, nom: &str, octets: &[u8]) -> io::Result<()> {
        self.compter()?;
        self.fichiers.push(Fichier {
            memoire: octets.to_vec(),
            durable: None,
        });
        self.noms.insert(nom.into(), self.fichiers.len() - 1);
        self.en_attente.push(self.noms.clone());
        if self.plein {
            self.fichiers
                .last_mut()
                .unwrap()
                .memoire
                .truncate(octets.len() / 3);
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }
    fn synchroniser(&mut self, nom: &str) -> io::Result<()> {
        self.compter()?;
        let i = self.id(nom)?;
        if !self.menteur {
            self.fichiers[i].durable = Some(self.fichiers[i].memoire.clone());
        }
        Ok(())
    }
    fn renommer(&mut self, de: &str, vers: &str) -> io::Result<()> {
        self.compter()?;
        let i = self.id(de)?;
        self.noms.remove(de);
        self.noms.insert(vers.into(), i);
        self.en_attente.push(self.noms.clone());
        Ok(())
    }
    fn synchroniser_dossier(&mut self) -> io::Result<()> {
        self.compter()?;
        if !self.menteur {
            self.noms_durables = self.noms.clone();
            self.en_attente.clear();
        }
        Ok(())
    }
    fn supprimer(&mut self, nom: &str) -> io::Result<()> {
        self.compter()?;
        self.id(nom)?;
        self.noms.remove(nom);
        self.en_attente.push(self.noms.clone());
        Ok(())
    }
}

/// Un contenu valide porte sa longueur : une troncature se voit.
fn version(n: u8) -> Vec<u8> {
    let mut v = vec![40, n];
    v.resize(40, n);
    v
}
fn lire(o: &[u8]) -> Option<u8> {
    (o.len() == 40 && o[0] == 40 && o[1..].iter().all(|x| *x == o[1])).then(|| o[1])
}
fn valide(o: &[u8]) -> bool {
    lire(o).is_some()
}
fn ecrire(d: &mut DisqueFragile, n: u8) -> io::Result<()> {
    publier(d, "partie", "a", &version(n), valide)
}

/// Coupe la publication de la version `nouvelle` à chaque opération, et rend les états illisibles ou inattendus.
fn etats_fautifs(depart: &DisqueFragile, admis: &[u8]) -> (usize, usize) {
    let (mut vus, mut fautifs) = (0, 0);
    for n in 0..20 {
        let mut d = depart.clone();
        d.reste = Some(n);
        let fini = ecrire(&mut d, 9).is_ok();
        for apres in d.apres_coupure() {
            vus += 1;
            let lu = relire(&apres, "partie", lire).map(|r| r.0);
            let attendu = if fini {
                lu == Some(9)
            } else {
                lu.is_some_and(|v| admis.contains(&v))
            };
            fautifs += usize::from(!attendu);
        }
        if fini {
            return (vus, fautifs);
        }
    }
    panic!("publication sans fin");
}

#[test]
fn une_coupure_laisse_toujours_une_version_lisible() {
    let mut d = DisqueFragile::default();
    ecrire(&mut d, 1).unwrap();
    let (vus, fautifs) = etats_fautifs(&d, &[1, 9]);
    assert!(vus > 15, "{vus}");
    assert_eq!(fautifs, 0);
    ecrire(&mut d, 2).unwrap();
    assert_eq!(etats_fautifs(&d, &[2, 9]).1, 0);
    assert_eq!(relire(&d, "partie", lire), Some((2, Source::Courante)));
}

/// Témoin fautif : sur un disque qui ne synchronise pas, la même exploration trouve des pertes.
#[test]
fn l_exploration_voit_un_disque_menteur() {
    let mut d = DisqueFragile::default();
    ecrire(&mut d, 1).unwrap();
    d.menteur = true;
    assert!(etats_fautifs(&d, &[1, 9]).1 > 0);
}

/// La version courante est abîmée, la précédente est bonne : publier ne doit pas écraser la bonne avec l'abîmée.
#[test]
fn une_version_abimee_ne_chasse_pas_la_bonne() {
    let mut d = DisqueFragile::default();
    ecrire(&mut d, 1).unwrap();
    ecrire(&mut d, 2).unwrap();
    let i = d.noms["partie"];
    d.fichiers[i].memoire[5] = 77;
    d.fichiers[i].durable = Some(d.fichiers[i].memoire.clone());
    assert_eq!(relire(&d, "partie", lire), Some((1, Source::Precedente)));
    assert_eq!(etats_fautifs(&d, &[1, 9]).1, 0);
}

/// Deux parties dans le même dossier : chacune garde sa propre version précédente.
#[test]
fn deux_fichiers_ne_partagent_pas_leur_precedent() {
    let mut d = DisqueFragile::default();
    for (nom, n) in [("une", 1), ("une", 2), ("autre", 5), ("autre", 6)] {
        publier(&mut d, nom, "a", &version(n), valide).unwrap();
    }
    for (nom, n) in [("une", 1), ("autre", 5)] {
        d.noms.remove(nom);
        assert_eq!(relire(&d, nom, lire), Some((n, Source::Precedente)), "{nom}");
    }
}

#[test]
fn disque_plein_et_fichier_absent() {
    let mut d = DisqueFragile::default();
    assert_eq!(relire(&d, "partie", lire), None);
    ecrire(&mut d, 1).unwrap();
    d.plein = true;
    assert_eq!(ecrire(&mut d, 2).unwrap_err().kind(), io::ErrorKind::StorageFull);
    assert_eq!(relire(&d, "partie", lire), Some((1, Source::Courante)));
    // Le fichier partiel est retiré.
    assert_eq!(d.noms.keys().collect::<Vec<_>>(), ["partie"]);
}
