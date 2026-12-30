//! Le moteur jugé sur des quantités de lumière, en cd/m² et en lux, pas sur une ressemblance.
//!
//! Même code sur Metal et sur Direct3D 12. Les cartes sont réduites pour que le rendu logiciel suive.
#![cfg(any(target_os = "macos", windows))]

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kerr_contenu::scene::{Apparence, Scene};
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::tan;
use kerr_mesures::repere::Vec3;
use kerr_mesures::temps::{DateUtc, Instant, Tai};
use kerr_monde::systeme::Systeme;
use kerr_rendu::cartes::{Finesse, Pret, taches};
use kerr_rendu::moteur::{Demande, Moteur, SceneGpu};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};
use kerr_rendu::photometrie;
use kerr_vue::cliche::Cliche;
use kerr_vue::point::Point;

const UA: f64 = 149_597_870_700.0;

struct Banc {
    p: Peripherique,
    moteur: Moteur,
    gpu: SceneGpu,
    scene: Scene,
    systeme: Systeme,
    prets: BTreeMap<String, Arc<Pret>>,
    image: wgpu::Texture,
}

const TAILLE: (u32, u32) = (480, 270);

fn lire(f: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(format!("{}/../../contenu/{f}", env!("CARGO_MANIFEST_DIR")))
}

/// Un seul périphérique et un seul chargement pour tout le fichier.
fn banc() -> MutexGuard<'static, Banc> {
    static BANC: LazyLock<Mutex<Banc>> = LazyLock::new(|| {
        let scene = Scene::ouvrir("terre-lune", &lire).unwrap();
        let systeme = scene.systeme(&lire).unwrap();
        let prets: BTreeMap<_, _> = std::thread::scope(|s| {
            let fils: Vec<_> = taches(&scene)
                .into_iter()
                .map(|t| {
                    s.spawn(move || {
                        (
                            t.fichier.clone(),
                            t.preparer(&lire(&t.fichier).unwrap(), Finesse::Basse),
                        )
                    })
                })
                .collect();
            fils.into_iter()
                .map(|f| f.join().unwrap())
                .map(|(f, p)| (f, Arc::new(p.unwrap())))
                .collect()
        });
        let p = Peripherique::ouvrir(Adaptateur::Materiel)
            .or_else(|_| Peripherique::ouvrir(Adaptateur::Logiciel))
            .unwrap();
        println!("{}", p.fiche());
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let moteur = Moteur::new(&p, format).unwrap();
        let gpu = moteur
            .atelier()
            .charger(&p, &scene, &|f| prets.get(f).cloned())
            .unwrap();
        let image = p.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: TAILLE.0,
                height: TAILLE.1,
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
        Mutex::new(Banc {
            p,
            moteur,
            gpu,
            scene,
            systeme,
            prets,
            image,
        })
    });
    BANC.lock().unwrap_or_else(PoisonError::into_inner)
}

fn date(a: i32, m: u8, j: u8, h: u8, min: u8) -> Instant<Tai> {
    DateUtc::new(a, m, j, h, min, 0).unwrap().vers_tai().unwrap().0
}

fn point(ancre: &str, cible: &str, (longitude, latitude): (f64, f64), distance: f64, champ: f64) -> Point {
    let nom = |n: &str| Nom::new(&format!("kerr:{n}")).unwrap();
    Point {
        ancre: nom(ancre),
        cible: nom(cible),
        solidaire: false,
        longitude: Radians::depuis_degres(longitude),
        latitude: Radians::depuis_degres(latitude),
        distance: Metres(distance),
        champ: Radians::depuis_degres(champ),
        ecart: (Radians(0.0), Radians(0.0)),
        correction: 0.0,
    }
}

impl Banc {
    fn cliche(&self, p: &Point, t: Instant<Tai>) -> Cliche {
        let c = p.camera(&self.systeme, t).unwrap();
        Cliche::prendre(&self.systeme, &c, p.correction, t).unwrap()
    }

