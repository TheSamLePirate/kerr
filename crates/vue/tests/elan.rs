//! Déplacement tenu : la même loi du sol à la Lune, sans dépendre de la cadence, sans traverser le sol ni secouer l'image.

use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{acos, cos, sin};
use kerr_mesures::temps::{DateUtc, Duree, Instant, Tai};
use kerr_monde::ephemeride::{Corps, Ephemeride};
use kerr_monde::figure::{Figure, WGS84};
use kerr_monde::orientation::Rotation;
use kerr_monde::systeme::{Astre, Systeme};
use kerr_vue::elan::Elan;
use kerr_vue::pilote::{DEBOUT, Pilote};
use kerr_vue::point::{Camera, LATITUDE_MAX, Point};

const FICHIER: &[u8] = include_bytes!("../../../contenu/ephemerides/de440-1972-2149.keph");

fn nom(t: &str) -> Nom {
    Nom::new(t).unwrap()
}
fn systeme() -> Systeme {
    let sphere = |r| Figure::new(Metres(r), 0.0).unwrap();
    let astre = |n: &str, corps, figure, rotation| Astre {
        nom: nom(n),
        corps,
        figure,
        rotation,
        altitude_min: 10_000.0,
    };
    let astres = vec![
        astre("k:terre", Corps::TERRE, WGS84, Rotation::Terre),
        astre("k:lune", Corps::LUNE, sphere(1.7374e6), Rotation::Lune),
        astre("k:soleil", Corps::SOLEIL, sphere(6.957e8), Rotation::Soleil),
    ];
    Systeme::new(Ephemeride::lire(FICHIER).unwrap(), astres).unwrap()
}
fn date() -> Instant<Tai> {
    DateUtc::new(2026, 12, 30, 21, 0, 0)
        .unwrap()
        .vers_tai()
        .unwrap()
        .0
}
fn point(ancre: &str, cible: &str) -> Point {
    Point {
        ancre: nom(ancre),
        cible: nom(cible),
        solidaire: false,
        longitude: Radians(0.4),
        latitude: Radians(0.2),
        distance: Metres(2.0e7),
        champ: Radians(0.8),
        ecart: (Radians(0.0), Radians(0.0)),
        cap: Radians(0.0),
        correction: 0.0,
    }
}

/// Une caméra conduite image par image au-dessus d'un relief, comme dans la fenêtre.
struct Essai<'a> {
    s: &'a Systeme,
    t: Instant<Tai>,
    p: Pilote,
    /// Hauteur du relief [m] au lieu de longitude et de latitude données.
    relief: &'a dyn Fn(f64, f64) -> f64,
    camera: Option<Camera>,
}

impl<'a> Essai<'a> {
    fn new(s: &'a Systeme, depart: Point, relief: &'a dyn Fn(f64, f64) -> f64) -> Self {
        let mut e = Self {
            s,
            t: date(),
            p: Pilote::rouvrir(
                s,
                depart.clone(),
                Some(rayon(s, &depart.ancre) + relief(depart.longitude.0, depart.latitude.0)),
            ),
            relief,
            camera: None,
        };
        e.image(0.0);
        e
    }
    /// Une image de `dt` secondes. Rend la hauteur au-dessus du relief.
    fn image(&mut self, dt: f64) -> f64 {
        let c = self
            .p
            .camera(self.s, self.t, Duree::flicks((dt * 705_600_000.0) as i128))
            .unwrap();
        self.camera = Some(c);
        let m = self.p.montre();
        let h = m.distance.0 - rayon(self.s, &m.ancre) - (self.relief)(m.longitude.0, m.latitude.0);
        self.p.survoler(self.s, h);
        h
    }
    fn tenir(&mut self, e: Elan, secondes: f64, cadence: f64, mut voir: impl FnMut(&Self, f64)) {
        self.p.tenir(e);
        for _ in 0..(secondes * cadence).round() as u32 {
            let h = self.image(1.0 / cadence);
            voir(self, h);
        }
    }
    fn point(&self) -> Point {
        self.p.destination().clone()
    }
}

