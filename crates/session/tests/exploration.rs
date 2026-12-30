//! Exploration exhaustive bornée du code réel : toutes les suites de cinq gestes parmi neuf (59 049 suites).
//!
//! Limites : une machine, deux auteurs, instants multiples de 0,1 s. Une suite plus longue ou d'autres familles
//! ne sont pas couvertes. `KERR_PROFONDEUR` la raccourcit, pour les campagnes de mutation seulement.
//! À relancer dès que `crates/session` change.

mod commun;
use commun::*;
use kerr_mesures::temps::Duree;
use kerr_mesures::unite::Unite;
use kerr_session::*;

const GESTES: usize = 9;

#[derive(Default)]
struct Couverture {
    suites: usize,
    acceptes: usize,
    refus: std::collections::BTreeSet<String>,
}

fn geste(s: &mut Session, g: usize, numero: u64, c: &mut Couverture) {
    let consigne = |x| consigne("essai:m", x, Unite::Metre);
    let dans = |s: &Session, t| s.instant() + Duree::depuis_secondes(t).unwrap();
    let (avant, instant) = (s.releve_complet(), s.instant());
    let o = match g {
        0 => {
            s.avancer(Duree::fraction(1, 5).unwrap());
            assert!(s.instant() >= instant, "le temps accepté recule");
            assert!(!s.en_pause() || s.instant() - instant <= Duree::fraction(1, 5).unwrap());
            return;
        }
        1 => ordre(s, Canal::Joueur, numero, vec![pause(!s.en_pause())]),
        2 => ordre(s, Canal::Joueur, numero, vec![couper()]),
        3 => a(ordre(s, Canal::Tars, numero, vec![consigne(5.0)]), dans(s, 0.1)),
        4 => a(
            ordre(s, Canal::Tars, numero, vec![pause(true), consigne(7.0)]),
            dans(s, 0.3),
        ),
        5 => ordre(s, Canal::Joueur, numero, vec![changer_date(date(2040, 1, 1))]),
        6 => ordre(s, Canal::Joueur, numero, vec![regime(4.0), secours("essai:m")]),
        7 => ordre(s, Canal::Tars, numero, vec![consigne(1.0), regime(99.0)]),
        _ => {
            // Répéter l'ordre précédent, quel qu'il soit : aucun effet nouveau.
            let connu = numero.checked_sub(1).and_then(|n| {
                [Canal::Joueur, Canal::Tars]
                    .into_iter()
                    .map(|c| IdOrdre {
                        auteur: auteur(c),
                        numero: n,
                    })
                    .find(|id| s.sort(id).is_some())
            });
            if let Some(id) = connu {
                let mut o = ordre(s, id.auteur.canal, id.numero, vec![couper()]);
                o.attendu = Attendu::default();
                s.soumettre(o);
                assert_eq!(
                    avant.premier_ecart(&s.releve_complet()),
                    None,
                    "un numéro réutilisé a agi"
                );
            }
            return;
        }
    };
    let autorite = s.generation_autorite();
    let issue = s.soumettre(o.clone());
    match &issue {
        Issue::Refuse(r) => {
            c.refus.insert(format!("{r:?}"));
            assert_eq!(
                avant.premier_ecart(&s.releve_complet()),
                None,
                "un refus a modifié l'état : {r:?}"
            );
        }
        _ => c.acceptes += 1,
    }
    if g == 2 {
        // La coupure aboutit toujours, dans tous les états atteints.
        assert!(matches!(issue, Issue::Accepte { .. }));
        assert_eq!(s.ordres_en_attente(), 0);
        assert!(s.generation_autorite() > autorite);
    }
    assert_eq!(s.instant(), instant, "un ordre a fait avancer le temps");
    let apres = s.releve_complet();
    assert_eq!(s.soumettre(o), issue, "répéter un ordre change sa réponse");
    assert_eq!(apres.premier_ecart(&s.releve_complet()), None);
}

#[test]
fn toutes_les_suites_courtes() {
    let profondeur: usize = std::env::var("KERR_PROFONDEUR").map_or(5, |p| p.parse().unwrap());
    // Une tâche par premier geste : même travail, réparti sur les cœurs.
    let taches: Vec<_> = (0..GESTES)
        .map(|premier| {
            std::thread::spawn(move || {
                let mut c = Couverture::default();
                for reste in 0..GESTES.pow(profondeur as u32 - 1) {
                    let mut suite = reste * GESTES + premier;
                    let mut s = session(1);
                    s.inscrire(nom("essai:m"), Box::new(Machine::new(false))).unwrap();
                    let depart = s.copier(IdSession(2));
                    let debut = s.journal().suivant();
                    for n in 0..profondeur {
                        geste(&mut s, suite % GESTES, n as u64, &mut c);
                        suite /= GESTES;
                    }
                    // Chaque suite se rejoue au bit près.
                    let mut r = depart;
                    r.rejouer(s.journal().depuis(debut).unwrap(), s.instant())
                        .unwrap();
                    assert_eq!(
                        r.empreinte(),
                        s.empreinte(),
                        "relecture divergente, suite {reste}/{premier}"
                    );
                    c.suites += 1;
                }
                c
            })
        })
        .collect();
    let mut total = Couverture::default();
    for t in taches {
        let c = t.join().unwrap();
        total.suites += c.suites;
        total.acceptes += c.acceptes;
        total.refus.extend(c.refus);
    }
    assert_eq!(total.suites, GESTES.pow(profondeur as u32));
    // Au moins deux ordres acceptés par suite en moyenne : l'exploration ne tourne pas à vide.
    assert!(total.acceptes > total.suites * profondeur * 2 / 5);
    // L'exploration atteint réellement les trois refus attendus.
    let attendus = ["ordres_differes", "treuil_absent", "HorsBornes"];
    for a in attendus {
        assert!(
            total.refus.iter().any(|r| r.contains(a)),
            "{a} jamais atteint : {:?}",
            total.refus
        );
    }
}