    /// Luminances de l'image [cd/m²] et image finale.
    fn rendre(&mut self, cliche: &Cliche) -> (Vec<[f32; 3]>, Vec<u8>) {
        let demande = Demande {
            cliche,
            vers: &self.image.create_view(&wgpu::TextureViewDescriptor::default()),
            taille: TAILLE,
            dt: Duration::ZERO,
            coupe: true,
        };
        self.moteur.dessiner(&self.p, &mut self.gpu, &demande).unwrap();
        let l = self.moteur.luminances(&self.p).unwrap();
        (l, self.p.lire_image(&self.image).unwrap())
    }

    /// Place d'un corps vu par la caméra, vers le Soleil et vers elle, en vecteurs inertiels.
    fn geometrie(&self, c: &Cliche, i: usize) -> (f64, f64, f64) {
        let v = &c.corps[i];
        let s = v.voisins[2];
        let vers = -v.vers;
        let phase =
            kerr_mesures::math::acos((s.scalaire(vers) / (s.norme() * vers.norme())).clamp(-1.0, 1.0));
        (s.norme() / UA, v.rayons.0 / vers.norme(), phase)
    }
}

/// Éclairement que l'image entière envoie à la caméra [lux], par couleur : somme des luminances par angle solide.
fn eclairement(l: &[[f32; 3]], champ: f64) -> [f64; 3] {
    let f = f64::from(TAILLE.1) * 0.5 / tan(champ.to_radians() * 0.5);
    let mut e = [0.0; 3];
    for (i, p) in l.iter().enumerate() {
        let x = (i % TAILLE.0 as usize) as f64 + 0.5 - f64::from(TAILLE.0) * 0.5;
        let y = (i / TAILLE.0 as usize) as f64 + 0.5 - f64::from(TAILLE.1) * 0.5;
        let k = 1.0 + (x * x + y * y) / (f * f);
        for c in 0..3 {
            e[c] += f64::from(p[c]) / (f * f * k.sqrt() * k);
        }
    }
    e
}

#[test]
fn le_soleil_eclaire_comme_annonce() {
    let mut b = banc();
    let t = date(2026, 12, 30, 21, 0);
    let mut p = point("terre", "soleil", (99.0, 0.0), 4.2e7, 2.0);
    // La Terre est derrière : le Soleil seul, à une exposition qui n'écrête pas sa surface.
    p.longitude = Radians::depuis_degres(279.0);
    p.correction = -10.0;
    let c = b.cliche(&p, t);
    let (d, _, _) = (c.corps[2].vers.norme() / UA, 0, 0);
    let e = eclairement(&b.rendre(&c).0, 2.0);
    let attendu = 133_000.0 / (d * d);
    for x in e {
        assert!((x / attendu - 1.0).abs() < 0.01, "{e:?} pour {attendu}");
    }
}

#[test]
fn la_pleine_lune_a_son_albedo() {
    let mut b = banc();
    // Pleine Lune du 24 décembre 2026, vue de 20 000 km côté Terre.
    let t = date(2026, 12, 24, 1, 0);
    let mut p = point("lune", "lune", (0.0, 0.0), 2.0e7, 14.0);
    p.solidaire = true;
    let c = b.cliche(&p, t);
    let (d, taille, phase) = b.geometrie(&c, 1);
    let attendu = photometrie::clair(133_000.0 / (d * d), [0.12; 3], false, phase, taille)[1];
    let mesure = |b: &mut Banc| {
        let e = eclairement(&b.rendre(&c).0, 14.0);
        0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2]
    };
    let sain = mesure(&mut b);
    assert!(
        (sain / attendu - 1.0).abs() < 0.06,
        "{sain} pour {attendu}, phase {}",
        phase.to_degrees()
    );
    // Témoin : une scène dont la Lune est 15 % plus claire se voit.
    let mut autre = b.scene.clone();
    let Apparence::Roche {
        albedo_geometrique, ..
    } = &mut autre.corps[1].apparence
    else {
        panic!()
    };
    *albedo_geometrique *= 1.15;
    let claire = b
        .moteur
        .atelier()
        .charger(&b.p, &autre, &|f| b.prets.get(f).cloned())
        .unwrap();
    let saine = std::mem::replace(&mut b.gpu, claire);
    let faux = mesure(&mut b);
    b.gpu = saine;
    assert!((faux / attendu - 1.0).abs() > 0.06, "{faux} pour {attendu}");
}