fn rayon(s: &Systeme, n: &Nom) -> f64 {
    s.astres()[s.rang(n).unwrap()].figure.demi_grand_axe().0
}
fn plat(_: f64, _: f64) -> f64 {
    0.0
}
const fn vers(avant: f64, droite: f64, haut: f64, vite: bool) -> Elan {
    Elan {
        deplacement: [avant, droite, haut],
        rotation: [0.0; 2],
        vite,
    }
}
const AVANT: Elan = vers(1.0, 0.0, 0.0, false);
const RIEN: Elan = vers(0.0, 0.0, 0.0, false);

/// À `hauteur` au-dessus de la Terre, le regard levé de `leve` depuis la verticale du sol.
fn depart(hauteur: f64, leve: f64) -> Point {
    let mut p = point("k:terre", "k:terre");
    p.distance = Metres(WGS84.demi_grand_axe().0 + hauteur);
    p.ecart.1 = Radians(leve);
    p.cap = Radians(0.6);
    p
}
/// Chemin au sol entre deux vues [m].
fn chemin(a: &Point, b: &Point) -> f64 {
    let d = |p: &Point| kerr_vue::point::direction(p.longitude, p.latitude);
    // La corde : l'arc cosinus perdrait les mètres.
    (d(a) - d(b)).norme() * WGS84.demi_grand_axe().0
}
/// Plus grand angle entre les axes de deux caméras.
fn ecart(a: &Camera, b: &Camera) -> f64 {
    (0..3)
        .map(|i| (a.axes.0[i] - b.axes.0[i]).norme())
        .fold(0.0, f64::max)
}

const HORIZON: f64 = std::f64::consts::FRAC_PI_2;

#[test]
fn debout_on_marche_et_maj_fait_courir() {
    let s = systeme();
    for (vite, allure) in [(false, 1.45), (true, 5.8)] {
        // Regarder un sommet ne fait pas décoller. Regarder ses pieds n'arrête pas.
        for leve in [HORIZON, HORIZON + 0.7, HORIZON - 0.9] {
            let mut e = Essai::new(&s, depart(DEBOUT, leve), &plat);
            e.tenir(vers(1.0, 0.0, 0.0, vite), 1.0, 60.0, |_, _| {});
            let avant = e.point();
            e.tenir(vers(1.0, 0.0, 0.0, vite), 10.0, 60.0, |_, h| {
                assert!((h - DEBOUT).abs() < 1e-3, "à {h} m du sol");
            });
            let v = chemin(&avant, &e.point()) / 10.0;
            assert!((v / allure - 1.0).abs() < 0.01, "{v} m/s, regard {leve}");
        }
    }
    // Monter décolle, avancer vers le bas ramène au sol.
    let mut e = Essai::new(&s, depart(DEBOUT, 0.3), &plat);
    e.tenir(vers(0.0, 0.0, 1.0, true), 4.0, 60.0, |_, _| {});
    let h = e.image(0.0);
    assert!(h > 1_000.0, "resté à {h} m");
    e.tenir(vers(1.0, 0.0, 0.0, true), 12.0, 60.0, |_, h| {
        assert!(h > DEBOUT - 1e-6)
    });
    let h = e.image(0.0);
    assert!(h < 2.0, "arrêté à {h} m");
}

#[test]
fn le_chemin_ne_depend_pas_de_la_cadence() {
    let s = systeme();
    for (hauteur, leve) in [(3.0e7, 0.2), (3.0e5, 1.0), (400.0, HORIZON), (DEBOUT, HORIZON)] {
        for elan in [AVANT, vers(1.0, 1.0, 0.0, true), vers(0.0, -1.0, 0.5, false)] {
            let fin = |cadence: f64| {
                let mut e = Essai::new(&s, depart(hauteur, leve), &plat);
                e.tenir(elan, 2.0, cadence, |_, _| {});
                e.tenir(RIEN, 2.0, cadence, |_, _| {});
                e.point()
            };
            let (a, b) = (fin(24.0), fin(120.0));
            let h = |p: &Point| p.distance.0 - WGS84.demi_grand_axe().0;
            let fait = chemin(&a, &depart(hauteur, leve)) + (h(&a) - hauteur).abs();
            let ecart = chemin(&a, &b) + (h(&a) - h(&b)).abs();
            assert!(
                fait > hauteur * 0.2 && ecart < 0.01 * fait,
                "{hauteur} m : {ecart} m sur {fait}"
            );
        }
    }
}

#[test]
fn relache_l_image_s_arrete_vite_et_pour_de_bon() {
    let s = systeme();
    let mut e = Essai::new(&s, depart(5_000.0, HORIZON), &plat);
    e.tenir(vers(1.0, 0.0, 0.0, true), 2.0, 60.0, |_, _| {});
    let lache = e.point();
    e.tenir(RIEN, 1.5, 60.0, |_, _| {});
    let arret = e.point();
    // Le reste d'élan : moins d'un cinquième de seconde de route.
    let reste = chemin(&lache, &arret);
    assert!(reste > 0.0 && reste < 0.2 * 2.0 * 5_001.2, "{reste} m");
    e.tenir(RIEN, 1.0, 60.0, |_, _| {});
    assert_eq!(e.point(), arret);
}

/// Une chaîne de montagnes de 4 000 m, aux pentes de Mont-Blanc.
fn montagnes(longitude: f64, latitude: f64) -> f64 {
    let x = sin(longitude * 1100.0) * cos(latitude * 900.0);
    4_000.0 * x * x + 30.0 * sin(longitude * 2.0e5)
}

#[test]
fn foncer_sur_une_montagne_passe_par_dessus() {
    let s = systeme();
    let mut d = depart(300.0, HORIZON);
    d.longitude = Radians(0.4);
    d.distance.0 += montagnes(0.4, 0.2);
    for vite in [false, true] {
        let mut e = Essai::new(&s, d.clone(), &montagnes);
        let (mut bas, mut avant, mut pire) = (f64::INFINITY, None::<(f64, f64)>, 0.0_f64);
        e.tenir(vers(1.0, 0.0, 0.0, vite), 60.0, 60.0, |e, h| {
            bas = bas.min(h);
            // La montée reste souple : jamais plus vite que la pente prise de face.
            let r = e.p.montre().distance.0;
            if let Some((avant, _)) = avant {
                pire = pire.max((r - avant).abs());
            }
            avant = Some((r, h));
        });
        assert!(bas > 20.0, "passée à {bas} m du sol");
        assert!(pire < 60.0, "secousse de {pire} m en une image");
        // Le relief ne la cloue pas : elle garde au moins l'allure de la moitié de sa hauteur.
        let fait = chemin(&d, &e.point());
        assert!(
            fait > 60.0 * 75.0 * if vite { 4.0 } else { 1.0 },
            "{fait} m seulement"
        );
    }
}

#[test]
fn a_pied_on_suit_le_terrain_dans_les_deux_sens() {
    let s = systeme();
    // Des buttes de 20 m tous les 300 m.
    let buttes = |lon: f64, lat: f64| 10.0 * sin((lon + lat) * 1.3e5);
    let mut d = depart(DEBOUT, HORIZON);
    d.distance.0 += buttes(d.longitude.0, d.latitude.0);
    let mut e = Essai::new(&s, d, &buttes);
    let mut extremes = (f64::INFINITY, 0.0_f64);
    e.tenir(vers(1.0, 0.0, 0.0, true), 120.0, 60.0, |_, h| {
        extremes = (extremes.0.min(h), extremes.1.max(h));
    });
    assert!(
        extremes.0 > 1.4 && extremes.1 < 2.6,
        "entre {extremes:?} m du sol"
    );
}

#[test]
fn passer_au_dessus_du_pole_ne_retourne_pas_l_image() {
    let s = systeme();
    for (hauteur, leve) in [(3.0e6, 0.0), (8.0e5, 1.2), (3.0e7, 0.3)] {
        let mut d = depart(hauteur, leve);
        (d.latitude, d.cap) = (Radians(1.3), Radians(0.02));
        let mut e = Essai::new(&s, d, &plat);
        let mut avant = e.camera.unwrap();
        let mut haute = 0.0_f64;
        // Vers le haut de l'image : droit sur le pôle.
        e.tenir(vers(0.0, 0.0, 1.0, false), 6.0, 60.0, |e, _| {
            let c = e.camera.unwrap();
            assert!(ecart(&avant, &c) < 0.03, "saut de {} rad", ecart(&avant, &c));
            haute = haute.max(e.p.montre().latitude.0);
            avant = c;
        });
        assert!(haute > 1.5 && haute <= LATITUDE_MAX, "pôle manqué : {haute}");
    }
}