/// La Terre pleine renvoie ce qu'on mesure depuis l'espace, à 12 % près par couleur. Un jour donné peut s'en écarter
/// d'autant : la couverture nuageuse change.
#[test]
fn la_terre_a_l_eclat_observe() {
    let mut b = banc();
    let t = date(2026, 12, 30, 21, 0);
    let p = point("terre", "terre", (279.0, -23.0), 6.0e7, 14.0);
    let c = b.cliche(&p, t);
    let (d, taille, phase) = b.geometrie(&c, 0);
    let e = eclairement(&b.rendre(&c).0, 14.0);
    let albedo = e.map(|x| x / (133_000.0 / (d * d) * taille * taille));
    let v = 0.2126 * albedo[0] + 0.7152 * albedo[1] + 0.0722 * albedo[2];
    println!(
        "albédo géométrique {albedo:.3?}, visuel {v:.3}, phase {:.1}°",
        phase.to_degrees()
    );
    for (vu, mesure) in albedo.iter().zip(photometrie::ALBEDO_TERRE) {
        assert!((vu / mesure - 1.0).abs() < 0.12, "{albedo:?}");
    }
}

/// Le flux d'une étoile ne dépend ni du champ, ni de la place de l'étoile entre deux points de l'image.
#[test]
fn les_etoiles_gardent_leur_flux() {
    let mut b = banc();
    let t = date(2026, 12, 30, 21, 0);
    let sirius = {
        let Pret::Etoiles(e) = &**b.prets.get("ciel/etoiles.keto").unwrap() else {
            panic!()
        };
        e[0]
    };
    let attendu = photometrie::eclairement(sirius.magnitude);
    let mut flux = Vec::new();
    for (champ, glisse) in [(1.0, 0.0), (1.0, 0.3), (1.0, 0.7), (4.0, 0.5)] {
        // Loin de tout corps, droit vers Sirius.
        let mut c = b.cliche(&point("terre", "terre", (0.0, 0.0), 1e11, champ), t);
        let d = sirius.a(c.annees);
        let droite = d.vectoriel(Vec3::new(0.0, 0.0, 1.0)).unitaire().unwrap();
        let point_image = champ.to_radians() / f64::from(TAILLE.1);
        let arriere = (-(d + droite * (glisse * point_image))).unitaire().unwrap();
        c.axes.0 = [droite, arriere.vectoriel(droite), arriere];
        c.beta = Vec3::NUL;
        c.corps.clear();
        // Assez sombre pour ne pas écrêter Sirius à la loupe.
        c.correction = -8.0;
        let mut l = b.rendre(&c).0;
        for (i, p) in l.iter_mut().enumerate() {
            let (x, y) = (i % TAILLE.0 as usize, i / TAILLE.0 as usize);
            if x.abs_diff(TAILLE.0 as usize / 2) > 5 || y.abs_diff(TAILLE.1 as usize / 2) > 5 {
                *p = [0.0; 3];
            }
        }
        let e = eclairement(&l, champ);
        let y = 0.2126 * e[0] + 0.7152 * e[1] + 0.0722 * e[2];
        flux.push(y / attendu);
    }
    assert!(flux.iter().all(|f| (f - 1.0).abs() < 0.06), "{flux:?}");
}