/// De côté, on tourne autour du corps : il reste à sa place dans l'image, à la même distance.
#[test]
fn de_cote_on_tourne_autour_du_corps() {
    let s = systeme();
    let d = depart(2.0e7, 0.1);
    let mut e = Essai::new(&s, d.clone(), &plat);
    e.tenir(vers(0.0, 1.0, 0.0, false), 3.0, 60.0, |_, _| {});
    let p = e.point();
    assert!((p.distance.0 / d.distance.0 - 1.0).abs() < 1e-9);
    assert!((p.ecart.1.0 - 0.1).abs() < 1e-9 && p.ecart.0.0.abs() < 1e-9);
    assert!(chemin(&d, &p) > 1.0e6);
}

/// Tenir Z en regardant la Lune y mène en ligne droite. L'image ne saute pas quand la caméra change de corps.
#[test]
fn de_la_terre_a_la_lune_sans_lacher_la_touche() {
    let s = systeme();
    let t = date();
    let tdb = t.vers_tt().vers_tdb();
    let centre = |c: Corps| s.ephemeride().etat(c, tdb).unwrap().position;
    // D'abord une vue tournée vers la Lune, puis la même vue sans suivi, le haut de l'image dans tous les sens.
    let mut droites = 0;
    for tour in 0..8 {
        let mut d = depart(6.0e6, 0.0);
        d.solidaire = tour % 2 == 0;
        // Du côté de la Terre d'où l'on voit la Lune.
        let vers_lune = (centre(Corps::LUNE) - centre(Corps::TERRE)).v;
        let (lune, _) = kerr_vue::point::angles(d.repere(&s, t).unwrap().appliquer(vers_lune));
        (d.longitude, d.latitude) = (
            Radians(lune.0 + f64::from(tour) * 0.4 - 1.4),
            Radians(0.3 * f64::from(tour % 3) - 0.3),
        );
        // Le regard cherche la Lune par petits pas.
        let vise = |p: &Point| {
            let c = p.camera(&s, t).unwrap();
            let v = (centre(Corps::LUNE) - c.position).v.unitaire().unwrap();
            acos((-c.axes.0[2]).scalaire(v).clamp(-1.0, 1.0))
        };
        let mut pas = 0.5;
        while pas > 1e-7 {
            let ici = vise(&d);
            let mieux = [(pas, 0.0), (-pas, 0.0), (0.0, pas), (0.0, -pas)]
                .map(|(a, b)| {
                    let mut e = d.clone();
                    e.cap.0 += a;
                    e.ecart.1.0 = (e.ecart.1.0 + b).clamp(-3.1, 3.1);
                    e
                })
                .into_iter()
                .min_by(|a, b| vise(a).total_cmp(&vise(b)))
                .unwrap();
            if vise(&mieux) < ici {
                d = mieux;
            } else {
                pas *= 0.5;
            }
        }
        assert!(vise(&d) < 1e-5, "Lune non visée : {}", vise(&d));
        let mut e = Essai::new(&s, d, &plat);
        let depuis = e.camera.unwrap();
        let mut avant = depuis;
        let mut frole = false;
        e.tenir(vers(1.0, 0.0, 0.0, true), 14.0, 60.0, |e, _| {
            let c = e.camera.unwrap();
            assert!(
                ecart(&avant, &c) < 0.05,
                "tour {tour} : saut de {} rad",
                ecart(&avant, &c)
            );
            let lune = (c.position - centre(Corps::LUNE)).v.norme();
            assert!(lune > 1.7374e6 && (c.position - centre(Corps::TERRE)).v.norme() > 6.37e6);
            // Loin des deux corps, le regard ne tourne pas. Frôler la Terre le redresse, à dessein.
            let terre = (c.position - centre(Corps::TERRE)).v.norme();
            frole |= terre < 8.0e6;
            if lune > 1.0e7 && !frole {
                droites += 1;
                assert!(
                    ecart(&depuis, &c) < 1e-9,
                    "tour {tour} : dévié de {}",
                    ecart(&depuis, &c)
                );
            }
            avant = c;
        });
        let p = e.point();
        assert_eq!(p.ancre, nom("k:lune"), "tour {tour}");
        assert_eq!(p.cible, p.ancre);
        assert!(
            p.distance.0 - 1.7374e6 < 30_000.0,
            "tour {tour} : encore à {} m",
            p.distance.0 - 1.7374e6
        );
    }
    assert!(droites > 1_000, "{droites} images en ligne droite");
}

/// Suivre un corps du regard en avançant vers lui y mène aussi.
#[test]
fn avancer_vers_un_corps_suivi_du_regard() {
    let s = systeme();
    let mut d = point("k:terre", "k:lune");
    // Du côté de la Terre d'où l'on voit la Lune.
    let tdb = date().vers_tt().vers_tdb();
    let centre = |c: Corps| s.ephemeride().etat(c, tdb).unwrap().position;
    let vers_lune = (centre(Corps::LUNE) - centre(Corps::TERRE)).v;
    let repere = d.repere(&s, date()).unwrap();
    let (lon, _) = kerr_vue::point::angles(repere.appliquer(vers_lune));
    d.longitude = Radians(lon.0 + 0.9);
    let mut e = Essai::new(&s, d, &plat);
    let mut avant = e.camera.unwrap();
    e.tenir(vers(1.0, 0.0, 0.0, true), 16.0, 60.0, |e, _| {
        let c = e.camera.unwrap();
        assert!(ecart(&avant, &c) < 0.05, "saut de {} rad", ecart(&avant, &c));
        avant = c;
    });
    assert_eq!(e.point().ancre, nom("k:lune"));
}

/// Chaque orientation se retrouve depuis les axes de l'image, la tête en bas comprise.
#[test]
fn changer_de_corps_garde_l_image() {
    let s = systeme();
    let t = date();
    for i in 0..400 {
        let x = f64::from(i);
        let mut d = depart(1.0e8, 3.1 * sin(x * 1.7));
        (d.longitude, d.latitude) = (Radians(3.0 * cos(x)), Radians(1.5 * sin(x * 0.7)));
        (d.cap, d.ecart.0) = (Radians(3.1 * cos(x * 2.3)), Radians(1.5 * sin(x * 3.1)));
        let avant = d.camera(&s, t).unwrap();
        // Un pas de côté infime passe par les axes et en revient.
        let mut p = Pilote::new(&s, d);
        p.tenir(vers(0.0, 1e-9, 0.0, false));
        let apres = p.camera(&s, t, Duree::fraction(1, 60).unwrap()).unwrap();
        assert!(
            ecart(&avant, &apres) < 1e-7,
            "vue {i} : {}",
            ecart(&avant, &apres)
        );
    }
}

/// Tourner la tête d'une touche : le même angle à toute cadence, l'horizon droit près du sol.
#[test]
fn les_fleches_tournent_le_regard() {
    let s = systeme();
    let fin = |cadence: f64| {
        let mut e = Essai::new(&s, depart(DEBOUT, HORIZON), &plat);
        let droite = Elan {
            rotation: [1.0, 0.0],
            ..RIEN
        };
        e.tenir(droite, 2.0, cadence, |_, _| {});
        e.tenir(RIEN, 1.0, cadence, |_, _| {});
        e.point()
    };
    let (a, b) = (fin(30.0), fin(144.0));
    let champ = a.champ.0;
    assert!(
        (a.cap.0 - 0.6 - 2.0 * 0.8 * champ).abs() < 1e-3,
        "{}",
        a.cap.0 - 0.6
    );
    assert!((a.cap.0 - b.cap.0).abs() < 1e-3 && a.ecart.0.0 == 0.0);
    assert_eq!(
        (a.longitude, a.distance),
        (
            depart(DEBOUT, HORIZON).longitude,
            depart(DEBOUT, HORIZON).distance
        )
    );
}