/// Éclipse du 12 août 2026 : l'ombre au sol est à sa place, et la Terre voisine reste au soleil.
#[test]
fn ombre_de_l_eclipse() {
    let mut b = banc();
    let regard = |b: &mut Banc, lat: f64, lon: f64, t| {
        let mut p = point("terre", "terre", (lon, lat), 1.2e7, 2.0);
        p.solidaire = true;
        let c = b.cliche(&p, t);
        let l = b.rendre(&c).0;
        let n = l.len() / 2 + TAILLE.0 as usize / 2;
        f64::from(l[n - 2..n + 2].iter().map(|x| x[1]).sum::<f32>()) / 4.0
    };
    let pendant = date(2026, 8, 12, 17, 46);
    let avant = date(2026, 8, 12, 14, 46);
    // Cœur de l'ombre selon la NASA : 65,2° N, 25,2° O.
    let ombre = regard(&mut b, 65.2, -25.2, pendant) / regard(&mut b, 65.2, -25.2, avant);
    let loin = regard(&mut b, 35.0, -60.0, pendant) / regard(&mut b, 35.0, -60.0, avant);
    assert!(ombre < 0.05, "{ombre}");
    assert!(loin > 0.3, "{loin}");
}

/// Éclipse totale de Lune du 31 décembre 2028 : cuivrée, bien plus sombre, mais pas noire.
#[test]
fn lune_eclipsee_rouge() {
    let mut b = banc();
    let milieu = |b: &mut Banc, t| {
        let mut p = point("lune", "lune", (0.0, 0.0), 2.0e7, 14.0);
        p.solidaire = true;
        let c = b.cliche(&p, t);
        eclairement(&b.rendre(&c).0, 14.0)
    };
    let pleine = milieu(&mut b, date(2028, 12, 31, 12, 0));
    let rouge = milieu(&mut b, date(2028, 12, 31, 16, 52));
    assert!(
        rouge[1] < pleine[1] * 1e-3 && rouge[1] > pleine[1] * 1e-8,
        "{rouge:?} {pleine:?}"
    );
    assert!(rouge[0] > 3.0 * rouge[2], "{rouge:?}");
}

/// Où qu'on se place, aucune luminance n'est infinie ni indéfinie, et l'image finale n'est jamais vide de sens.
#[test]
fn aucune_vue_ne_casse_l_image() {
    let mut b = banc();
    // Suite fixe, bien répartie : la même sur toutes les machines.
    let mut x = 0.5f64;
    let mut suivant = |a: f64, b: f64| {
        x = (x + 0.754_877_666_246_692_7).fract();
        a + (b - a) * x
    };
    let noms = ["terre", "lune", "soleil"];
    for i in 0..60 {
        let ancre = noms[i % 3];
        let rayon = [6.48e6, 1.84e6, 6.96e8][i % 3];
        let distance = rayon * [1.0, 1.05, 1.5, 6.0, 80.0][i / 3 % 5];
        let champ = [70.0, 20.0, 1.0, 0.05][i / 15];
        let lieu = (suivant(-180.0, 180.0), suivant(-90.0, 90.0));
        let mut p = point(ancre, noms[i / 7 % 3], lieu, distance, champ);
        p.ecart = (Radians(suivant(-0.4, 0.4)), Radians(suivant(-0.4, 0.4)));
        let secours = p.clone();
        p.borner(&b.systeme, &secours);
        let t = Instant::new(kerr_mesures::temps::Duree::secondes(suivant(-8.0e8, 4.7e9) as i64));
        let c = b.cliche(&p, t);
        let (l, _) = b.rendre(&c);
        let faux = l.iter().flatten().filter(|v| !v.is_finite() || **v < 0.0).count();
        assert_eq!(faux, 0, "vue {i} : {p:?}");
        let (facteur, mesure) = b.moteur.exposition(&b.p).unwrap();
        assert!(
            facteur.is_finite() && facteur > 0.0 && mesure >= 4e-3,
            "vue {i} : {facteur} {mesure}"
        );
    }
}

/// Deux rendus du même cliché donnent la même image, au point près : une capture se compare.
#[test]
fn rendu_reproductible() {
    let mut b = banc();
    let c = b.cliche(
        &point("terre", "terre", (300.0, 10.0), 1.0e7, 60.0),
        date(2026, 6, 21, 12, 0),
    );
    let a = b.rendre(&c).1;
    assert_eq!(a, b.rendre(&c).1);
}
