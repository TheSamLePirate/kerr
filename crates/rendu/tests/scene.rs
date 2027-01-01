//! Le moteur jugé sur des quantités de lumière, en cd/m² et en lux, pas sur une ressemblance.
//!
//! Même code sur Metal et sur Direct3D 12. Les cartes sont réduites pour que le rendu logiciel suive.
#![cfg(any(target_os = "macos", windows))]

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use kerr_contenu::image::{Canaux, Image};
use kerr_contenu::scene::{Apparence, Scene};
use kerr_contenu::texture::{Codage, comprimer_tuile};
use kerr_contenu::tuiles::{COTE, Cle, GRAND, Hauteurs, MARGE, NIVEAUX, Nature, Table, Tuile};
use kerr_mesures::angle::Radians;
use kerr_mesures::identite::Nom;
use kerr_mesures::longueur::Metres;
use kerr_mesures::math::{asin, atan2, cos, sin, tan};
use kerr_mesures::repere::Vec3;
use kerr_mesures::temps::{DateUtc, Instant, Tai};
use kerr_monde::systeme::Systeme;
use kerr_rendu::cartes::{Finesse, Pret, taches};
use kerr_rendu::moteur::{Archives, Demande, Effets, Moteur, SceneGpu};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};
use kerr_rendu::photometrie;
use kerr_rendu::programmes::a_la_suite;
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
    /// La même, seize fois plus petite : un calcul de référence y tient aussi en rendu logiciel.
    vignette: wgpu::Texture,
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
                        let lus = if t.sans_fichier() {
                            Vec::new()
                        } else {
                            lire(&t.fichier).unwrap()
                        };
                        (t.fichier.clone(), t.preparer(&lus, Finesse::Basse))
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
        let mut moteur = Moteur::new(&p, format, &a_la_suite).unwrap();
        moteur.effets = effets_de_mesure();
        let gpu = moteur
            .atelier()
            .charger(&p, &scene, &|f| prets.get(f).cloned(), &Archives::default())
            .unwrap();
        let cible = |division: u32| {
            p.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: TAILLE.0 / division,
                    height: TAILLE.1 / division,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let (image, vignette) = (cible(1), cible(4));
        Mutex::new(Banc {
            p,
            moteur,
            gpu,
            scene,
            systeme,
            prets,
            image,
            vignette,
        })
    });
    // Un essai qui échoue laisse son décor : sans ce retour au départ, tous les suivants échouaient avec lui.
    let mut verrou = BANC.lock().unwrap_or_else(|e| {
        BANC.clear_poison();
        let mut verrou = e.into_inner();
        let b = &mut *verrou;
        b.gpu = b
            .moteur
            .atelier()
            .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &Archives::default())
            .unwrap();
        verrou
    });
    // Et tout essai peut oublier de rendre ses réglages.
    verrou.moteur.effets = effets_de_mesure();
    verrou
}

/// La lumière se mesure sans ce qui n'appartient qu'au goût.
fn effets_de_mesure() -> Effets {
    Effets {
        etoiles: false,
        contraste: 1.0,
        couleur: 1.0,
        ombres_ouvertes: 0.0,
        ..Effets::default()
    }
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
        cap: Radians(0.0),
        correction: 0.0,
    }
}

impl Banc {
    /// Rendu logiciel de la CI : il calcule la même image, des centaines de fois plus lentement. Les longs parcours y gardent
    /// leurs seuils et perdent des étapes. `KERR_LENT=1` rejoue ces parcours courts sur une vraie carte.
    fn lent(&self) -> bool {
        self.p.fiche().logiciel || std::env::var_os("KERR_LENT").is_some()
    }

    /// Charge les cartes de nuages en pleine finesse, et rend la scène d'avant.
    fn nuages_fins(&mut self) -> SceneGpu {
        self.nuages_fins_et(&Archives::default())
    }

    fn nuages_fins_et(&mut self, archives: &Archives) -> SceneGpu {
        let mut prets = self.prets.clone();
        let taches: Vec<_> = taches(&self.scene)
            .into_iter()
            .filter(|t| t.fichier.contains("nuages/"))
            .collect();
        assert_eq!(taches.len(), 12);
        std::thread::scope(|s| {
            let fils: Vec<_> = taches
                .iter()
                .map(|t| s.spawn(|| t.preparer(&lire(&t.fichier).unwrap(), Finesse::Haute).unwrap()))
                .collect();
            for (t, f) in taches.iter().zip(fils) {
                prets.insert(t.fichier.clone(), Arc::new(f.join().unwrap()));
            }
        });
        let fine = self
            .moteur
            .atelier()
            .charger(&self.p, &self.scene, &|f| prets.get(f).cloned(), archives)
            .unwrap();
        std::mem::replace(&mut self.gpu, fine)
    }

    /// Pas d'un volume calculé de référence. Quatre cents bloquent un rendu logiciel au point d'expirer.
    fn dense(&self) -> u32 {
        if self.lent() { 90 } else { 400 }
    }

    fn cliche(&self, p: &Point, t: Instant<Tai>) -> Cliche {
        let c = p.camera(&self.systeme, t).unwrap();
        Cliche::prendre(&self.systeme, &c, p.correction, t).unwrap()
    }

    /// Luminances de l'image [cd/m²] et image finale.
    fn rendre(&mut self, cliche: &Cliche) -> (Vec<[f32; 3]>, Vec<u8>) {
        self.suivre(cliche, true)
    }

    /// Image suivante d'un mouvement, ou première après une coupe.
    fn suivre(&mut self, cliche: &Cliche, coupe: bool) -> (Vec<[f32; 3]>, Vec<u8>) {
        let image = self.image.clone();
        self.dessiner(cliche, coupe, &image)
    }

    fn dessiner(&mut self, cliche: &Cliche, coupe: bool, image: &wgpu::Texture) -> (Vec<[f32; 3]>, Vec<u8>) {
        let demande = Demande {
            cliche,
            vers: &image.create_view(&wgpu::TextureViewDescriptor::default()),
            taille: (image.width(), image.height()),
            dt: Duration::ZERO,
            coupe,
        };
        self.moteur.dessiner(&self.p, &mut self.gpu, &demande).unwrap();
        let l = self.moteur.luminances(&self.p).unwrap();
        (l, self.p.lire_image(image).unwrap())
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
        .charger(&b.p, &autre, &|f| b.prets.get(f).cloned(), &Archives::default())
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

/// Un jour entier de rotation : l'éclat moyen du disque suit la loi du point lointain, pour trois éclairages. Une seule
/// face, océan clair ou ciel couvert, s'en écarte davantage.
#[test]
fn l_eclat_moyen_de_la_terre_suit_sa_loi() {
    let mut b = banc();
    for cote in [0.0, 50.0, 90.0] {
        let mut rapports = Vec::new();
        for heure in 0..8 {
            let t = date(2026, 12, 24, heure * 3, 0);
            // Le Soleil passe au méridien de Greenwich vers midi.
            let longitude = 180.0 - 45.0 * f64::from(heure) + cote;
            let mut p = point("terre", "terre", (longitude, -10.0), 6.0e7, 14.0);
            p.solidaire = true;
            let c = b.cliche(&p, t);
            let (d, taille, phase) = b.geometrie(&c, 0);
            let e = eclairement(&b.rendre(&c).0, 14.0)[1];
            let loi = photometrie::clair(
                133_000.0 / (d * d),
                photometrie::ALBEDO_TERRE,
                true,
                phase,
                taille,
            )[1];
            rapports.push(e / loi);
        }
        let moyenne = rapports.iter().sum::<f64>() / 8.0;
        assert!((0.85..1.12).contains(&moyenne), "{cote}° : {moyenne}");
        println!("{cote:.0}° à côté du Soleil : moyenne {moyenne:.3}, par face {rapports:.3?}");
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

/// Les étoiles restent visibles à côté d'une Terre en plein soleil, sans rien changer à la Terre.
#[test]
fn les_etoiles_restent_pres_d_une_terre_au_soleil() {
    let mut b = banc();
    let t = date(2026, 6, 21, 11, 0);
    let c = b.cliche(&point("terre", "terre", (100.0, 30.0), 3.0e7, 60.0), t);
    let photo = b.rendre(&c).1;
    b.moteur.effets.etoiles = true;
    let visible = b.rendre(&c).1;
    b.moteur.effets.etoiles = false;
    let (l, h) = (TAILLE.0 as usize, TAILLE.1 as usize);
    let (mut allumes, mut terre) = (0, 0);
    for (i, (a, v)) in photo
        .as_chunks::<4>()
        .0
        .iter()
        .zip(visible.as_chunks::<4>().0)
        .enumerate()
    {
        let (x, y) = ((i % l).abs_diff(l / 2), (i / l).abs_diff(h / 2));
        let ecart = (0..3).map(|k| a[k].abs_diff(v[k])).max().unwrap_or(0);
        // Rayon apparent de la Terre : un peu moins du cinquième de la hauteur.
        if x * x + y * y < (h / 6) * (h / 6) {
            terre = terre.max(ecart);
        }
        allumes += u32::from(ecart > 24);
    }
    assert!(allumes > 60, "{allumes} points d'étoile");
    assert!(terre <= 2, "la Terre a changé de {terre} niveaux");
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

/// Centre de la tache noire au sol, contre les lieux publiés par la NASA : 65° 13' N, 25° 14' O au maximum. Un Soleil pris
/// au centre de la Terre la décale de 48 km. Il en reste 21, droit vers le Soleil, haut de 26° : l'air clair au-dessus du
/// sol, vers dix kilomètres, reçoit l'ombre avant lui.
#[test]
fn l_ombre_de_l_eclipse_est_centree() {
    let mut b = banc();
    // Un nuage sombre déplacerait le centre de la tache : on mesure la géométrie de l'ombre, sur le sol nu.
    b.moteur.effets.nuages = false;
    let nord = tache_noire(&mut b, (65.2, -25.2), date(2026, 8, 12, 17, 46));
    // Témoin : l'ombre avance de 40 km par minute, une minute de retard se voit.
    let tard = tache_noire(&mut b, (65.2, -25.2), date(2026, 8, 12, 17, 47));
    b.moteur.effets.nuages = true;
    assert!(ecart_au_sol(nord, (65.22, -25.23)) < 25_000.0, "{nord:?}");
    assert!(ecart_au_sol(tard, (65.22, -25.23)) > 30_000.0, "{tard:?}");
}

/// Distance entre deux lieux (latitude, longitude) [m].
fn ecart_au_sol(a: (f64, f64), b: (f64, f64)) -> f64 {
    let v = |(lat, lon): (f64, f64)| {
        let (lat, lon) = (lat.to_radians(), lon.to_radians());
        Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat))
    };
    6.371e6 * asin(v(a).vectoriel(v(b)).norme())
}

/// Latitude et longitude du milieu des points presque noirs, vus de haut autour d'un lieu.
fn tache_noire(b: &mut Banc, (lat, lon): (f64, f64), t: Instant<Tai>) -> (f64, f64) {
    let mut p = point("terre", "terre", (lon, lat), 6.378e6 + 2.0e6, 30.0);
    p.solidaire = true;
    let c = b.cliche(&p, t);
    let l = b.rendre(&c).0;
    let mut tri: Vec<f32> = l.iter().map(|x| x[1]).collect();
    tri.sort_by(f32::total_cmp);
    let seuil = tri[tri.len() * 9 / 10] * 0.004;
    let f = f64::from(TAILLE.1) * 0.5 / tan(c.champ * 0.5);
    let v = &c.corps[0];
    let (mut somme, mut n) = (Vec3::NUL, 0);
    for i in (0..l.len()).filter(|&i| l[i][1] < seuil) {
        let (x, y) = (i as u32 % TAILLE.0, i as u32 / TAILLE.0);
        let (dx, dy) = (
            (f64::from(x) + 0.5 - f64::from(TAILLE.0) * 0.5) / f,
            (f64::from(TAILLE.1) * 0.5 - f64::from(y) - 0.5) / f,
        );
        let d = (c.axes.0[0] * dx + c.axes.0[1] * dy - c.axes.0[2])
            .unitaire()
            .unwrap();
        // Ellipsoïde étiré en sphère.
        let unite = |w: Vec3| {
            let w = v.axes.appliquer(w);
            Vec3::new(w.x / v.rayons.0, w.y / v.rayons.0, w.z / v.rayons.1)
        };
        let (d, o) = (unite(d), unite(-v.vers));
        let (aa, bb) = (d.scalaire(d), o.scalaire(d));
        let s = (-bb - (bb * bb - aa * (o.scalaire(o) - 1.0)).sqrt()) / aa;
        somme = somme + (o + d * s);
        n += 1;
    }
    assert!(n > 50, "{n} points noirs");
    let m = somme.unitaire().unwrap();
    // De la latitude réduite de l'espace étiré à la latitude géodésique.
    let lat = atan2(m.z * v.rayons.0, (m.x * m.x + m.y * m.y).sqrt() * v.rayons.1);
    (lat.to_degrees(), atan2(m.y, m.x).to_degrees())
}

/// Un corps garde son éclat du disque au point : ni disparition, ni saut, où qu'il tombe entre deux points d'image.
#[test]
fn un_corps_lointain_garde_son_flux() {
    let mut b = banc();
    let t = date(2026, 12, 24, 1, 0);
    let mut fautes = Vec::new();
    for (nom, rayon, i) in [
        ("terre", 6.378e6, 0),
        ("lune", 1.7374e6, 1),
        ("soleil", 6.957e8, 2),
    ] {
        // Du côté éclairé, à l'écart du Soleil.
        let mut reference = None;
        for points in [12.0, 6.0, 4.0, 3.0, 2.2, 1.8, 1.2, 0.6, 0.2, 0.05] {
            for glisse in [0.0, 0.5] {
                let champ = 1.0f64;
                let f = f64::from(TAILLE.1) * 0.5 / tan(champ.to_radians() * 0.5);
                if nom == "lune" && points < 0.2 {
                    // Si loin, la Terre entre dans le même carré.
                    continue;
                }
                let distance = rayon * f / points;
                let mut p = point(nom, nom, (222.0, -10.0), distance, champ);
                p.ecart = (Radians(glisse / f), Radians(glisse / f));
                let mut c = b.cliche(&p, t);
                // Pose réglée sur l'image : ni saturée, ni perdue dans l'arrondi.
                let mut l = b.rendre(&c).0;
                for _ in 0..6 {
                    let pic =
                        l.iter().map(|x| x[1]).fold(0.0, f32::max) * b.moteur.exposition(&b.p).unwrap().0;
                    if (10.0..5e3).contains(&pic) {
                        break;
                    }
                    c.correction += f64::from((500.0 / pic.max(1e-6)).log2().clamp(-12.0, 12.0));
                    l = b.rendre(&c).0;
                }
                let e = eclairement(&centre(&l, 18), champ)[1];
                let v = &c.corps[i];
                let loi = if i == 2 {
                    1.0
                } else {
                    let phase = b.geometrie(&c, i).2;
                    photometrie::clair(1.0, [1.0; 3], i == 0, phase, 1.0)[1]
                };
                let reduit = e * v.vers.scalaire(v.vers) / loi;
                let r = *reference.get_or_insert(reduit);
                // Le disque montre la face du moment, le point la moyenne d'un jour : jusqu'à 18 % de moins pour la Terre
                // selon l'essai de l'éclat moyen, soit 1,22, plus 5 % de marge. Entre points, l'écart reste petit.
                let large = if i == 0 { 1.28 } else { 1.13 };
                if !(0.87..large).contains(&(reduit / r)) {
                    fautes.push(format!(
                        "{nom} rayon {points}, glisse {glisse} : {:.3}",
                        reduit / r
                    ));
                }
            }
        }
    }
    assert!(fautes.is_empty(), "{fautes:#?}");
}

/// L'image réduite à un carré autour de son centre.
fn centre(l: &[[f32; 3]], demi: usize) -> Vec<[f32; 3]> {
    let mut l = l.to_vec();
    for (i, p) in l.iter_mut().enumerate() {
        let (x, y) = (i % TAILLE.0 as usize, i / TAILLE.0 as usize);
        if x.abs_diff(TAILLE.0 as usize / 2) > demi || y.abs_diff(TAILLE.1 as usize / 2) > demi {
            *p = [0.0; 3];
        }
    }
    l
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

/// La même en temps accéléré : l'ombre avance vite, et le sol lissé dans le temps ne doit pas garder la lumière d'avant. À soixante fois et
/// plus par image, la Lune restait grise au milieu de la totalité.
#[test]
fn une_eclipse_en_accelere_s_assombrit() {
    let mut b = banc();
    let mut p = point("lune", "lune", (0.0, 0.0), 2.0e7, 14.0);
    p.solidaire = true;
    let milieu = date(2028, 12, 31, 16, 52);
    // En rendu logiciel, le pas le plus long suffit : c'est là que l'ancien défaut était le plus fort.
    let tous: &[i64] = if b.lent() { &[360] } else { &[10, 60, 360] };
    for &pas in tous {
        // Quarante images jusqu'au milieu de la totalité, dont le bord de l'ombre pour les plus rapides.
        let images = 40.max(7200 / pas);
        for i in 0..=images {
            let t = milieu + kerr_mesures::temps::Duree::secondes((i - images) * pas);
            let c = b.cliche(&p, t);
            b.suivre(&c, i == 0);
        }
        let suivie = eclairement(&b.moteur.luminances(&b.p).unwrap(), 14.0);
        let c = b.cliche(&p, milieu);
        let seule = eclairement(&b.rendre(&c).0, 14.0);
        let rapport = [0, 1, 2].map(|k| suivie[k] / seule[k]);
        println!("{pas} s par image : suivie sur seule {rapport:.3?}");
        assert!(
            rapport.iter().all(|r| (0.9..1.15).contains(r)),
            "{pas} s par image : {rapport:?}"
        );
    }
}

/// La même éclipse vue de la Terre : le clair de Lune s'éteint sur le sol et les nuages, et ce qu'il en reste est rouge.
#[test]
fn le_clair_de_lune_s_eteint_dans_l_eclipse() {
    let mut b = banc();
    let mut nuit = |heure, minute, nuages| {
        // Océan Indien, loin de toute ville.
        let mut p = point("terre", "terre", (90.0, -15.0), 7.0e6, 40.0);
        p.solidaire = true;
        let c = b.cliche(&p, date(2028, 12, 31, heure, minute));
        let depart = b.moteur.effets;
        b.moteur.effets.nuages = nuages;
        let l = b.rendre(&c).0;
        b.moteur.effets = depart;
        [0, 1, 2].map(|i| l.iter().map(|x| f64::from(x[i])).sum::<f64>() / l.len() as f64)
    };
    for nuages in [true, false] {
        // Trois heures avant le milieu, la Lune est encore pleine et déjà haute.
        let (avant, rouge) = (nuit(13, 30, nuages), nuit(16, 52, nuages));
        println!("nuages {nuages} : clair de Lune {avant:?}, éclipsée {rouge:?} cd/m²");
        let part = [0, 1, 2].map(|i| rouge[i] / avant[i]);
        assert!(
            part[1] < 1e-3 && part[1] > 1e-8 && part[0] > 3.0 * part[2],
            "{part:?}"
        );
    }
}

/// La Lune que la Terre seule éclaire remplit l'image : elle reste une nuit lisible. L'exposition des villes la rendait presque blanche.
#[test]
fn le_clair_de_terre_reste_une_nuit() {
    let mut b = banc();
    let mut p = point("lune", "lune", (-20.0, 9.6), 2.0e6, 30.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2027, 1, 8, 0, 0));
    let (l, o) = b.rendre(&c);
    let mut verts: Vec<u8> = o.as_chunks::<4>().0.iter().map(|q| q[1]).collect();
    verts.sort_unstable();
    let mut lum: Vec<f32> = l.iter().map(|x| x[1]).collect();
    lum.sort_by(f32::total_cmp);
    let (median, cd) = (verts[verts.len() / 2], lum[lum.len() / 2]);
    assert!(
        (0.02..2.0).contains(&cd),
        "{cd} cd/m² : ce n'est pas un clair de Terre"
    );
    assert!((50..150).contains(&median), "gris médian {median} sur 255");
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

/// Au bord de deux nappes de nuages, l'une au ras de la mer, une épaisseur nulle rendait des points indéfinis. Seules les
/// cartes fines ont de tels bords.
#[test]
fn les_bords_de_nappes_restent_definis() {
    let mut b = banc();
    let grossiers = b.nuages_fins();
    let combien = if b.lent() { 3 } else { 24 };
    for i in 0..combien {
        let mut p = point("terre", "terre", (60.0 + 15.0 * f64::from(i), -50.0), 6.7e6, 19.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(36.0);
        // Neuf heures au soleil, partout.
        let c = b.cliche(&p, date(2026, 10, 2, ((29 - i % 24) % 24) as u8, 0));
        let l = b.rendre(&c).0;
        let faux = l.iter().flatten().filter(|v| !(0.0..1.0e5).contains(*v)).count();
        assert_eq!(faux, 0, "nappes, longitude {}", 60 + 15 * i);
    }
    b.gpu = grossiers;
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
    // Une autre vue entre les deux : rien d'elle ne reste.
    let nuit = b.cliche(
        &point("terre", "terre", (120.0, 10.0), 1.0e7, 60.0),
        date(2026, 6, 21, 12, 0),
    );
    b.rendre(&nuit);
    assert!(a == b.rendre(&c).1, "la vue d'avant se voit encore");
}

/// Écart entre deux images : moyenne des écarts, et part des points qui diffèrent de plus de huit niveaux.
fn comparer(a: &[u8], b: &[u8]) -> (f64, f64) {
    assert_eq!(a.len(), b.len());
    let (mut somme, mut loin) = (0u64, 0usize);
    for (x, y) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        let e: [u8; 3] = std::array::from_fn(|c| x[c].abs_diff(y[c]));
        somme += e.iter().map(|v| u64::from(*v)).sum::<u64>();
        loin += usize::from(e.iter().any(|v| *v > 8));
    }
    let points = (a.len() / 4) as f64;
    (somme as f64 / (3.0 * points), loin as f64 / points)
}

/// Moyenne par carrés de dix points.
fn pave(a: &[u8]) -> Vec<u8> {
    const COTE: usize = 10;
    let (l, h) = (TAILLE.0 as usize, TAILLE.1 as usize);
    (0..h / COTE * (l / COTE) * 4)
        .map(|i| {
            let (c, x, y) = (i % 4, i / 4 % (l / COTE) * COTE, i / 4 / (l / COTE) * COTE);
            let somme: u32 = (0..COTE * COTE)
                .map(|k| u32::from(a[((y + k / COTE) * l + x + k % COTE) * 4 + c]))
                .sum();
            (somme / (COTE * COTE) as u32) as u8
        })
        .collect()
}

fn lire_png(f: &std::path::Path) -> Vec<u8> {
    let mut l = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).unwrap()))
        .read_info()
        .unwrap();
    let mut o = vec![0; l.output_buffer_size().unwrap()];
    l.next_frame(&mut o).unwrap();
    o
}

fn ecrire_png(f: &std::path::Path, o: &[u8]) {
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mut e = png::Encoder::new(std::fs::File::create(f).unwrap(), TAILLE.0, TAILLE.1);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(o).unwrap();
}

/// La même scène sur Metal et sur Direct3D 12 : images écrites sur un Mac M1, comparées partout. Une image changée
/// exprès se réécrit avec `KERR_REFERENCES=1`, après l'avoir regardée. Les images fautives vont dans `target/ecarts`.
#[test]
fn memes_images_sur_chaque_plateforme() {
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut b = banc();
    let ici = |ancre, cible, lieu, distance, champ| {
        let mut p = point(ancre, cible, lieu, distance, champ);
        p.solidaire = true;
        p
    };
    let relevee = |mut p: Point, ecart: f64| {
        p.ecart.1 = Radians::depuis_degres(ecart);
        p
    };
    let vues = [
        (
            "terre",
            ici("terre", "terre", (15.0, 15.0), 1.3e7, 60.0),
            date(2026, 6, 21, 11, 0),
        ),
        (
            "limbe",
            ici("terre", "terre", (12.0, 42.0), 7.6e6, 100.0),
            date(2026, 6, 21, 17, 30),
        ),
        (
            "nuit",
            ici("terre", "terre", (10.0, 45.0), 8.0e6, 60.0),
            date(2026, 12, 21, 23, 0),
        ),
        (
            "lune",
            ici("lune", "lune", (-10.0, -30.0), 2.6e6, 60.0),
            date(2027, 1, 17, 1, 0),
        ),
        (
            "lune-cachee",
            ici("lune", "terre", (180.0, 5.0), 3.0e6, 45.0),
            date(2026, 12, 9, 0, 0),
        ),
        (
            "eclipse",
            ici("terre", "terre", (-25.0, 60.0), 1.2e7, 60.0),
            date(2026, 8, 12, 17, 46),
        ),
        (
            "soleil",
            point("soleil", "soleil", (0.0, 0.0), 3.0e9, 40.0),
            date(2026, 6, 21, 12, 0),
        ),
        (
            "contre-jour",
            point("terre", "terre", (90.0, 0.0), 4.0e8, 60.0),
            date(2026, 12, 21, 12, 0),
        ),
        ("nuages", vue_des_nuages(), date(2026, 6, 21, 6, 0)),
        // Près du sol : volumes de nuages, leurs ombres, air en volume.
        (
            "avion",
            relevee(ici("terre", "terre", (30.4, -4.6), 6.3893e6, 60.0), 72.0),
            date(2026, 6, 21, 8, 0),
        ),
        (
            "sous-les-nuages",
            relevee(ici("terre", "terre", (31.2, -4.6), 6.3793e6, 60.0), 82.0),
            date(2026, 6, 21, 14, 0),
        ),
        (
            "etoiles",
            point("terre", "terre", (232.0, 12.0), 2.1e7, 60.0),
            date(2026, 6, 21, 11, 0),
        ),
    ];
    let mesure = b.moteur.effets;
    let mut fautes = Vec::new();
    // Le grain des nuages est tiré au sort et dépend des derniers bits de chaque GPU ; leur contour bouge d'un point. Leur forme, non :
    // par carrés de dix points, un pavé déplacé d'un kilomètre par une arctangente fausse donnait cinq à sept fois ce qui est permis.
    let en_volume = |nom| matches!(nom, "nuages" | "avion" | "sous-les-nuages");
    for (nom, p, t) in vues {
        let c = b.cliche(&p, t);
        // Les dernières montrent ce que voit le joueur, développement et étoiles compris.
        b.moteur.effets = if en_volume(nom) || nom == "etoiles" {
            Effets::default()
        } else {
            mesure
        };
        let vue = b.rendre(&c).1;
        let f = racine.join("tests/references").join(format!("{nom}.png"));
        if std::env::var_os("KERR_REFERENCES").is_some() {
            ecrire_png(&f, &vue);
        }
        let (moyenne, loin) = if en_volume(nom) {
            comparer(&pave(&lire_png(&f)), &pave(&vue))
        } else {
            comparer(&lire_png(&f), &vue)
        };
        println!(
            "{nom} : écart moyen {moyenne:.3} niveau, {:.3} % des points au-delà de huit",
            100.0 * loin
        );
        let (admis, part) = if en_volume(nom) { (1.0, 0.01) } else { (0.5, 0.005) };
        if moyenne > admis || loin > part {
            ecrire_png(
                &racine.join("../../target/ecarts").join(format!("{nom}.png")),
                &vue,
            );
            fautes.push(nom);
        }
    }
    b.moteur.effets = mesure;
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Les Alpes au petit matin, d'assez près pour que les nuages prennent leur volume.
fn vue_des_nuages() -> Point {
    let mut p = point("terre", "terre", (30.0, -5.0), 6.7e6, 40.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(35.0);
    p
}

/// Un sol à sa vraie hauteur garde l'ombre des nuages : ici un plateau à plus de mille mètres, sous des cumulus bas. L'ombre ne
/// peut que raccourcir un peu, le nuage étant plus près. Vu d'orbite par le cache de lumière, et de plus bas par le court trajet.
#[test]
fn un_plateau_garde_l_ombre_des_nuages() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let t = date(2026, 6, 21, 6, 0);
    let mut parts = Vec::new();
    for distance in [6.7e6, 6.47e6] {
        let mut p = vue_des_nuages();
        p.distance = Metres(distance);
        let c = b.cliche(&p, t);
        let mut assombri = |relief: bool| {
            b.moteur.effets.relief = relief;
            b.moteur.effets.ombres_nuages = false;
            let clair = b.rendre(&c).1;
            b.moteur.effets.ombres_nuages = true;
            let sombre = b.rendre(&c).1;
            clair
                .iter()
                .zip(&sombre)
                .map(|(&a, &b)| f64::from(a.saturating_sub(b)))
                .sum::<f64>()
        };
        let (plat, haut) = (assombri(false), assombri(true));
        println!(
            "à {distance:.0} m : l'ombre du plateau vaut {:.2} fois celle d'un sol plat",
            haut / plat
        );
        parts.push(haut / plat);
    }
    b.moteur.effets = depart;
    assert!(parts.iter().all(|p| (0.6..1.3).contains(p)), "{parts:?}");
}

/// Sous un ciel couvert, la mer n'a plus de reflet du Soleil : la lumière qui traverse un nuage épais arrive de partout.
#[test]
fn un_ciel_couvert_eteint_le_reflet() {
    let mut b = banc();
    let mut p = point("terre", "terre", (60.0, -52.0), 6_365_260.0, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(100.0);
    let c = b.cliche(&p, date(2026, 6, 21, 8, 0));
    let mut contraste = |nuages: bool| {
        b.moteur.effets.nuages = nuages;
        let image = b.rendre(&c).0;
        // Bas de l'image : la mer seule. Le plus clair de chaque rangée, contre sa moitié.
        let large = TAILLE.0 as usize;
        let rangees = image.chunks(large).skip(TAILLE.1 as usize * 5 / 6);
        rangees
            .map(|r| {
                let mut l: Vec<f32> = r.iter().map(|c| c[1]).collect();
                l.sort_by(f32::total_cmp);
                l[large - 1] / l[large / 2].max(1e-12)
            })
            .fold(0.0, f32::max)
    };
    // Les nuages en dernier : le banc sert aux autres essais, avec eux.
    let clair = contraste(false);
    let couvert = contraste(true);
    println!("reflet, contre le reste de la mer : {couvert:.2} fois sous les nuages, {clair:.1} sans");
    assert!(couvert < 2.0 && clair > 10.0, "{couvert} {clair}");
}

/// Chaque interrupteur change l'image là où son effet se voit, et la rend une fois rallumé.
#[test]
fn chaque_effet_s_eteint() {
    let mut b = banc();
    let matin = date(2026, 6, 21, 6, 0);
    let nuit = point("terre", "terre", (10.0, 45.0), 8.0e6, 60.0);
    let nuit = Point {
        solidaire: true,
        ..nuit
    };
    let mer = Point {
        solidaire: true,
        ..point("terre", "terre", (12.0, 42.0), 7.6e6, 100.0)
    };
    let tycho = Point {
        solidaire: true,
        ..point("lune", "lune", (-11.0, -43.0), 1.94e6, 35.0)
    };
    let atlas = Point {
        solidaire: true,
        ..point("terre", "terre", (3.0, 32.0), 6.9e6, 50.0)
    };
    type Reglage = fn(&mut Effets);
    let cas: [(&str, Reglage, Point, Instant<Tai>, f64); 10] = [
        ("nuages", |e| e.nuages = false, vue_des_nuages(), matin, 5.0),
        ("volume", |e| e.pas_nuages = 0, vue_des_nuages(), matin, 1.0),
        (
            "ombres des nuages",
            |e| e.ombres_nuages = false,
            vue_des_nuages(),
            matin,
            0.3,
        ),
        (
            "pleine définition",
            |e| e.maille_nuages = 1,
            vue_des_nuages(),
            matin,
            0.1,
        ),
        ("air", |e| e.air = false, atlas.clone(), matin, 5.0),
        ("relief", |e| e.relief = false, atlas, matin, 0.05),
        (
            "villes",
            |e| e.villes = false,
            nuit,
            date(2026, 12, 21, 23, 0),
            5.0,
        ),
        (
            "reflets",
            |e| e.reflets = false,
            mer,
            date(2026, 6, 21, 17, 30),
            0.5,
        ),
        (
            "ombres du relief",
            |e| e.ombres_relief = false,
            tycho.clone(),
            date(2027, 1, 17, 1, 0),
            0.05,
        ),
        (
            "contraste",
            |e| e.contraste = 1.4,
            tycho,
            date(2027, 1, 17, 1, 0),
            2.0,
        ),
    ];
    let depart = b.moteur.effets;
    let mut fautes = Vec::new();
    for (nom, changer, p, t, seuil) in cas {
        let c = b.cliche(&p, t);
        let avec = b.rendre(&c).1;
        changer(&mut b.moteur.effets);
        let sans = b.rendre(&c).1;
        b.moteur.effets = depart;
        let ecart = comparer(&avec, &sans).0;
        let retour = comparer(&avec, &b.rendre(&c).1).0;
        println!("{nom} : {ecart:.3} niveau");
        if ecart < seuil || retour > 0.05 {
            fautes.push((nom, ecart, retour));
        }
    }
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Une crête se dessine sans marches, devant un autre sol comme devant les nuages. Le juge : la même vue calculée bien plus grande,
/// puis réduite. Défauts remis : la Lune ne gardait qu'un des deux sols, la Terre collait les nuages d'un seul côté.
#[test]
fn les_cretes_n_ont_pas_de_marches() {
    let mut verrou = banc();
    let b = &mut *verrou;
    let direction = |(lon, lat): (f64, f64)| {
        let (lon, lat) = (lon.to_radians(), lat.to_radians());
        Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat))
    };
    let (sur_la_lune, sur_terre) = ((3.0, 2.0), (6.87, 41.0));
    let archives = Archives {
        tables: [
            (
                "fin/lune-relief.ktui".to_owned(),
                table_de_lieu(direction(sur_la_lune), 4, 7),
            ),
            (
                "fin/terre-relief.ktui".to_owned(),
                table_de_lieu(direction(sur_terre), 4, 9),
            ),
        ]
        .into(),
        pile: 128,
    };
    let fines = b.nuages_fins_et(&archives);
    // Des collines en damier, de mille mètres.
    let collines = |cle: Cle, serre: f64| {
        let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
        let v = (0..GRAND * GRAND)
            .map(|i| {
                let d = direction_de_tuile(cle, place(i % GRAND), place(i / GRAND));
                (1_000.0 * (1.0 + sin(d.y * serre) * sin(d.z * serre))) as i16
            })
            .collect();
        Tuile::Hauteurs(Hauteurs::new(v, 0.0, 1.0))
    };
    // Sans les ombres ni les petits cratères : leurs bords ont leurs propres prises.
    b.moteur.effets.ombres_relief = false;
    b.moteur.effets.ombres_nuages = false;
    b.moteur.effets.detail_lune = false;
    b.moteur.effets.detail_sol = false;
    b.moteur.effets.halo = false;
    let fois = if b.lent() { 2 } else { 4 };
    let grande = b.p.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: TAILLE.0 * fois,
            height: TAILLE.1 * fois,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: b.image.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let (l, h, n) = (TAILLE.0 as usize, TAILLE.1 as usize, fois as usize);
    let mut lus = Vec::new();
    // Des crêtes l'une devant l'autre sur la Lune, des crêtes devant les nuages sur Terre.
    for (corps, lieu, sol, haut, champ, serre, t) in [
        (
            "lune",
            sur_la_lune,
            1_500.0,
            85.0,
            20.0,
            900.0,
            date(2026, 12, 18, 1, 30),
        ),
        (
            "terre",
            sur_terre,
            300.0,
            92.0,
            38.0,
            1_500.0,
            date(2026, 10, 2, 8, 30),
        ),
    ] {
        let rayon = if corps == "lune" { 1.75e6 } else { 6.39e6 };
        let mut p = point(corps, corps, lieu, rayon, champ);
        p.solidaire = true;
        let rang = b
            .systeme
            .rang(&Nom::new(&format!("kerr:{corps}")).unwrap())
            .unwrap();
        // On descend en regardant le sol, puis on lève les yeux.
        for etape in 0..5 {
            p.ecart.1 = Radians::depuis_degres(if etape < 4 { 0.0 } else { haut });
            let c = b.cliche(&p, t);
            loop {
                let demandes = b.gpu.demander(&c, TAILLE);
                if demandes.is_empty() {
                    break;
                }
                for d in demandes {
                    b.gpu.poser(&b.p, d.carte, d.cle, Some(&collines(d.cle, serre)));
                }
            }
            p.distance.0 -= b.gpu.survol(&c, rang).unwrap() - sol;
        }
        let c = b.cliche(&p, t);
        let mut petite = b.rendre(&c).0;
        let mut large = b.dessiner(&c, true, &grande).0;
        for _ in 0..12 {
            large = b.dessiner(&c, false, &grande).0;
        }
        b.rendre(&c);
        for _ in 0..12 {
            petite = b.suivre(&c, false).0;
        }
        let juste: Vec<f64> = (0..l * h)
            .map(|k| {
                let (x, y) = (k % l * n, k / l * n);
                (0..n * n)
                    .map(|j| f64::from(large[(y + j / n) * l * n + x + j % n][1]))
                    .sum::<f64>()
                    / (n * n) as f64
            })
            .collect();
        // Aux bords francs seulement, unis de part et d'autre : de combien le point s'écarte du juste, en part du contraste.
        // Le bord d'un sol sur le ciel noir se juge ailleurs.
        let (mut faute, mut contraste, mut bords) = (0.0, 0.0, 0);
        for y in 2..h - 2 {
            for x in 0..l {
                let k = y * l + x;
                let (a, z) = (juste[k - l], juste[k + l]);
                let d = (a - z).abs();
                let uni = (juste[k - 2 * l] - a).abs().max((juste[k + 2 * l] - z).abs()) < 0.1 * d;
                if uni && d > 0.3 * a.max(z) && a.min(z) > 0.02 * a.max(z) {
                    faute += (f64::from(petite[k][1]) - juste[k]).abs();
                    contraste += d;
                    bords += 1;
                }
            }
        }
        if let Ok(d) = std::env::var("KERR_VOIR") {
            std::fs::write(format!("{d}/{corps}.rgba"), b.suivre(&c, false).1).unwrap();
        }
        println!("{corps} : {bords} points de bord, faute {:.4}", faute / contraste);
        lus.push((bords, faute / contraste));
    }
    b.gpu = fines;
    // Mesuré : 0,143 et 0,102. Défauts remis : 0,220 et 0,234.
    assert!(lus.iter().all(|v| v.0 > 100), "{lus:?}");
    assert!(lus[0].1 < 0.16 && lus[1].1 < 0.125, "{lus:?}");
}

/// Une image calculée plus petite puis agrandie reste la même image : même clarté, même cadrage, aucun liseré. Et revenir à la
/// définition pleine rend l'image pleine.
#[test]
fn l_image_agrandie_reste_la_meme() {
    let mut verrou = banc();
    let b = &mut *verrou;
    let p = Point {
        solidaire: true,
        ..point("lune", "lune", (-11.0, -43.0), 1.94e6, 35.0)
    };
    let c = b.cliche(&p, date(2027, 1, 17, 1, 0));
    let clarte = |i: &[u8]| i.iter().map(|v| f64::from(*v)).sum::<f64>() / i.len() as f64;
    let pleine = b.rendre(&c).1;
    let mut avant = 0.0;
    for part in [0.75, 0.5] {
        b.moteur.effets.definition = part;
        let agrandie = b.rendre(&c).1;
        let ecart = comparer(&pleine, &agrandie).0;
        let (a, z) = (clarte(&pleine), clarte(&agrandie));
        println!("définition {part} : écart {ecart:.2} niveau, clarté {a:.2} et {z:.2}");
        assert!(ecart > avant && ecart < 1.5, "{part} : {ecart}");
        assert!((a - z).abs() < 0.8, "{part} : {a} et {z}");
        avant = ecart;
    }
    b.moteur.effets.definition = 1.0;
    assert!(comparer(&pleine, &b.rendre(&c).1).0 < 0.05);
}

/// L'air lu dans son volume est celui que chaque point calculerait seul, avec bien plus de pas : du ras du sol à l'orbite,
/// de jour, au crépuscule et sous la Lune.
#[test]
fn l_air_du_volume_est_le_meme() {
    let mut b = banc();
    let depart = b.moteur.effets;
    b.moteur.effets.nuages = false;
    let jour = date(2026, 6, 21, 8, 0);
    let soir = date(2026, 6, 21, 15, 50);
    let nuit = date(2026, 6, 29, 21, 0);
    let mut vues = 0;
    let mut fautes = Vec::new();
    for (altitude, haut, champ) in [
        (300.0, 90.0, 70.0),
        (1_700.0, 80.0, 60.0),
        (1_700.0, 150.0, 90.0),
        (10_000.0, 86.0, 60.0),
        (10_000.0, 87.0, 6.0),
        (60_000.0, 80.0, 60.0),
        (99_000.0, 80.0, 30.0),
        (101_000.0, 80.0, 30.0),
        (220_000.0, 70.0, 60.0),
        (400_000.0, 71.0, 8.0),
    ] {
        for (nom, t) in [("jour", jour), ("soir", soir), ("nuit", nuit)] {
            // Une vue sur six en rendu logiciel, chaque moment à son tour : trente y prenaient six minutes.
            let rang = vues;
            vues += 1;
            if b.lent() && rang % 6 != rang / 6 {
                continue;
            }
            let mut p = point("terre", "terre", (-20.0, -5.0), 6_378_000.0 + altitude, champ);
            p.solidaire = true;
            p.ecart.1 = Radians::depuis_degres(haut);
            let c = b.cliche(&p, t);
            let volume = b.rendre(&c).1;
            b.moteur.effets.air_par_point = 16;
            let juste = b.rendre(&c).1;
            // Le trajet d'origine, vingt pas au plus : ce que le volume remplace.
            b.moteur.effets.air_par_point = 1;
            let avant = comparer(&b.rendre(&c).1, &juste);
            b.moteur.effets.air_par_point = 0;
            let (ecart, loin) = comparer(&volume, &juste);
            println!(
                "{altitude:>9} m {haut:>4}° champ {champ:>3} {nom} : {ecart:.3} niveau, {:.3} % au-delà de 8. Point par point : {:.3}, {:.3} %",
                100.0 * loin,
                avant.0,
                100.0 * avant.1
            );
            if ecart > 0.6 || loin > 0.001 {
                fautes.push((altitude, haut, nom, ecart, loin));
            }
            if let Ok(d) = std::env::var("KERR_AIR") {
                for (sorte, o) in [("volume", &volume), ("juste", &juste)] {
                    ecrire_png(
                        &std::path::Path::new(&d).join(format!("air-{altitude}-{champ}-{nom}-{sorte}.png")),
                        o,
                    );
                }
            }
        }
    }
    b.moteur.effets = depart;
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Chaque allure du programme de la Terre a perdu ce qui ne sert pas à sa vue, et rien d'autre : l'image est celle du programme
/// entier. Des montagnes devant l'horizon, une crête sous un nuage, la Lune seule, et de l'orbite.
#[test]
fn les_programmes_allegent_sans_rien_changer() {
    let mut b = banc();
    // Le trajet point par point ne connaît pas l'ombre des nuages dans l'air.
    let origine = b.moteur.effets;
    b.moteur.effets.ombres_air = false;
    let depart = b.moteur.effets;
    let (matin, nuit) = (date(2026, 6, 21, 7, 30), date(2026, 6, 29, 23, 0));
    let mut fautes = Vec::new();
    for (nom, (lon, lat), distance, haut, t) in [
        ("montagnes", (6.868, 45.9), 6_369_700.0, 84.0, matin),
        ("montagnes sous la Lune", (6.868, 45.9), 6_369_700.0, 84.0, nuit),
        // Un sol plus haut que l'œil, là où un rayon frôle l'horizon sans jamais toucher la sphère.
        (
            "face aux Alpes",
            (7.6, 45.2),
            6368569.9,
            88.0,
            date(2026, 6, 21, 9, 0),
        ),
        ("avion", (6.9, 45.4), 6_379_000.0, 80.0, matin),
        ("orbite", (6.9, 44.5), 6_588_000.0, 60.0, matin),
        ("orbite, nuit", (6.9, 44.5), 6_588_000.0, 60.0, nuit),
    ] {
        // Une vue par genre de programme en rendu logiciel, et l'horizon.
        if b.lent() && ["montagnes", "orbite"].contains(&nom) {
            continue;
        }
        let mut p = point("terre", "terre", (lon, lat), distance, 60.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(haut);
        let c = b.cliche(&p, t);
        let allege = b.rendre(&c).1;
        b.moteur.effets.air_par_point = 16;
        let entier = b.rendre(&c).1;
        b.moteur.effets = depart;
        let (ecart, loin) = comparer(&allege, &entier);
        // Une bande fausse à l'horizon se perd dans la moyenne de l'image, pas dans celle de sa rangée.
        let rangee = 4 * TAILLE.0 as usize;
        let pire = allege
            .chunks(rangee)
            .zip(entier.chunks(rangee))
            .map(|(a, b)| comparer(a, b).0)
            .fold(0.0, f64::max);
        println!(
            "{nom} : {ecart:.3} niveau, {pire:.2} dans la pire rangée, {:.3} % au-delà de 8",
            100.0 * loin
        );
        // À l'horizon, l'ombre des nuages en définition réduite est un peu plus floue : jusqu'à 0,6 % des points.
        if ecart > 0.6 || pire > 8.0 || loin > 0.008 {
            fautes.push((nom, ecart, loin));
            if let Ok(d) = std::env::var("KERR_AIR") {
                ecrire_png(
                    &std::path::Path::new(&d).join(format!("allure-{nom}-allege.png")),
                    &allege,
                );
                ecrire_png(
                    &std::path::Path::new(&d).join(format!("allure-{nom}-entier.png")),
                    &entier,
                );
            }
        }
    }
    b.moteur.effets = origine;
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Moyenne par carrés de dix points : le grain se moyenne, un nuage manqué se voit.
fn carres(l: &[[f32; 3]]) -> Vec<f64> {
    let (largeur, cote) = (TAILLE.0 as usize, 10);
    let mut sommes = vec![0.0; largeur / cote * (TAILLE.1 as usize / cote)];
    for (i, p) in l.iter().enumerate() {
        let (x, y) = (i % largeur / cote, i / largeur / cote);
        sommes[y * (largeur / cote) + x] += f64::from(p[1]) / (cote * cote) as f64;
    }
    sommes
}

/// Le rayon saute l'air libre d'un nuage à l'autre. Avec des sauts vingt fois plus courts, l'image doit être la même.
#[test]
fn les_sauts_ne_ratent_aucun_nuage() {
    let mut b = banc();
    let grossiers = b.nuages_fins();
    let depart = b.moteur.effets;
    let oblique = |lon, lat, haut: f64| {
        let mut p = point("terre", "terre", (lon, lat), 6.75e6, 40.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(haut);
        p
    };
    let basse = |lon, lat, distance, haut: f64, champ| {
        let mut p = point("terre", "terre", (lon, lat), distance, champ);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(haut);
        p
    };
    let vues = [
        (
            "oblique, matin",
            oblique(-20.0, 30.0, 45.0),
            date(2026, 10, 2, 9, 0),
        ),
        (
            "oblique, midi",
            oblique(100.0, 5.0, 45.0),
            date(2026, 10, 2, 5, 0),
        ),
        (
            "rasant, soir",
            oblique(-20.0, 20.0, 62.0),
            date(2026, 12, 16, 18, 30),
        ),
        // Dans les volumes proches, où la distance au bord se relit entre des cases.
        (
            "du sol, après-midi",
            basse(31.2, -4.6, 6.3793e6, 95.0, 65.0),
            date(2026, 6, 21, 14, 0),
        ),
        (
            "d'avion, soir",
            basse(30.4, -4.6, 6.3835e6, 82.0, 60.0),
            date(2026, 6, 21, 14, 0),
        ),
        // Des nappes minces l'une derrière l'autre : la lumière d'un point ne doit pas se prendre dans l'air qui les sépare.
        (
            "sous des altocumulus",
            basse(-28.5, 49.5, 6.367272e6, 108.0, 60.0),
            date(2026, 10, 2, 15, 0),
        ),
    ];
    let mut fautes = Vec::new();
    let combien = if b.lent() { 1 } else { vues.len() };
    for (i, (nom, p, t)) in vues.into_iter().take(combien).enumerate() {
        let c = b.cliche(&p, t);
        let vite = b.rendre(&c).0;
        b.moteur.effets.pas_nuages = b.dense();
        let dense = b.rendre(&c).0;
        // Une fissure ne fait qu'un ou deux points de large : elle se perd dans un carré.
        let blanc = dense.iter().fold(0.0f32, |a, x| a.max(x[1]));
        let perdus = vite
            .iter()
            .zip(&dense)
            .filter(|(x, y)| (x[1] - y[1]).abs() > 0.25 * blanc)
            .count();
        let perdus = perdus as f64 / dense.len() as f64;
        let (vite, dense) = (carres(&vite), carres(&dense));
        // Témoin fautif : si peu de pas que des nuages manquent.
        b.moteur.effets.pas_nuages = 5;
        let trop_peu = carres(&b.rendre(&c).0);
        b.moteur.effets = depart;
        let clair = dense.iter().fold(0.0f64, |a, &x| a.max(x));
        let ecart = |a: &[f64]| {
            let e: Vec<f64> = a.iter().zip(&dense).map(|(x, y)| (x - y).abs() / clair).collect();
            (
                e.iter().sum::<f64>() / e.len() as f64,
                e.iter().fold(0.0f64, |a, &x| a.max(x)),
            )
        };
        let (ici, faux) = (ecart(&vite), ecart(&trop_peu));
        println!(
            "{nom} : écart moyen {:.4}, pire carré {:.3}, points faux {perdus:.5} ; cinq pas {:.4} et {:.3}",
            ici.0, ici.1, faux.0, faux.1
        );
        // Vingt fois plus de pas, et vingt fois plus courts : la référence est bien plus fine que l'image.
        // Le témoin à cinq pas ne change que la marche lointaine. De près, l'ancien mélange du vide sûr et de la distance au
        // bord faussait de 0,0004 à 0,0007 des points.
        let temoin = if i >= 3 {
            perdus > 2.0e-4
        } else {
            faux.1 < 2.0 * ici.1
        };
        if ici.0 > 0.015 || ici.1 > 0.12 || temoin {
            fautes.push((nom, ici, faux, perdus));
        }
    }
    b.gpu = grossiers;
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// De 36 000 à 100 km d'altitude, chaque image ressemble à la précédente agrandie : ni nappe, ni volume, ni niveau de carte
/// ne se voit apparaître.
#[test]
fn la_descente_n_a_pas_de_saut() {
    const PART: f64 = 0.97;
    let mut b = banc();
    let depart = b.moteur.effets;
    // Au plus court, la seule bande où le volume remplace la nappe.
    let (haut, bas) = if b.lent() { (1.35e6, 8.0e5) } else { (3.6e7, 1.0e5) };
    let t = date(2026, 6, 21, 9, 0);
    let (l, h) = (TAILLE.0 as usize, TAILLE.1 as usize);
    let descendre = |b: &mut Banc, plate_a: Option<usize>| {
        let mut avant: Option<Vec<[f32; 3]>> = None;
        let mut ecarts = Vec::new();
        let mut altitude = haut;
        for i in 0.. {
            if altitude < bas {
                break;
            }
            let mut p = point("terre", "terre", (30.0, -5.0), 6.378e6 + altitude, 30.0);
            p.solidaire = true;
            let c = b.cliche(&p, t);
            // Témoin fautif : le volume remplace la nappe d'un coup, sans fondu ni accord.
            b.moteur.effets.pas_nuages = if plate_a.is_some_and(|n| i < n) {
                0
            } else {
                depart.pas_nuages
            };
            let ici = b.suivre(&c, i == 0).0;
            if let Some(a) = &avant {
                // L'image d'avant, agrandie autour du centre, par carrés : le détail nouveau s'y moyenne.
                let lire = |x: f64, y: f64| {
                    let (u, v) = (
                        (x - l as f64 / 2.0) * PART + l as f64 / 2.0 - 0.5,
                        (y - h as f64 / 2.0) * PART + h as f64 / 2.0 - 0.5,
                    );
                    let (i, j) = (u.floor(), v.floor());
                    let k = |di: usize, dj: usize| f64::from(a[(j as usize + dj) * l + i as usize + di][1]);
                    let (fu, fv) = (u - i, v - j);
                    (k(0, 0) * (1.0 - fu) + k(1, 0) * fu) * (1.0 - fv)
                        + (k(0, 1) * (1.0 - fu) + k(1, 1) * fu) * fv
                };
                let (mut somme, mut n) = (0.0, 0.0);
                // Au centre, loin du limbe : la surface y est presque plane.
                for cy in (h / 2 - 40..h / 2 + 40).step_by(10) {
                    for cx in (l / 2 - 40..l / 2 + 40).step_by(10) {
                        let (mut x0, mut x1) = (0.0, 0.0);
                        for y in cy..cy + 10 {
                            for x in cx..cx + 10 {
                                x0 += lire(x as f64 + 0.5, y as f64 + 0.5);
                                x1 += f64::from(ici[y * l + x][1]);
                            }
                        }
                        somme += (x1 - x0).abs();
                        n += 0.5 * (x0 + x1);
                    }
                }
                ecarts.push((somme / n, altitude));
            }
            avant = Some(ici);
            altitude *= PART;
        }
        b.moteur.effets = depart;
        ecarts
    };
    let ecarts = descendre(&mut b, None);
    let mut tri: Vec<f64> = ecarts.iter().map(|e| e.0).collect();
    tri.sort_by(f64::total_cmp);
    let (median, pire) = (
        tri[tri.len() / 2],
        ecarts
            .iter()
            .fold((0.0, 0.0), |a, &e| if e.0 > a.0 { e } else { a }),
    );
    // Vers 1 000 km.
    let bascule = ecarts.iter().position(|e| e.1 < 1.0e6).unwrap();
    let faux = descendre(&mut b, Some(bascule));
    let saut = faux
        .iter()
        .fold((0.0, 0.0), |a, &e| if e.0 > a.0 { e } else { a });
    println!(
        "{} images : écart médian {median:.4}, pire {:.4} à {:.0} km ; bascule brusque {:.4} à {:.0} km",
        ecarts.len() + 1,
        pire.0,
        pire.1 / 1e3,
        saut.0,
        saut.1 / 1e3
    );
    for g in ecarts.chunks(12) {
        println!(
            "{:>8.0} km  {}",
            g[0].1 / 1e3,
            g.iter().map(|e| format!("{:.3} ", e.0)).collect::<String>()
        );
    }
    // En rendu logiciel, la descente est trop courte pour que l'accumulation se pose.
    let borne = if b.lent() { 0.035 } else { 0.025 };
    assert!(pire.0 < borne, "{pire:?}");
    assert!(saut.0 > 3.0 * pire.0, "{saut:?}");
}

/// Au-dessus, dans et sous les nuages : le ciel est là, un nuage épais cache le Soleil, et passer une limite de calcul
/// (sommet des nuages, sommet de l'air) ne se voit pas.
#[test]
fn le_ciel_tient_du_sol_a_l_orbite() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let ici = |lon, lat, altitude: f64, haut: f64, champ| {
        // Rayon de l'ellipsoïde à cette latitude, au mètre près ou presque.
        let s = kerr_mesures::math::sin(f64::to_radians(lat));
        let mut p = point(
            "terre",
            "terre",
            (lon, lat),
            6_378_137.0 - 21_385.0 * s * s + altitude,
            champ,
        );
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(haut);
        p
    };
    let moyenne = |l: &[[f32; 3]]| l.iter().map(|x| f64::from(x[1])).sum::<f64>() / l.len() as f64;
    // Limites : deux images à une altitude presque égale se ressemblent, à toute altitude et dans toute direction.
    let t = date(2026, 6, 21, 8, 0);
    let mut fautes = Vec::new();
    let (regards, pas) = if b.lent() {
        (&[100.0][..], 2.3)
    } else {
        (&[70.0, 100.0, 170.0][..], 1.12)
    };
    for &haut in regards {
        let mut pire = (0.0, 0.0);
        let mut altitude = 300.0;
        while altitude < 2.0e5 {
            let mut images = Vec::new();
            // Un mètre et demi de plus au ras d'un nuage le cache déjà davantage : l'écart reste sous le mètre.
            for h in [altitude, altitude * 1.0001] {
                let c = b.cliche(&ici(30.0, -5.0, h, haut, 70.0), t);
                let l = b.rendre(&c).0;
                assert!(
                    l.iter().flatten().all(|v| v.is_finite() && *v >= 0.0),
                    "{h} m, {haut}°"
                );
                // Une image noire se ressemble toujours.
                assert!(moyenne(&l) > 0.0, "{h} m, {haut}° : image noire");
                images.push((l, b.moteur.exposition(&b.p).unwrap().0));
            }
            let [(la, ea), (lb, eb)] = &images[..] else {
                unreachable!()
            };
            // Dans un ciel presque noir, une étoile écrêtée pèse plus que tout le reste et vaut ce que permet l'exposition : on
            // coupe le millième le plus brillant, au même niveau dans les deux images.
            let sommet = |l: &[[f32; 3]]| {
                let mut v: Vec<f32> = l.iter().map(|x| x[1]).collect();
                v.sort_by(f32::total_cmp);
                v[v.len() - 1 - v.len() / 1000]
            };
            let plafond = sommet(la).min(sommet(lb));
            let coupe = |l: &[[f32; 3]]| l.iter().map(|x| f64::from(x[1].min(plafond))).sum::<f64>();
            let e = (coupe(lb) / coupe(la) - 1.0).abs();
            // L'œil met près d'une seconde à suivre : un petit écart d'exposition ne se voit pas, un saut si.
            assert!(
                (eb / ea).ln().abs() < 0.1,
                "{altitude} m, {haut}° : exposition {ea} puis {eb}"
            );
            if e > pire.0 {
                pire = (e, altitude);
            }
            altitude *= pas;
        }
        println!(
            "regard à {haut:.0}° du nadir : pire écart {:.4} vers {:.0} m",
            pire.0, pire.1
        );
        if pire.0 > 0.01 {
            fautes.push((haut, pire));
        }
    }
    // Sous un ciel couvert, vers le Soleil : un nuage épais le cache, et reste clair.
    let t = date(2026, 10, 2, 9, 0);
    let mut vers = ici(60.0, -50.0, 200.0, 0.0, 20.0);
    vers.cible = Nom::new("kerr:soleil").unwrap();
    vers.correction = -8.0;
    let c = b.cliche(&vers, t);
    let couvert = moyenne(&b.rendre(&c).0);
    b.moteur.effets.nuages = false;
    let clair = moyenne(&b.rendre(&c).0);
    b.moteur.effets = depart;
    println!("vers le Soleil : {couvert:.0} cd/m² sous les nuages, {clair:.0} sans eux");
    assert!(couvert < 0.02 * clair && couvert > 100.0);
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// En mouvement, les images réunies montrent les mêmes nuages qu'à l'arrêt, sans traînée ni scintillement.
#[test]
fn les_nuages_tiennent_en_mouvement() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let t = date(2026, 6, 21, 6, 0);
    // Par image, en points d'image : un quart pour une orbite basse, un et demi pour un regard qui tourne vite.
    let vol = |i: f64| Point {
        longitude: Radians::depuis_degres(30.0 + 0.0045 * i),
        ..vue_des_nuages()
    };
    let regard = |i: f64| {
        let mut p = vue_des_nuages();
        p.ecart.0 = Radians::depuis_degres(0.22 * (i - 40.0));
        p
    };
    type Trajet<'a> = &'a dyn Fn(f64) -> Point;
    let mut fautes = Vec::new();
    let trajets = [("orbite", &vol as Trajet<'_>), ("regard", &regard as Trajet<'_>)];
    let (combien, mailles) = if b.lent() {
        (1, &[3][..])
    } else {
        (2, &[2, 3, 4][..])
    };
    for (nom, trajet) in trajets.into_iter().take(combien) {
        for &maille in mailles {
            b.moteur.effets.maille_nuages = maille;
            let mut images = Vec::new();
            for i in 0..=40 {
                let c = b.cliche(&trajet(f64::from(i)), t);
                images.push(b.suivre(&c, i == 0).0);
            }
            let c = b.cliche(&trajet(40.0), t);
            let pose = b.rendre(&c).0;
            b.moteur.effets.maille_nuages = 1;
            b.moteur.effets.pas_nuages = b.dense();
            let dense = b.rendre(&c).0;
            // Témoin fautif : l'image vue dix pas plus tôt, comme si l'histoire ne suivait pas.
            let c = b.cliche(&trajet(30.0), t);
            let retard = b.rendre(&c).0;
            b.moteur.effets = depart;
            let clair = f64::from(dense.iter().fold(0.0f32, |a, x| a.max(x[1])));
            let ecart = |a: &[[f32; 3]], b: &[[f32; 3]]| {
                a.iter()
                    .zip(b)
                    .map(|(x, y)| f64::from((x[1] - y[1]).abs()))
                    .sum::<f64>()
                    / (a.len() as f64 * clair)
            };
            let (vif, fixe, faux) = (
                ecart(&images[40], &dense),
                ecart(&pose, &dense),
                ecart(&retard, &dense),
            );
            println!("{nom}, maille {maille} : en mouvement {vif:.4}, posé {fixe:.4}, en retard {faux:.4}");
            if vif > 2.0 * fixe + 0.01 || faux < 1.5 * vif {
                fautes.push((nom, maille, vif, fixe, faux));
            }
        }
    }
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Au Soleil bas, une ombre traverse des dizaines de kilomètres de nuages avant de toucher le sol. Un trajet coupé trop tôt
/// y laissait des trous de lumière.
#[test]
fn les_ombres_vont_au_bout_au_soleil_bas() {
    let mut b = banc();
    // Le calcul de référence fait 400 pas partout : en rendu logiciel, une image plus petite plutôt que moins de pas.
    let image = if b.lent() { &b.vignette } else { &b.image }.clone();
    let depart = b.moteur.effets;
    let mut p = point("terre", "terre", (31.2, -4.6), 6.3793e6, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(62.0);
    let c = b.cliche(&p, date(2026, 6, 21, 14, 45));
    let vite = b.dessiner(&c, true, &image).0;
    b.moteur.effets.pas_nuages = 400;
    let dense = b.dessiner(&c, true, &image).0;
    b.moteur.effets.ombres_nuages = false;
    let sans = b.dessiner(&c, true, &image).0;
    b.moteur.effets = depart;
    // Le sol est sombre : chaque point se compare à lui-même.
    let faux = |a: &[[f32; 3]]| {
        let combien = a
            .iter()
            .zip(&dense)
            .filter(|(x, y)| (x[1] / y[1] - 1.0).abs() > 0.15);
        combien.count() as f64 / dense.len() as f64
    };
    let (ici, sans) = (faux(&vite), faux(&sans));
    println!("ombres au Soleil bas : {ici:.4} de points faux ; sans ombre {sans:.3}");
    assert!(ici < 0.01 && sans > 0.1, "{ici}, {sans}");
}

/// Une trouée d'un point ou deux entre deux nuages, à l'horizon, garde la lumière du ciel. Ramener vers le voisinage la
/// transparence sans la lumière en faisait un point noir.
#[test]
fn aucune_trouee_ne_devient_noire() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut p = point("terre", "terre", (30.4, -4.6), 6.3835e6, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(82.0);
    let c = b.cliche(&p, date(2026, 6, 21, 14, 0));
    let reunies = b.rendre(&c).0;
    b.moteur.effets.maille_nuages = 1;
    let pleine = b.rendre(&c).0;
    b.moteur.effets = depart;
    let (l, h) = (TAILLE.0 as usize, TAILLE.1 as usize);
    let mut noirs = 0;
    for y in 1..h - 1 {
        for x in 1..l - 1 {
            let autour = (0..9).map(|k| pleine[(y + k / 3 - 1) * l + x + k % 3 - 1][1]);
            let plus_sombre = autour.fold(f32::MAX, f32::min);
            // Un bord de flocon isolé tombe à 0,58 : le défaut, lui, rendait un point presque sans lumière.
            noirs += usize::from(reunies[y * l + x][1] < 0.5 * plus_sombre);
        }
    }
    println!("points noirs : {noirs}");
    assert!(
        noirs == 0,
        "{noirs} points plus sombres que tout ce qui les entoure"
    );
}

/// Sous un ciel couvert, l'air placé devant les nuages ne reçoit plus le Soleil : aucune lueur ne le trahit. Au-dessus de la
/// couche, il en reçoit autant qu'avant.
#[test]
fn l_air_est_a_l_ombre_sous_les_nuages() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut p = point("terre", "terre", (100.0, -47.0), 6.366932e6, 75.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(115.0);
    let t = date(2026, 6, 21, 5, 20);
    // Médiane : le disque du Soleil, écrêté selon l'exposition, fausserait une moyenne.
    let mut mediane = |b: &mut Banc, altitude: f64, ombres: bool| {
        p.distance = Metres(6.366932e6 + altitude);
        let c = b.cliche(&p, t);
        b.moteur.effets.ombres_air = ombres;
        let l = b.rendre(&c).0;
        b.moteur.effets = depart;
        let mut l: Vec<f64> = l.iter().map(|p| f64::from(p[1])).collect();
        l.sort_by(f64::total_cmp);
        l[l.len() / 2]
    };
    let dessous = mediane(&mut b, 0.0, true) / mediane(&mut b, 0.0, false);
    let dessus = mediane(&mut b, 19_000.0, true) / mediane(&mut b, 19_000.0, false);
    println!("lumière de l'air avec l'ombre des nuages : {dessous:.3} dessous, {dessus:.4} dessus");
    assert!(
        dessous < 0.8 && (dessus - 1.0).abs() < 0.005,
        "{dessous}, {dessus}"
    );
}

/// Des nuages épars laissent passer des rayons : l'air perd une part de Soleil, pas tout. Relue dans la lumière moyenne des volumes, une
/// case à demi couverte passait pour un voile, et le ciel s'assombrissait partout à la fois.
#[test]
fn des_nuages_epars_laissent_des_rayons() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let ancienne = b.nuages_fins();
    let mut p = point("terre", "terre", (31.2, -4.6), 6.3793e6, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(92.0);
    p.cap = Radians::depuis_degres(300.0);
    let c = b.cliche(&p, date(2026, 6, 21, 14, 45));
    let mut air = |ombres: bool| {
        b.moteur.effets.ombres_air = ombres;
        let l = b.rendre(&c).0;
        b.moteur.effets = depart;
        l
    };
    let (avec, sans) = (air(true), air(false));
    b.gpu = ancienne;
    let mut parts: Vec<f64> = avec
        .iter()
        .zip(&sans)
        .map(|(a, s)| f64::from(a[1]) / f64::from(s[1]).max(1.0e-9))
        .collect();
    parts.sort_by(f64::total_cmp);
    let a = |q: f64| parts[(q * (parts.len() - 1) as f64) as usize];
    println!(
        "part de lumière gardée : {:.3}, {:.3}, {:.3}",
        a(0.1),
        a(0.5),
        a(0.9)
    );
    assert!(a(0.5) > 0.92 && a(0.1) < 0.95, "{:.3}, {:.3}", a(0.1), a(0.5));
}

/// Au-dessus des nuages de Toulon, le soir, face à l'ouest : la mer, l'horizon, et à droite un grand nuage qui passe devant lui.
fn au_dessus_des_nuages() -> Point {
    let mut p = point("terre", "terre", (5.93, 43.0), 6_377_195.6, 50.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(83.0);
    p.cap = Radians::depuis_degres(295.0);
    p
}

/// L'air placé devant un nuage s'arrête à ce nuage. Au-dessus de l'horizon c'était vrai. Au-dessous, il allait jusqu'à l'altitude
/// moyenne des nuages, cent kilomètres plus loin : une ligne droite et bleue coupait le nuage.
#[test]
fn l_horizon_ne_coupe_pas_un_nuage() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let ancienne = b.nuages_fins();
    let c = b.cliche(&au_dessus_des_nuages(), date(2026, 6, 21, 18, 15));
    let avec = b.rendre(&c).0;
    b.moteur.effets.air = false;
    let sans = b.rendre(&c).0;
    b.moteur.effets = depart;
    b.gpu = ancienne;
    let l = TAILLE.0 as usize;
    let bleu = |i: &Vec<[f32; 3]>, y: usize| {
        let mut parts: Vec<f64> = (l * 7 / 10..l * 9 / 10)
            .map(|x| f64::from(i[y * l + x][2] / i[y * l + x][0]))
            .collect();
        parts.sort_by(f64::total_cmp);
        parts[parts.len() / 2]
    };
    // Ce que l'air ajoute de bleu au nuage, ligne par ligne, de part et d'autre de l'horizon.
    let ajoute: Vec<f64> = (105..130).map(|y| bleu(&avec, y) / bleu(&sans, y)).collect();
    let saut = ajoute.windows(2).map(|a| (a[1] - a[0]).abs()).fold(0.0, f64::max);
    println!("plus grand saut de bleu d'une ligne à l'autre : {saut:.3}");
    assert!(saut < 0.05, "{saut} {ajoute:.3?}");
}

/// Au-delà de quarante-six kilomètres aussi, des nuages épars laissent passer des rayons. Relue dans la lumière moyenne des volumes, leur
/// ombre retirait à l'air lointain quatre dixièmes de sa lumière, et la mer finissait par un trait sombre.
#[test]
fn au_loin_aussi_les_nuages_laissent_des_rayons() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let ancienne = b.nuages_fins();
    let c = b.cliche(&au_dessus_des_nuages(), date(2026, 6, 21, 18, 15));
    let avec = b.rendre(&c).0;
    b.moteur.effets.ombres_air = false;
    let sans = b.rendre(&c).0;
    b.moteur.effets = depart;
    b.gpu = ancienne;
    let l = TAILLE.0 as usize;
    let garde = |y: usize| {
        let s = |i: &Vec<[f32; 3]>| {
            (l / 20..l * 2 / 5)
                .map(|x| f64::from(i[y * l + x][1]))
                .sum::<f64>()
        };
        s(&avec) / s(&sans)
    };
    // Tout près de l'horizon, puis plus bas sur la mer.
    let loin = (112..122).map(garde).fold(1.0, f64::min);
    let mer = (122..135).map(garde).sum::<f64>() / 13.0;
    println!("part de lumière gardée : {loin:.3} à l'horizon, {mer:.3} sur la mer");
    assert!(loin > 0.67 && loin < 0.95 && mer > 0.83, "{loin:.3}, {mer:.3}");
}

/// À soixante kilomètres, l'ombre d'un nuage sur la mer n'a pas de marches. Le calcul du sol coupait le ciel en sept tranches d'altitude,
/// et chacune y posait un bord droit ; il relit maintenant la même carte que l'air.
#[test]
fn une_ombre_lointaine_n_a_pas_de_marches() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let ancienne = b.nuages_fins();
    let mut p = au_dessus_des_nuages();
    p.distance = Metres(6.3882e6);
    p.champ = Radians::depuis_degres(12.0);
    p.ecart.1 = Radians::depuis_degres(70.0);
    p.cap = Radians::depuis_degres(276.0);
    let c = b.cliche(&p, date(2026, 6, 21, 16, 0));
    b.moteur.effets.ombres_air = false;
    let avec = b.rendre(&c).0;
    b.moteur.effets.ombres_nuages = false;
    let sans = b.rendre(&c).0;
    b.moteur.effets = depart;
    b.gpu = ancienne;
    let garde: Vec<f64> = avec
        .iter()
        .zip(&sans)
        .map(|(a, s)| f64::from(a[1] / s[1].max(1.0e-9)))
        .collect();
    let l = TAILLE.0 as usize;
    // Changement d'une ligne à la suivante, là où passe un bord d'ombre.
    let mut pas: Vec<f64> = (l..garde.len())
        .map(|i| (garde[i] - garde[i - l]).abs())
        .filter(|d| *d > 0.01)
        .collect();
    pas.sort_by(f64::total_cmp);
    let fort = pas[(0.99 * (pas.len() - 1) as f64) as usize];
    let sombre = garde.iter().filter(|g| **g < 0.7).count() as f64 / garde.len() as f64;
    println!("bord le plus dur : {fort:.3} ; à l'ombre : {sombre:.3} de l'image");
    // Ombre toujours là, sans bord dur.
    assert!(fort < 0.18 && sombre > 0.04, "{fort:.3}, {sombre:.3}");
}

/// Le soir, une montagne fait de l'ombre à l'air de sa vallée. À midi, non.
#[test]
fn une_montagne_fait_de_l_ombre_dans_l_air() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut p = point("terre", "terre", (-71.0, -33.0), 6.3738e6, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(86.0);
    p.cap = Radians::depuis_degres(90.0);
    let mut garde = |heure: u8, minute: u8| {
        let c = b.cliche(&p, date(2026, 3, 20, heure, minute));
        let mut image = |ombres: bool| {
            b.moteur.effets.nuages = false;
            b.moteur.effets.ombres_air = ombres;
            let l = b.rendre(&c).0;
            b.moteur.effets = depart;
            l
        };
        let (avec, sans) = (image(true), image(false));
        let mut parts: Vec<f64> = avec
            .iter()
            .zip(&sans)
            .map(|(a, s)| f64::from(a[1]) / f64::from(s[1]).max(1.0e-9))
            .collect();
        parts.sort_by(f64::total_cmp);
        // Le vingtième de l'image le plus touché.
        parts[parts.len() / 20]
    };
    let (matin, midi) = (garde(10, 58), garde(16, 40));
    println!("air de la vallée : {matin:.4} le matin, {midi:.4} à midi");
    assert!(matin < 0.92 && midi > 0.97, "{matin}, {midi}");
}

/// La même ombre vient peu à peu quand on descend. Elle paraissait d'une image à l'autre en passant sous 60 km, et toutes les ombres des Alpes
/// s'assombrissaient d'un coup.
#[test]
fn l_ombre_des_montagnes_dans_l_air_vient_peu_a_peu() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut part = |altitude: f64| {
        let mut p = point("terre", "terre", (-71.0, -33.0), 6.3718e6 + altitude, 40.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(30.0);
        p.cap = Radians::depuis_degres(90.0);
        let c = b.cliche(&p, date(2026, 3, 20, 10, 58));
        let mut image = |ombres: bool| {
            b.moteur.effets.nuages = false;
            b.moteur.effets.ombres_air = ombres;
            let l = b.rendre(&c).0;
            b.moteur.effets = depart;
            l.iter().map(|l| f64::from(l[2])).sum::<f64>()
        };
        image(true) / image(false)
    };
    let mut altitude = 250.0e3;
    let mut parts = Vec::new();
    while altitude > 40.0e3 {
        parts.push(part(altitude));
        altitude *= 0.97;
    }
    let pire = parts.windows(2).map(|v| (v[1] - v[0]).abs()).fold(0.0, f64::max);
    let (haut, bas) = (parts[0], parts[parts.len() - 1]);
    println!("lumière gardée par l'air : {haut:.4} à 250 km, {bas:.4} à 40 km, plus fort pas {pire:.4}");
    assert!(haut > 0.9999 && bas < 0.99, "{parts:?}");
    assert!(pire < 0.2 * (haut - bas), "{parts:?}");
}

/// L'exposition locale ouvre les ombres d'un paysage sans changer l'ordre des clartés, et ne touche ni à l'espace ni à la Lune.
#[test]
fn les_ombres_s_ouvrent_sous_le_ciel_seulement() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut p = point("terre", "terre", (31.2, -4.6), 6.3793e6, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(82.0);
    let mut deux = |p: &Point| {
        let c = b.cliche(p, date(2026, 6, 21, 14, 45));
        [0.0, 1.0].map(|part| {
            b.moteur.effets.ombres_ouvertes = part;
            let i = b.rendre(&c).1;
            b.moteur.effets = depart;
            i
        })
    };
    let quantile = |i: &[u8], q: f64| {
        let mut v: Vec<u8> = i.as_chunks::<4>().0.iter().map(|p| p[1]).collect();
        v.sort_unstable();
        f64::from(v[(q * (v.len() - 1) as f64) as usize])
    };
    let [photo, oeil] = deux(&p);
    let (sombres, clairs) = (
        quantile(&oeil, 0.1) - quantile(&photo, 0.1),
        quantile(&oeil, 0.9) - quantile(&photo, 0.9),
    );
    println!("ombres {sombres:+} niveaux, clairs {clairs:+}");
    assert!(sombres > 6.0 && clairs.abs() < 25.0, "{sombres}, {clairs}");
    for loin in [
        point("terre", "terre", (15.0, 15.0), 1.3e7, 60.0),
        point("lune", "lune", (-10.0, -30.0), 2.6e6, 60.0),
    ] {
        let [photo, oeil] = deux(&loin);
        let pire = photo.iter().zip(&oeil).map(|(a, b)| a.abs_diff(*b)).max();
        assert!(pire <= Some(1), "vue de l'espace changée : {pire:?} niveaux");
    }
}

/// Dans un ciel sombre, l'éclat du Soleil baisse sans cesse en s'éloignant de lui. L'exposition locale classait chaque point avec cet éclat,
/// mais le comptait sans : un disque gris à bord net entourait le Soleil.
#[test]
fn l_eclat_du_soleil_n_a_pas_de_bord() {
    let mut b = banc();
    let depart = b.moteur.effets;
    b.moteur.effets.ombres_ouvertes = Effets::default().ombres_ouvertes;
    let mut pire = (0.0, 0.0);
    // Assez grossi pour que le Soleil soit un disque : plus petit, il se dessine avec les étoiles, après la mesure de la lumière.
    for (altitude, champ) in [12.0e3, 20.0e3, 30.0e3]
        .into_iter()
        .flat_map(|a| [(a, 12.0), (a, 18.0)])
    {
        let mut p = point("terre", "soleil", (7.27, 43.5), 6_368_000.0 + altitude, champ);
        p.solidaire = true;
        let c = b.cliche(&p, date(2026, 6, 21, 9, 0));
        let image = b.rendre(&c).1;
        // Clarté moyenne de chaque anneau autour du centre.
        let mut anneaux = vec![(0.0, 0.0); 120];
        for (i, v) in image.as_chunks::<4>().0.iter().enumerate() {
            let x = (i % TAILLE.0 as usize) as f64 - 239.5;
            let y = (i / TAILLE.0 as usize) as f64 - 134.5;
            if let Some(a) = anneaux.get_mut(kerr_mesures::math::hypot(x, y) as usize) {
                *a = (a.0 + f64::from(v[1]), a.1 + 1.0);
            }
        }
        let mut bas = 255.0_f64;
        for (r, a) in anneaux.iter().enumerate() {
            let clarte = a.0 / a.1;
            bas = bas.min(clarte);
            if clarte - bas > pire.0 {
                pire = (clarte - bas, r as f64);
            }
        }
    }
    b.moteur.effets = depart;
    println!(
        "remontée la plus forte en s'éloignant du Soleil : {:.1} niveaux à {} points",
        pire.0, pire.1
    );
    assert!(pire.0 < 3.0, "{pire:?}");
}

/// La lumière du sol traverse un nuage épais en désordre : à quelques kilomètres au-dessus, on n'en lit plus le dessin. Le même lieu, sol clair
/// puis sol noir : sous une couverture, la différence ne doit presque plus se voir. Les quais de Toulon se lisaient à travers une nappe.
#[test]
fn un_nuage_epais_cache_le_dessin_du_sol() {
    let mut verrou = banc();
    let b = &mut *verrou;
    let lieu = (5.93, 43.11);
    let (lon, lat) = (f64::to_radians(lieu.0), f64::to_radians(lieu.1));
    let d = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
    let archives = Archives {
        tables: [("fin/terre-jour.ktui".to_owned(), table_de_lieu(d, 4, 7))].into(),
        pile: 64,
    };
    let mut p = point("terre", "terre", lieu, 6.3932e6, 50.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 6, 21, 9, 0));
    let mut voir = |gris: u8| {
        let tuile = Image {
            largeur: GRAND,
            hauteur: GRAND,
            canaux: Canaux::Rgba,
            octets: [gris, gris, gris, 255].repeat(GRAND * GRAND),
        };
        let tuile = Tuile::Texture(comprimer_tuile(tuile, Codage::Srgb, NIVEAUX));
        let ancienne = b.nuages_fins_et(&archives);
        loop {
            let demandes = b.gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                b.gpu.poser(&b.p, d.carte, d.cle, Some(&tuile));
            }
        }
        let deux = [false, true].map(|nuages| {
            b.moteur.effets.nuages = nuages;
            // Le temps que les tuiles paraissent.
            for i in 0..3 {
                let demande = Demande {
                    cliche: &c,
                    vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
                    taille: TAILLE,
                    dt: Duration::from_secs(1),
                    coupe: i == 0,
                };
                b.moteur.dessiner(&b.p, &mut b.gpu, &demande).unwrap();
            }
            b.rendre(&c).0
        });
        b.gpu = ancienne;
        deux
    };
    let (blanc, noir) = (voir(200), voir(20));
    let ecart = |k: usize, i: usize| f64::from(blanc[k][i][1] - noir[k][i][1]);
    let mut parts: Vec<f64> = (0..blanc[0].len())
        .map(|i| ecart(1, i) / ecart(0, i).max(1e-3))
        .collect();
    parts.sort_by(f64::total_cmp);
    let q = |q: f64| parts[(q * (parts.len() - 1) as f64) as usize];
    println!(
        "part du dessin du sol qui se voit : {:.4} au quart, {:.4} à la moitié, {:.3} au plus",
        q(0.25),
        q(0.5),
        q(1.0)
    );
    // Dans une trouée, le sol se voit.
    assert!(q(0.5) < 0.02 && q(1.0) > 0.5, "{} {}", q(0.5), q(1.0));
}

/// Juste après une coupe, chaque point des nuages n'a que quelques tirages. Une trame de points s'y voyait pendant deux secondes.
#[test]
fn les_nuages_naissent_sans_trame() {
    let mut b = banc();
    let ancienne = b.nuages_fins();
    let mut p = point("terre", "terre", (5.93, 43.11), 6.3859e6, 50.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 6, 21, 9, 0));
    let neuve = b.rendre(&c).0;
    let mut posee = Vec::new();
    for _ in 0..if b.lent() { 32 } else { 600 } {
        posee = b.suivre(&c, false).0;
    }
    b.gpu = ancienne;
    let large = TAILLE.0 as usize;
    // Ce qui change d'un point au suivant et n'est pas dans l'image posée.
    let ecart: Vec<f64> = neuve
        .iter()
        .zip(&posee)
        .map(|(a, b)| f64::from(a[1] - b[1]))
        .collect();
    let (mut trame, mut n) = (0.0, 0.0);
    for y in 1..TAILLE.1 as usize - 1 {
        for x in 1..large - 1 {
            let moyenne: f64 = (0..9)
                .map(|k| ecart[(y + k / 3 - 1) * large + x + k % 3 - 1])
                .sum::<f64>()
                / 9.0;
            let d = ecart[y * large + x] - moyenne;
            trame += d * d;
            n += 1.0;
        }
    }
    let clair = posee.iter().map(|x| f64::from(x[1])).sum::<f64>() / posee.len() as f64;
    let trame = f64::sqrt(trame / n) / clair;
    println!(
        "trame après une coupe : {:.2} % de la clarté moyenne",
        100.0 * trame
    );
    assert!(trame < 0.045, "{trame}");
}

/// De loin une nappe, de près un volume : au raccord, la même lumière. Le fondu cacherait sinon un changement d'éclat.
#[test]
fn nappe_et_volume_ont_le_meme_eclat() {
    let mut b = banc();
    let depart = b.moteur.effets;
    let mut fautes = Vec::new();
    let combien = if b.lent() { 2 } else { 4 };
    for (nom, lon, lat, h) in [
        ("Atlantique, midi", -30.0, 5.0, 14),
        ("Atlantique, matin", -20.0, 30.0, 9),
        ("Afrique, matin", 15.0, 0.0, 16),
        ("océan Austral", 60.0, -50.0, 9),
    ]
    .into_iter()
    .take(combien)
    {
        // 1,8 kilomètre par point : le volume encore seul.
        let mut p = point("terre", "terre", (lon, lat), 6.378e6 + 1.0e6, 27.0);
        p.solidaire = true;
        let c = b.cliche(&p, date(2026, 10, 2, h, 0));
        let moyenne = |l: &[[f32; 3]]| l.iter().map(|p| f64::from(p[1])).sum::<f64>() / l.len() as f64;
        let volume = b.rendre(&c).0;
        b.moteur.effets.pas_nuages = 0;
        let nappe = b.rendre(&c).0;
        b.moteur.effets.pas_nuages = b.dense();
        let dense = moyenne(&b.rendre(&c).0);
        b.moteur.effets.nuages = false;
        let sol = moyenne(&b.rendre(&c).0);
        b.moteur.effets = depart;
        let (v, n) = (moyenne(&volume), moyenne(&nappe));
        println!(
            "{nom} : volume {v:.0}, dense {dense:.0}, nappe {n:.0}, sans nuage {sol:.0} cd/m², rapport {:.3}",
            n / v
        );
        if (n / v - 1.0).abs() > 0.12 {
            fautes.push((nom, n / v));
        }
    }
    assert!(fautes.is_empty(), "{fautes:?}");
}

#[test]
fn un_ecart_d_image_est_vu() {
    let a = vec![100u8; 4000];
    let mut b = a.clone();
    assert_eq!(comparer(&a, &b), (0.0, 0.0));
    b[..80].fill(120);
    let (moyenne, loin) = comparer(&a, &b);
    assert!(
        (moyenne - 0.4).abs() < 1e-9 && (loin - 0.02).abs() < 1e-9,
        "{moyenne} {loin}"
    );
}

/// Direction du centre d'un point d'une tuile, écrite depuis la convention des cartes en cube de WebGPU.
fn direction_de_tuile(c: Cle, x: f64, y: f64) -> Vec3 {
    let n = f64::from(1u32 << c.niveau);
    let s = 2.0 * (f64::from(c.colonne) + x) / n - 1.0;
    let t = 2.0 * (f64::from(c.ligne) + y) / n - 1.0;
    let v = match c.face {
        0 => Vec3::new(1.0, -t, -s),
        1 => Vec3::new(-1.0, -t, s),
        2 => Vec3::new(s, 1.0, t),
        3 => Vec3::new(s, -1.0, -t),
        4 => Vec3::new(s, -t, 1.0),
        _ => Vec3::new(-s, -t, -1.0),
    };
    v.unitaire().unwrap()
}

/// Mire : la couleur d'un lieu dit où il est. Un point mal rangé, une face tournée ou une marge fausse se voient.
fn couleur_de_mire(d: Vec3) -> [f64; 3] {
    // Des teintes qu'un sol lunaire peut avoir : le moteur corrige les autres.
    let [r, g, b] = [d.x, d.y, d.z].map(|v| 0.5 + 0.5 * sin(8.0 * v));
    let g = 0.35 + 0.35 * g;
    [g * (1.01 + 0.23 * r), g, g * (0.76 + 0.23 * b)]
}

fn tuile_de_mire(cle: Cle, tournee: bool) -> Tuile {
    let mut octets = Vec::with_capacity(GRAND * GRAND * 4);
    for y in 0..GRAND {
        for x in 0..GRAND {
            let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
            let (u, v) = if tournee {
                (place(y), place(x))
            } else {
                (place(x), place(y))
            };
            octets.extend(couleur_de_mire(direction_de_tuile(cle, u, v)).map(|c| (c * 255.0).round() as u8));
            octets.push(255);
        }
    }
    let image = Image {
        largeur: GRAND,
        hauteur: GRAND,
        canaux: Canaux::Rgba,
        octets,
    };
    Tuile::Texture(comprimer_tuile(image, Codage::Lineaire, NIVEAUX))
}

/// Archive fictive où toutes les tuiles des niveaux 3 et 4 existent.
fn table_pleine() -> Arc<Table> {
    let n = 6 * (64 + 256);
    let mut o = b"KTUI".to_vec();
    for m in [1, COTE as u32, MARGE as u32, 3, 2] {
        o.extend(m.to_le_bytes());
    }
    let debut = (24 + n * 12) as u64;
    for i in 0..n as u64 {
        o.extend((debut + i).to_le_bytes());
        o.extend(1u32.to_le_bytes());
    }
    o.resize(o.len() + n, 0);
    Arc::new(Table::lire("mire", &o[..], o.len() as u64).unwrap())
}

/// Pire écart entre la couleur lue au centre de l'image et celle du lieu, sur des lieux des six faces.
fn pire_ecart_de_mire(b: &mut Banc, tournee: bool) -> (f64, [usize; 6]) {
    let archives = Archives {
        tables: [("fin/lune-couleur.ktui".to_owned(), table_pleine())].into(),
        pile: 64,
    };
    let mire = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let vraie = std::mem::replace(&mut b.gpu, mire);
    let (mut pire, mut faces) = (0f64, [0; 6]);
    // Suite fixe et mêlée : six lieux par face, chacun un jour de décembre où le Soleil l'éclaire.
    let mut x = 0.5f64;
    let mut suivant = || {
        x = (x * 9301.0 + 0.492_97).fract();
        x
    };
    for i in 0..36 {
        let face = Cle {
            face: i % 6,
            niveau: 0,
            colonne: 0,
            ligne: 0,
        };
        let lieu = direction_de_tuile(face, suivant(), suivant());
        let degres = (atan2(lieu.y, lieu.x).to_degrees(), asin(lieu.z).to_degrees());
        let mut p = point("lune", "lune", degres, 1.7374e6 + 1.5e5 + 3e5 * suivant(), 20.0);
        p.solidaire = true;
        let Some(c) = (1..=29)
            .map(|jour| b.cliche(&p, date(2026, 12, jour, 0, 0)))
            .find(|c| eclairement_lunaire(c, lieu) > 0.3)
        else {
            // Trop près d'un pôle : le Soleil n'y monte jamais assez.
            continue;
        };
        loop {
            let demandes = b.gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                b.gpu
                    .poser(&b.p, d.carte, d.cle, Some(&tuile_de_mire(d.cle, tournee)));
            }
        }
        let l = b.rendre(&c).0;
        // Un point voisin du centre, et le lieu exact qu'il montre.
        let n = (TAILLE.1 / 2 * TAILLE.0 + TAILLE.0 / 2) as usize;
        let vu = l[n];
        let somme: f64 = vu.iter().map(|v| f64::from(*v)).sum();
        // Un point à l'ombre d'un relief ne reçoit que le halo, mêlé des couleurs voisines.
        let moyenne = l.iter().flatten().map(|v| f64::from(*v)).sum::<f64>() / l.len() as f64;
        if somme < 0.5 * moyenne {
            continue;
        }
        let arriere = c.axes.0[2];
        let f = f64::from(TAILLE.1) * 0.5 / tan(c.champ * 0.5);
        let d = (c.axes.0[0] * (0.5 / f) - c.axes.0[1] * (0.5 / f) - arriere)
            .unitaire()
            .unwrap();
        let v = &c.corps[1];
        let k = d.scalaire(v.vers);
        let distance = k - (k * k - v.vers.scalaire(v.vers) + v.rayons.0 * v.rayons.0).sqrt();
        let lieu = v.axes.appliquer(d * distance - v.vers).unitaire().unwrap();
        let attendu = couleur_de_mire(lieu);
        // Rouge et bleu face au vert, en part de ce que la mire fait varier.
        for k in [0, 2] {
            let teinte = f64::from(vu[k]) / f64::from(vu[1]);
            pire = pire.max((teinte - attendu[k] / attendu[1]).abs() / 0.23);
        }
        faces[face.face as usize] += 1;
    }
    b.gpu = vraie;
    (pire, faces)
}

/// Sinus de la hauteur du Soleil sur un lieu de la Lune.
fn eclairement_lunaire(c: &Cliche, lieu: Vec3) -> f64 {
    let v = &c.corps[1];
    let soleil = v.axes.appliquer(v.voisins[2]).unitaire().unwrap();
    soleil.scalaire(lieu)
}

#[test]
fn chaque_tuile_est_a_sa_place() {
    let mut b = banc();
    let (pire, faces) = pire_ecart_de_mire(&mut b, false);
    assert!(faces.iter().all(|n| *n >= 4), "faces vues : {faces:?}");
    // Les codes BC7 et le halo mêlent un peu les couleurs voisines.
    println!("mire : pire écart {pire:.3}");
    assert!(pire < 0.07, "{pire}");
    // Témoin : des tuiles posées en travers sont vues.
    let (pire, _) = pire_ecart_de_mire(&mut b, true);
    println!("en travers : {pire:.3}");
    assert!(pire > 0.18, "{pire}");
}

/// Une pile plus petite que ce que la vue réclame : les lectures s'arrêtent quand elle est pleine.
#[test]
fn une_pile_trop_petite_ne_relit_pas_sans_fin() {
    let b = banc();
    let archives = Archives {
        tables: [("fin/lune-couleur.ktui".to_owned(), table_pleine())].into(),
        pile: 6,
    };
    let mut s = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let mut p = point("lune", "lune", (0.0, 0.0), 1.7374e6 + 1.5e5, 60.0);
    p.solidaire = true;
    // Deux lieux opposés, puis retour : la pile suit la vue.
    for longitude in [0.0, 180.0, 0.0] {
        p.longitude = Radians::depuis_degres(longitude);
        let c = b.cliche(&p, date(2026, 12, 23, 0, 0));
        let (mut lues, mut images) = (0, 0);
        loop {
            let demandes = s.demander(&c, TAILLE);
            images += 1;
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                lues += 1;
                s.poser(&b.p, d.carte, d.cle, Some(&tuile_de_mire(d.cle, false)));
            }
            assert!(images < 20, "{lues} tuiles lues");
        }
        assert!((1..=6).contains(&lues), "{lues}");
    }
}

/// Une tuile illisible n'est pas redemandée à chaque image, mais elle revient : un disque se remet d'une erreur.
#[test]
fn une_tuile_refusee_revient() {
    let b = banc();
    let archives = Archives {
        tables: [("fin/lune-couleur.ktui".to_owned(), table_pleine())].into(),
        pile: 64,
    };
    let mut s = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let mut p = point("lune", "lune", (0.0, 0.0), 1.7374e6 + 1.5e5, 60.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 12, 23, 0, 0));
    let mut absences = Vec::new();
    let mut refusee = None;
    let mut depuis = 0;
    for _ in 0..2_000 {
        depuis += 1;
        for d in s.demander(&c, TAILLE) {
            if *refusee.get_or_insert(d.cle) == d.cle && absences.len() < 3 {
                absences.push(depuis);
                depuis = 0;
                s.poser(&b.p, d.carte, d.cle, None);
            } else {
                s.poser(&b.p, d.carte, d.cle, Some(&tuile_de_mire(d.cle, false)));
            }
        }
    }
    assert!(
        absences.len() == 3 && absences[1] >= 60 && absences[2] > absences[1],
        "{absences:?}"
    );
    // Enfin lue, elle reste.
    assert!(s.demander(&c, TAILLE).is_empty());
}

/// Période du motif au sol [m].
const PERIODE: f64 = 48.0;

/// Couleur d'un lieu de l'équateur, d'après ses mètres vers l'est et le nord. `None` : sol uni.
fn motif(d: Vec3, origine: Option<f64>) -> [f64; 3] {
    let Some(longitude) = origine else {
        return [0.3; 3];
    };
    let r = 6_378_137.0;
    // Loin de l'origine, le compte de périodes garde sa précision : en double, un nanomètre.
    let (est, nord) = ((atan2(d.y, d.x) - longitude) * r, asin(d.z) * 6_335_439.0);
    let onde = |x: f64| 0.3 + 0.15 * sin(x / PERIODE * core::f64::consts::TAU);
    [onde(est), onde(nord), 0.3]
}

/// Lieu fin : trois tuiles sur trois autour d'un point, du niveau `premier` à `dernier`. Le quatorzième est celui du mètre sur Terre.
fn table_de_lieu(d: Vec3, premier: u8, dernier: u8) -> Arc<Table> {
    let mut cles = Vec::new();
    for niveau in premier..=dernier {
        let n = f64::from(1u32 << niveau);
        // Face +x ou +y ou −x ou −y : la même convention que `direction_de_tuile`.
        let (face, s, t) = if d.x.abs() > d.y.abs() {
            let k = d.x.signum();
            // Face +x : (1, −t, −s). Face −x : (−1, −t, s).
            (u64::from(k < 0.0), -k * d.z / d.x.abs(), -d.y / d.x.abs())
        } else {
            let k = d.y.signum();
            // Face +y : (s, 1, t). Face −y : (s, −1, −t).
            (2 + u64::from(k < 0.0), d.x / d.y.abs(), k * d.z / d.y.abs())
        };
        let place = |v: f64| ((v + 1.0) * 0.5 * n) as i64;
        for (l, c) in (-1..=1).flat_map(|l| (-1..=1).map(move |c| (l, c))) {
            let (l, c) = (place(t) + l, place(s) + c);
            if (0..n as i64).contains(&l) && (0..n as i64).contains(&c) {
                cles.push(u64::from(niveau) << 40 | face << 36 | (l as u64) << 18 | c as u64);
            }
        }
    }
    cles.sort_unstable();
    let mut o = b"KTUI".to_vec();
    for m in [
        2,
        COTE as u32,
        MARGE as u32,
        u32::from(premier),
        u32::from(dernier - premier) + 1,
        cles.len() as u32,
        0,
    ] {
        o.extend(m.to_le_bytes());
    }
    let debut = (32 + 24 * cles.len()) as u64;
    for (i, c) in cles.iter().enumerate() {
        o.extend(c.to_le_bytes());
        o.extend((debut + i as u64).to_le_bytes());
        o.extend([1u32, 0].map(u32::to_le_bytes).as_flattened());
    }
    o.resize(o.len() + cles.len(), 0);
    Arc::new(Table::lire("lieu", &o[..], o.len() as u64).unwrap())
}

fn tuile_de_motif(cle: Cle, origine: Option<f64>) -> Tuile {
    let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
    let code = |l: f64| {
        ((1.055 * kerr_mesures::math::exp(kerr_mesures::math::ln(l) / 2.4) - 0.055) * 255.0).round() as u8
    };
    let octets = (0..GRAND * GRAND)
        .flat_map(|i| {
            let [r, v, b] = motif(
                direction_de_tuile(cle, place(i % GRAND), place(i / GRAND)),
                origine,
            )
            .map(code);
            [r, v, b, 255]
        })
        .collect();
    let image = Image {
        largeur: GRAND,
        hauteur: GRAND,
        canaux: Canaux::Rgba,
        octets,
    };
    Tuile::Texture(comprimer_tuile(image, Codage::Srgb, NIVEAUX))
}

/// Le sol de la Lune se lisse dans le temps. En mouvement, chaque image reste celle qu'on dessinerait seule : ni traînée, ni éclat d'un autre
/// angle.
#[test]
fn le_sol_lisse_suit_la_camera() {
    let mut b = banc();
    b.moteur.effets = effets_de_mesure();
    let t = date(2026, 12, 18, 1, 30);
    // Près du terminateur, là où les ombres sont longues.
    let vue = |i: i32| {
        let mut p = point(
            "lune",
            "lune",
            (25.0 + 0.15 * f64::from(i), 5.0),
            1.7374e6 + 150_000.0,
            50.0,
        );
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(35.0);
        p
    };
    let pas = 14;
    for i in 0..=pas {
        let c = b.cliche(&vue(i), t);
        b.suivre(&c, i == 0);
    }
    let c = b.cliche(&vue(pas), t);
    // Un pas de plus sans bouger, pour lire la dernière image du mouvement presque telle quelle.
    let suivie = b.suivre(&c, false).0;
    let seule = b.rendre(&c).0;
    let mut fixe = Vec::new();
    for _ in 0..24 {
        fixe = b.suivre(&c, false).0;
    }
    let (l, h) = (TAILLE.0 as usize, TAILLE.1 as usize);
    // Par carrés de huit points : une traînée déplace de la lumière, un bord lissé n'en déplace pas.
    let carres = |v: &[[f32; 3]]| -> Vec<f64> {
        (0..h / 8 * (l / 8))
            .map(|k| {
                let (x, y) = (k % (l / 8) * 8, k / (l / 8) * 8);
                (0..64)
                    .map(|j| f64::from(v[(y + j / 8) * l + x + j % 8][1]))
                    .sum::<f64>()
                    / 64.0
            })
            .collect()
    };
    let ecart = |a: &[[f32; 3]], b: &[[f32; 3]]| {
        let (a, b) = (carres(a), carres(b));
        let somme: f64 = b.iter().sum();
        a.iter().zip(&b).map(|(a, b)| (a - b).abs()).sum::<f64>() / somme
    };
    let (mouvement, immobile) = (ecart(&suivie, &seule), ecart(&fixe, &seule));
    println!("écart en mouvement {mouvement:.4}, immobile {immobile:.4}");
    assert!(seule.iter().any(|x| x[1] > 0.0));
    assert!(mouvement < 0.01 && immobile < 0.01, "{mouvement} {immobile}");
}

/// Les hauteurs du sol se gardent d'une image à l'autre. Des tuiles arrivent une par une, se fondent et se remplacent : à la fin, le sol est
/// celui qu'on calcule d'un coup, toutes tuiles présentes.
#[test]
fn le_sol_garde_suit_ses_tuiles() {
    const RAYON: f64 = 1.7374e6;
    let mut verrou = banc();
    let b = &mut *verrou;
    let lieu = (3.0, 2.0);
    let (lon, lat) = (f64::to_radians(lieu.0), f64::to_radians(lieu.1));
    let relief = |cle: Cle| {
        let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
        // Chaque niveau ajoute ses propres bosses : une hauteur lue dans la mauvaise tuile se voit.
        let v = (0..GRAND * GRAND)
            .map(|i| {
                let d = direction_de_tuile(cle, place(i % GRAND), place(i / GRAND));
                let k = 40.0 * f64::from(cle.niveau);
                (9_000.0 * sin(d.y * k) * sin(d.z * k)) as i16
            })
            .collect();
        Tuile::Hauteurs(Hauteurs::new(v, 0.0, 0.25))
    };
    let d = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
    let archives = Archives {
        tables: [("fin/lune-relief.ktui".to_owned(), table_de_lieu(d, 4, 7))].into(),
        pile: 64,
    };
    // D'en haut, puis de côté, d'où l'on voit le bord des tuiles les plus fines : c'est là qu'un niveau en retard trompait le GPU.
    let vue = |b: &Banc, bord: bool| {
        let (lieu, altitude, cap) = if bord {
            ((4.45, 2.0), 3_500.0, 90.0)
        } else {
            (lieu, 40_000.0, 0.0)
        };
        let mut p = point("lune", "lune", lieu, RAYON + altitude, 60.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(55.0);
        p.cap = Radians::depuis_degres(cap);
        b.cliche(&p, date(2026, 12, 20, 1, 30))
    };
    // Le niveau 5 en dernier : une tuile qui n'a pas pu se lire revient après les plus fines, et son arrivée se voit.
    let mut voir = |une_par_une: bool, en_retard: bool| {
        let c = vue(b, en_retard);
        let mut gpu = b
            .moteur
            .atelier()
            .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
            .unwrap();
        let dessiner = |b: &mut Banc, gpu: &mut SceneGpu, dt: f64, coupe| {
            let demande = Demande {
                cliche: &c,
                vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
                taille: TAILLE,
                dt: Duration::from_secs_f64(dt),
                coupe,
            };
            b.moteur.dessiner(&b.p, gpu, &demande).unwrap();
        };
        let mut posees = 0;
        loop {
            let mut demandes = gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            demandes.sort_by_key(|d| en_retard && d.cle.niveau == 5);
            if en_retard && demandes[0].cle.niveau == 5 {
                // Les plus fines ont fini de paraître : plus rien d'autre ne fera refaire le sol.
                for _ in 0..8 {
                    dessiner(b, &mut gpu, 1.0, false);
                }
            }
            for (i, d) in demandes.into_iter().enumerate() {
                if une_par_une && i > 0 {
                    gpu.abandonner(d.carte, d.cle);
                    continue;
                }
                gpu.poser(&b.p, d.carte, d.cle, Some(&relief(d.cle)));
                posees += 1;
            }
            if une_par_une {
                dessiner(b, &mut gpu, 0.07, posees == 1);
            }
        }
        for i in 0..12 {
            dessiner(b, &mut gpu, 1.0, !une_par_une && i == 0);
        }
        // Sans les images d'avant : le sol seul, tel que ses hauteurs gardées le dessinent.
        dessiner(b, &mut gpu, 0.0, true);
        (posees, b.moteur.luminances(&b.p).unwrap())
    };
    for en_retard in [false, true] {
        let (_, neuf) = voir(false, en_retard);
        let (posees, suivi) = voir(true, en_retard);
        let autres = suivi
            .iter()
            .zip(&neuf)
            .filter(|(a, b)| (a[1] - b[1]).abs() > 0.02 * a[1].max(b[1]).max(1.0))
            .count() as f64
            / neuf.len() as f64;
        println!(
            "{posees} tuiles une par une, le niveau 5 en dernier : {en_retard}. {:.3} % des points diffèrent",
            100.0 * autres
        );
        assert!(posees >= 8 && autres < 1e-3, "{posees} tuiles, {autres}");
    }
}

/// Un lieu photographié un autre jour que la Terre entière : en descendant, sa teinte prend la place de l'autre peu à peu. Elle changeait
/// d'un coup, de quatre cinquièmes sur la neige des Alpes, à l'arrivée de sa première tuile.
#[test]
fn un_lieu_prend_sa_teinte_peu_a_peu() {
    let mut verrou = banc();
    let b = &mut *verrou;
    let (rouge, vert) = ([200, 60, 60, 255], [60, 200, 60, 255]);
    let pas = |v: &[f64]| v.windows(2).map(|v| (v[1] - v[0]).abs()).fold(0.0, f64::max);
    let change = part_de_vert_en_descendant(b, rouge, vert);
    // Deux photos de la même teinte : rien ne bouge.
    let pareil = part_de_vert_en_descendant(b, rouge, rouge);
    println!(
        "vert, de {:.3} à {:.3}, plus fort pas {:.3} ; même teinte {:.4}",
        change[0],
        change[219],
        pas(&change),
        pas(&pareil)
    );
    assert!(change[0] < 0.25 && change[219] > 0.75, "{change:?}");
    assert!(pas(&change) < 0.03, "{change:?}");
    assert!(pareil.iter().all(|v| (v - change[0]).abs() < 0.003), "{pareil:?}");
}

/// Part du vert au centre de l'image, sur 220 altitudes, quand un lieu d'une couleur est posé sur une Terre d'une autre.
fn part_de_vert_en_descendant(b: &mut Banc, terre: [u8; 4], lieu: [u8; 4]) -> Vec<f64> {
    b.moteur.effets = Effets {
        nuages: false,
        air: false,
        reflets: false,
        villes: false,
        halo: false,
        ..effets_de_mesure()
    };
    let lon = f64::to_radians(20.0);
    let d = Vec3::new(cos(lon), sin(lon), 0.0);
    let archives = Archives {
        tables: [
            ("fin/terre-jour.ktui".to_owned(), table_pleine()),
            ("fin/toulon-couleur.ktui".to_owned(), table_de_lieu(d, 5, 9)),
        ]
        .into(),
        pile: 128,
    };
    let mut gpu = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let unie = |couleur: [u8; 4]| {
        let image = Image {
            largeur: GRAND,
            hauteur: GRAND,
            canaux: Canaux::Rgba,
            octets: couleur.repeat(GRAND * GRAND),
        };
        Tuile::Texture(comprimer_tuile(image, Codage::Srgb, NIVEAUX))
    };
    let (terre, lieu) = (unie(terre), unie(lieu));
    // Un point d'image couvre d'abord 1,5 point de la Terre entière, puis 2 % de moins à chaque pas.
    let point_terre = core::f64::consts::FRAC_PI_2 * 6_378_137.0 / (COTE as f64 * 16.0);
    let demi = f64::to_radians(10.0);
    let (mut parts, mut largeur) = (Vec::new(), 1.5 * point_terre);
    for _ in 0..220 {
        largeur *= 0.98;
        let hauteur = largeur * f64::from(TAILLE.0) / 2.0 / (sin(demi) / cos(demi));
        let mut p = point("terre", "terre", (20.0, 0.0), 6_378_137.0 + hauteur, 20.0);
        p.solidaire = true;
        let c = b.cliche(&p, date(2026, 3, 21, 11, 0));
        loop {
            let demandes = gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                let tuile = if d.cle.niveau >= 5 { &lieu } else { &terre };
                gpu.poser(&b.p, d.carte, d.cle, Some(tuile));
            }
        }
        for _ in 0..3 {
            let demande = Demande {
                cliche: &c,
                vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
                taille: TAILLE,
                dt: Duration::from_secs_f64(1.0),
                coupe: false,
            };
            b.moteur.dessiner(&b.p, &mut gpu, &demande).unwrap();
        }
        let l = b.moteur.luminances(&b.p).unwrap()[(TAILLE.1 / 2 * TAILLE.0 + TAILLE.0 / 2) as usize];
        parts.push(f64::from(l[1] / (l[0] + l[1])));
    }
    b.moteur.effets = effets_de_mesure();
    parts
}

/// Une tuile plus fine paraît peu à peu par-dessus celle qu'elle remplace. Longtemps, elle repartait de la carte de base : un éclair
/// de flou à chaque niveau, quatre de suite en tournant la tête.
#[test]
fn un_fondu_part_de_la_tuile_d_avant() {
    let mut verrou = banc();
    let b = &mut *verrou;
    b.moteur.effets = Effets {
        nuages: false,
        air: false,
        reflets: false,
        villes: false,
        halo: false,
        ..effets_de_mesure()
    };
    let lon = f64::to_radians(20.0);
    let archives = Archives {
        tables: [(
            "fin/terre-jour.ktui".to_owned(),
            table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 14),
        )]
        .into(),
        pile: 128,
    };
    let mut gpu = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let unie = |couleur: [u8; 4]| {
        let image = Image {
            largeur: GRAND,
            hauteur: GRAND,
            canaux: Canaux::Rgba,
            octets: couleur.repeat(GRAND * GRAND),
        };
        Tuile::Texture(comprimer_tuile(image, Codage::Srgb, NIVEAUX))
    };
    let (large, fine) = (unie([200, 60, 60, 255]), unie([60, 200, 60, 255]));
    let mut p = point("terre", "terre", (20.0, 0.0), 6_378_137.0 + 3_000.0, 60.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 3, 21, 11, 0));
    let mut fines = Vec::new();
    loop {
        let demandes = gpu.demander(&c, TAILLE);
        if demandes.is_empty() {
            break;
        }
        for d in demandes {
            if d.cle.niveau >= 10 {
                fines.push(d);
            } else {
                gpu.poser(&b.p, d.carte, d.cle, Some(&large));
            }
        }
    }
    assert!(!fines.is_empty());
    let centre = |b: &mut Banc, gpu: &mut SceneGpu, dt: f64, coupe: bool| {
        let demande = Demande {
            cliche: &c,
            vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
            taille: TAILLE,
            dt: Duration::from_secs_f64(dt),
            coupe,
        };
        b.moteur.dessiner(&b.p, gpu, &demande).unwrap();
        b.moteur.luminances(&b.p).unwrap()[(TAILLE.1 / 2 * TAILLE.0 + TAILLE.0 / 2) as usize]
    };
    let avant = centre(b, &mut gpu, 0.0, true);
    for d in &fines {
        gpu.poser(&b.p, d.carte, d.cle, Some(&fine));
    }
    // Elles paraissent, à peine commencées.
    centre(b, &mut gpu, 0.001, false);
    let debut = centre(b, &mut gpu, 0.001, false);
    let mut apres = debut;
    for _ in 0..4 {
        apres = centre(b, &mut gpu, 1.0, false);
    }
    println!("avant {avant:?}, au début du fondu {debut:?}, après {apres:?}");
    assert!(avant[0] > 1.5 * avant[1], "{avant:?}");
    for (a, d) in avant.iter().zip(debut) {
        assert!((d - a).abs() < 0.05 * avant[0], "{avant:?} puis {debut:?}");
    }
    assert!(apres[1] > 1.5 * apres[0], "{apres:?}");
    b.moteur.effets = effets_de_mesure();
}

/// Le grain inventé vient d'un bruit périodique. Sur un sol tout à fait plat et d'une seule couleur, vu de haut, il ne se répète pas pour
/// autant d'une période à l'autre : un damier se voyait jusqu'à deux kilomètres.
#[test]
fn le_grain_du_sol_ne_se_repete_pas() {
    let mut verrou = banc();
    let b = &mut *verrou;
    b.moteur.effets = Effets {
        nuages: false,
        air: false,
        reflets: false,
        villes: false,
        halo: false,
        ..effets_de_mesure()
    };
    let lon = f64::to_radians(20.0);
    let lieu = || table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 9);
    let archives = Archives {
        tables: ["jour", "relief"]
            .map(|n| (format!("fin/terre-{n}.ktui"), lieu()))
            .into(),
        pile: 128,
    };
    let neuve = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let vraie = std::mem::replace(&mut b.gpu, neuve);
    let mut p = point("terre", "terre", (20.0, 0.0), 6_378_137.0 + 800.0, 60.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 3, 21, 8, 0));
    loop {
        let demandes = b.gpu.demander(&c, TAILLE);
        if demandes.is_empty() {
            break;
        }
        for d in demandes {
            let tuile = if d.nature == Nature::Hauteurs {
                Tuile::Hauteurs(Hauteurs::new(vec![0; GRAND * GRAND], 0.0, 1.0))
            } else {
                tuile_de_motif(d.cle, None)
            };
            b.gpu.poser(&b.p, d.carte, d.cle, Some(&tuile));
        }
    }
    let l: Vec<f64> = b.rendre(&c).0.iter().map(|p| f64::from(p[1])).collect();
    b.gpu = vraie;
    b.moteur.effets = effets_de_mesure();
    let (large, haut) = (TAILLE.0 as usize, TAILLE.1 as usize);
    let moyenne = l.iter().sum::<f64>() / l.len() as f64;
    let e: Vec<f64> = l.iter().map(|v| v / moyenne - 1.0).collect();
    let force = (e.iter().map(|v| v * v).sum::<f64>() / e.len() as f64).sqrt();
    // Une période de 150 m environ tient sur quarante à soixante points. La ressemblance de l'image avec elle-même, décalée d'autant.
    let ressemblance = |d: usize| {
        let (mut croise, mut a2, mut b2) = (0.0, 0.0, 0.0);
        for y in 0..haut {
            for x in 0..large - d {
                let (a, b) = (e[y * large + x], e[y * large + x + d]);
                croise += a * b;
                a2 += a * a;
                b2 += b * b;
            }
        }
        croise / (a2 * b2).sqrt()
    };
    let (pire, ou) = (30..80)
        .map(|d| (ressemblance(d), d))
        .fold((0.0, 0), |m, v| if v.0 > m.0 { v } else { m });
    println!("grain de {force:.3}, ressemblance {pire:.3} à {ou} points");
    assert!(force > 0.01, "aucun grain : {force}");
    assert!(pire < 0.35, "le grain se répète : {pire} à {ou} points");
}

/// Un programme plus court dessine le sol quand toutes ses tuiles sont là : il ne sait plus lire la carte de base. Au milieu d'un lieu, puis
/// à cheval sur son bord, l'image reste celle du programme entier.
#[test]
fn le_sol_couvert_garde_son_image() {
    let mut verrou = banc();
    let b = &mut *verrou;
    // Sans nuages : ils cacheraient le sol.
    b.moteur.effets.nuages = false;
    b.moteur.effets.ombres_air = false;
    let depart = b.moteur.effets;
    let lon = f64::to_radians(20.0);
    let lieu = || table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 9);
    let gris = |v: u8| {
        let image = Image {
            largeur: GRAND,
            hauteur: GRAND,
            canaux: Canaux::Gris,
            octets: vec![v; GRAND * GRAND],
        };
        Tuile::Texture(comprimer_tuile(image, Codage::Lineaire, NIVEAUX))
    };
    // Des collines de 800 m, tous les dix kilomètres : des crêtes devant d'autres sols.
    let collines = |cle: Cle| {
        let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
        let v = (0..GRAND * GRAND)
            .map(|i| {
                let d = direction_de_tuile(cle, place(i % GRAND), place(i / GRAND));
                let onde = |x: f64| sin(x * 6_378_137.0 / 1_600.0);
                (400.0 + 400.0 * onde(atan2(d.y, d.x)) * onde(asin(d.z))) as i16
            })
            .collect();
        Tuile::Hauteurs(Hauteurs::new(v, 0.0, 1.0))
    };
    let mut fautes = Vec::new();
    // Le bord du lieu : la fin d'une tuile du niveau 4, à `atan(1/2)`.
    for (nom, longitude) in [
        ("au milieu", 20.0),
        ("sur le bord", f64::to_degrees(atan2(0.5, 1.0))),
    ] {
        let archives = Archives {
            tables: ["jour", "eau", "relief"]
                .map(|n| (format!("fin/terre-{n}.ktui"), lieu()))
                .into(),
            pile: 128,
        };
        let neuve = b
            .moteur
            .atelier()
            .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
            .unwrap();
        let vraie = std::mem::replace(&mut b.gpu, neuve);
        let mut p = point("terre", "terre", (longitude, 0.0), 6_378_137.0 + 2_000.0, 40.0);
        p.solidaire = true;
        p.ecart.1 = Radians::depuis_degres(70.0);
        let c = b.cliche(&p, date(2026, 3, 21, 8, 0));
        loop {
            let demandes = b.gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                let tuile = match d.nature {
                    Nature::Hauteurs => collines(d.cle),
                    Nature::Grandeur => gris(0),
                    Nature::Couleur(_) => tuile_de_motif(d.cle, None),
                };
                b.gpu.poser(&b.p, d.carte, d.cle, Some(&tuile));
            }
        }
        // Les horizons se préparent sur plusieurs images, puis les fondus finissent.
        for _ in 0..40 {
            let demande = Demande {
                cliche: &c,
                vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
                taille: TAILLE,
                dt: Duration::from_secs(1),
                coupe: false,
            };
            b.moteur.dessiner(&b.p, &mut b.gpu, &demande).unwrap();
        }
        let court = b.rendre(&c).1;
        b.moteur.effets.air_par_point = 16;
        let entier = b.rendre(&c).1;
        b.moteur.effets = depart;
        b.gpu = vraie;
        let (ecart, loin) = comparer(&court, &entier);
        println!("{nom} : {ecart:.3} niveau, {:.3} % au-delà de 8", 100.0 * loin);
        if let Ok(d) = std::env::var("KERR_AIR") {
            for (quoi, o) in [("court", &court), ("entier", &entier)] {
                ecrire_png(
                    &std::path::Path::new(&d).join(format!("couvert-{nom}-{quoi}.png")),
                    o,
                );
            }
        }
        if ecart > 0.6 || loin > 0.008 {
            fautes.push((nom, ecart, loin));
        }
    }
    b.moteur.effets = effets_de_mesure();
    assert!(fautes.is_empty(), "{fautes:?}");
}

/// Tourner la tête au sol fait arriver des tuiles à chaque image. Préparer leurs ombres y tient dans un petit budget : la première
/// version coûtait dix fois plus, et l'image passait de 60 à 30 par seconde pendant tout le tour.
#[test]
fn les_tuiles_qui_arrivent_tiennent_dans_leur_budget() {
    let mut verrou = banc();
    let b = &mut *verrou;
    // Le rendu logiciel ne dit rien d'une durée.
    if b.lent() {
        return;
    }
    let lon = f64::to_radians(20.0);
    let lieu = || table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 14);
    let archives = Archives {
        tables: [
            ("fin/terre-jour.ktui".to_owned(), lieu()),
            ("fin/terre-relief.ktui".to_owned(), lieu()),
        ]
        .into(),
        pile: 128,
    };
    let mut gpu = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let mut p = point("terre", "terre", (20.0, 0.0), 6_378_137.0 + 3_000.0, 75.0);
    p.solidaire = true;
    let c = b.cliche(&p, date(2026, 3, 21, 7, 0));
    let bosses = |cle: Cle| {
        let v = (0..GRAND * GRAND)
            .map(|i| ((i % GRAND * 13 % 97) + (i / GRAND * 7 % 89)) as i16)
            .collect();
        (cle, Tuile::Hauteurs(Hauteurs::new(v, 0.0, 1.0)))
    };
    let mut reliefs = 0;
    loop {
        let demandes = gpu.demander(&c, TAILLE);
        if demandes.is_empty() {
            break;
        }
        for d in demandes {
            let tuile = if d.nature == Nature::Hauteurs {
                reliefs += 1;
                bosses(d.cle).1
            } else {
                tuile_de_motif(d.cle, None)
            };
            gpu.poser(&b.p, d.carte, d.cle, Some(&tuile));
        }
    }
    // Une seconde par image : chaque fondu finit avant la suivante, et il y a toujours une tuile à préparer.
    let mut durees = Vec::new();
    for _ in 0..reliefs + 20 {
        let demande = Demande {
            cliche: &c,
            vers: &b.image.create_view(&wgpu::TextureViewDescriptor::default()),
            taille: TAILLE,
            dt: Duration::from_secs(1),
            coupe: false,
        };
        b.moteur.dessiner(&b.p, &mut gpu, &demande).unwrap();
        b.p.lire_image(&b.image).unwrap();
        if let Some(d) = b.moteur.durees() {
            durees.push(d.iter().sum::<Duration>().as_secs_f64() * 1e3);
        }
    }
    if durees.len() < 30 {
        println!("ce GPU ne date pas ses passes");
        return;
    }
    let mediane = |d: &[f64]| {
        let mut d = d.to_vec();
        d.sort_by(f64::total_cmp);
        d[d.len() / 2]
    };
    // Trois par image : huit images de travail, la première encore froide.
    let arrivee = mediane(&durees[2..8]);
    let repos = mediane(&durees[durees.len() - 10..]);
    println!("{reliefs} tuiles de relief : {arrivee:.2} ms par image pendant l'arrivée, {repos:.2} au repos");
    assert!(reliefs >= 24, "{reliefs}");
    assert!(arrivee < 3.5 * repos, "{arrivee} ms contre {repos}");
}

/// Un mur de 500 m, du sud au nord, lu dans une tuile de relief, porte son ombre à la bonne distance. Le parcours entier : la
/// tuile, le maillage qui la lit, l'horizon cuit vers le Soleil, puis la lumière.
#[test]
fn l_ombre_d_un_relief_a_sa_longueur() {
    const HAUT: f64 = 500.0;
    let mut verrou = banc();
    let b = &mut *verrou;
    let effets = b.moteur.effets;
    b.moteur.effets = Effets {
        nuages: false,
        air: false,
        reflets: false,
        villes: false,
        halo: false,
        ..effets
    };
    let lon = f64::to_radians(20.0);
    let est = |d: Vec3| (atan2(d.y, d.x) - lon) * 6_378_137.0;
    // Un plateau de 200 m de large, à pic.
    let mur = |cle: Cle| {
        let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
        let v = (0..GRAND * GRAND)
            .map(|i| {
                let d = direction_de_tuile(cle, place(i % GRAND), place(i / GRAND));
                (HAUT * ((130.0 - est(d).abs()) / 30.0).clamp(0.0, 1.0)) as i16
            })
            .collect();
        Tuile::Hauteurs(Hauteurs::new(v, 0.0, 1.0))
    };
    let lieu = || table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 14);
    let archives = Archives {
        tables: [
            ("fin/terre-jour.ktui".to_owned(), lieu()),
            ("fin/terre-relief.ktui".to_owned(), lieu()),
        ]
        .into(),
        pile: 128,
    };
    let neuve = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let vraie = std::mem::replace(&mut b.gpu, neuve);
    let hauteur = 3_000.0;
    let mut p = point("terre", "terre", (20.0, 0.0), 6_378_137.0 + hauteur, 60.0);
    p.solidaire = true;
    let mut lues = 0;
    // Chaque heure recuit l'horizon de toutes les tuiles : une seule en rendu logiciel.
    for &heure in if b.lent() { &[7][..] } else { &[7, 9] } {
        let c = b.cliche(&p, date(2026, 3, 21, heure, 0));
        loop {
            let demandes = b.gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                break;
            }
            for d in demandes {
                let tuile = if d.nature == Nature::Hauteurs {
                    lues += 1;
                    mur(d.cle)
                } else {
                    tuile_de_motif(d.cle, None)
                };
                b.gpu.poser(&b.p, d.carte, d.cle, Some(&tuile));
            }
        }
        let u = |v: Vec3| v.unitaire().unwrap();
        let soleil = b.systeme.rang(&Nom::new("kerr:soleil").unwrap()).unwrap();
        let sinus = u(-c.corps[0].vers).scalaire(u(c.corps[soleil].vers));
        let longueur = HAUT * (1.0 - sinus * sinus).sqrt() / sinus;
        // Le bout de l'ombre, à l'ouest, sur la rangée du milieu.
        let (large, haut) = (TAILLE.0 as usize, TAILLE.1 as usize);
        let metres = 2.0 * hauteur * tan(f64::to_radians(30.0)) / haut as f64;
        let bout = |b: &mut Banc, ombres: bool| {
            b.moteur.effets.ombres_relief = ombres;
            let l = b.rendre(&c).0;
            let rangee = &l[haut / 2 * large..][..large];
            let clair = rangee[large - 20][1];
            rangee
                .iter()
                .position(|p| p[1] < 0.5 * clair)
                .map(|x| (large as f64 / 2.0 - x as f64) * metres)
        };
        let (vu, sans) = (bout(b, true), bout(b, false));
        let attendu = 100.0 + longueur;
        println!("{heure} h : ombre jusqu'à {vu:?} m, {attendu:.0} attendus, {sans:?} sans ombres");
        assert!(
            vu.is_some_and(|v| (v - attendu).abs() < 0.06 * attendu),
            "{vu:?} au lieu de {attendu}"
        );
        assert!(sans.is_none_or(|v| v < 200.0), "{sans:?}");
    }
    assert!(lues > 10, "{lues} tuiles de relief");
    b.gpu = vraie;
    b.moteur.effets = effets;
}

/// On se pose à hauteur d'homme sur le sol que l'on voit : relevé, cratères, blocs et ondulations compris. Le sol emplit l'image, sans
/// trou. Un mètre soixante-dix plus bas, l'œil serait dessous, et cela se voit.
#[test]
fn on_se_pose_sur_la_lune() {
    const RAYON: f64 = 1.7374e6;
    let mut verrou = banc();
    let b = &mut *verrou;
    let lieu = (3.0, 2.0);
    let (lon, lat) = (f64::to_radians(lieu.0), f64::to_radians(lieu.1));
    let relief = |cle: Cle| {
        let place = |i: usize| (i as f64 + 0.5 - MARGE as f64) / COTE as f64;
        let v = (0..GRAND * GRAND)
            .map(|i| {
                let d = direction_de_tuile(cle, place(i % GRAND), place(i / GRAND));
                (6_000.0 * sin(d.y * 60.0) * sin(d.z * 80.0)) as i16
            })
            .collect();
        // Sous le niveau de référence, comme le fond des grands bassins.
        Tuile::Hauteurs(Hauteurs::new(v, -3_000.0, 0.25))
    };
    let d = Vec3::new(cos(lat) * cos(lon), cos(lat) * sin(lon), sin(lat));
    let archives = Archives {
        tables: [("fin/lune-relief.ktui".to_owned(), table_de_lieu(d, 4, 5))].into(),
        pile: 64,
    };
    let neuve = b
        .moteur
        .atelier()
        .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
        .unwrap();
    let vraie = std::mem::replace(&mut b.gpu, neuve);
    let mut p = point("lune", "lune", lieu, RAYON + 5_000.0, 60.0);
    p.solidaire = true;
    p.ecart.1 = Radians::depuis_degres(40.0);
    let lune = b.systeme.rang(&Nom::new("kerr:lune").unwrap()).unwrap();
    // Pleine lune : le Soleil est haut sur la face visible.
    let t = date(2026, 12, 24, 1, 30);
    let mut hauteur = 0.0;
    for _ in 0..4 {
        loop {
            let c = b.cliche(&p, t);
            let demandes = b.gpu.demander(&c, TAILLE);
            if demandes.is_empty() {
                hauteur = b.gpu.survol(&c, lune).unwrap();
                break;
            }
            for d in demandes {
                b.gpu.poser(&b.p, d.carte, d.cle, Some(&relief(d.cle)));
            }
        }
        p.distance.0 -= hauteur - 1.7;
    }
    assert!((hauteur - 1.7).abs() < 0.01, "{hauteur} m");
    // Sur le relief aussi, la distance relue est la hauteur que le processeur connaît.
    b.moteur.ouvrir_canaux(&b.p, &a_la_suite).unwrap();
    for monte in [0.0, 30.0, 3_000.0] {
        let mut p = p.clone();
        p.distance.0 += monte;
        p.ecart.1 = Radians(0.0);
        let c = b.cliche(&p, t);
        b.rendre(&c);
        let r = b.moteur.relever(&b.p).unwrap().unwrap();
        let (sue, lue) = (
            b.gpu.survol(&c, lune).unwrap(),
            r.place[(TAILLE.1 / 2 * TAILLE.0 + TAILLE.0 / 2) as usize][0],
        );
        println!("hauteur {sue:.3} m, distance relue {lue:.3} m");
        // Le processeur donne le plus haut sol à un demi-mètre à la ronde, l'image celui du milieu.
        let ecart = f64::from(lue) - sue;
        assert!((-0.02..0.15 + 0.002 * sue).contains(&ecart), "{sue} {lue}");
    }
    b.moteur.fermer_canaux();
    let mut vide = |baisse: f64| {
        let mut p = p.clone();
        p.distance.0 -= baisse;
        let c = b.cliche(&p, t);
        let l = b.rendre(&c).0;
        l.iter().filter(|l| l[1] < 1.0).count() as f64 / l.len() as f64
    };
    let (pose, dessous) = (vide(0.0), vide(1.9));
    // Immobile, les prises s'ajoutent : les bords d'ombre et les cailloux perdent leur escalier, sans que la lumière change.
    let c = b.cliche(&p, t);
    let marches = |l: &[[f32; 3]]| {
        let somme: f64 = l.iter().map(|x| f64::from(x[1])).sum();
        // Un point plus clair ou plus sombre que ses deux voisins : l'escalier, pas la pente.
        let sauts: f64 = l
            .windows(3)
            .map(|x| f64::from((2.0 * x[1][1] - x[0][1] - x[2][1]).abs()))
            .sum();
        (sauts / somme, somme)
    };
    let seule = marches(&b.rendre(&c).0);
    let mut lissee = seule;
    for _ in 0..24 {
        lissee = marches(&b.suivre(&c, false).0);
    }
    println!("marches : {:.4} seule, {:.4} lissée", seule.0, lissee.0);
    println!(
        "sans sol : {:.3} % debout, {:.1} % dessous",
        100.0 * pose,
        100.0 * dessous
    );
    b.gpu = vraie;
    assert!(pose < 1e-4 && dessous > 0.1, "{pose} {dessous}");
    assert!(
        lissee.0 < 0.85 * seule.0 && (lissee.1 / seule.1 - 1.0).abs() < 0.01,
        "{seule:?} {lissee:?}"
    );
}

/// De très loin, chaque point fait son trajet dans l'air, un sur seize par image. L'air du sol gardait la distance du milieu d'un point pour
/// un rayon qui passe à côté : toutes les seize images, la mer changeait de moitié.
#[test]
fn l_air_vu_de_loin_ne_bat_pas() {
    let mut b = banc();
    b.moteur.effets.nuages = false;
    b.moteur.effets.maille_nuages = 4;
    let p = point("terre", "terre", (85.0, 5.0), 2.3e7, 35.0);
    let c = b.cliche(&p, date(2026, 10, 2, 8, 30));
    // En plus petit, la planète n'a pas ses triangles, et le défaut ne se voit pas.
    let grande = b.p.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 2 * TAILLE.0,
            height: 2 * TAILLE.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // Un point sur deux de chaque côté : l'image des autres essais.
    let mut prendre = |coupe| {
        let l = b.dessiner(&c, coupe, &grande).0;
        let large = TAILLE.0 as usize;
        carres(
            &(0..large * TAILLE.1 as usize)
                .map(|i| l[i / large * 4 * large + i % large * 2])
                .collect::<Vec<_>>(),
        )
    };
    let mut avant = prendre(true);
    let mut pire = 0.0f64;
    // Le tour de trame change à la treizième, puis toutes les seize.
    for _ in 0..30 {
        let ici = prendre(false);
        for (a, i) in avant.iter().zip(&ici).filter(|(a, _)| **a > 100.0) {
            pire = pire.max((i / a - 1.0).abs());
        }
        avant = ici;
    }
    println!(
        "changement d'une image à la suivante, pire carré : {:.2} %",
        100.0 * pire
    );
    assert!(pire < 0.03, "{pire}");
}

/// La distance que relit l'analyse est celle qu'on calcule sans carte graphique, au bon point. Fermés, les canaux ne pèsent rien et ne
/// changent rien à l'image.
#[test]
fn les_canaux_disent_vrai_et_ne_coutent_rien_fermes() {
    let mut verrou = banc();
    let b = &mut *verrou;
    // Une ellipse lisse : la seule surface qui se calcule exactement.
    b.moteur.effets.relief = false;
    let mut p = point("terre", "terre", (20.0, 35.0), 7_400_000.0, 45.0);
    p.ecart.1 = Radians::depuis_degres(38.0);
    let c = b.cliche(&p, date(2026, 6, 20, 11, 0));
    let nue = b.rendre(&c).1;
    let avant = b.moteur.octets();
    assert!(b.moteur.relever(&b.p).unwrap().is_none());
    b.moteur.ouvrir_canaux(&b.p, &a_la_suite).unwrap();
    assert!(b.rendre(&c).1 == nue, "la mesure change l'image");
    let r = b.moteur.relever(&b.p).unwrap().unwrap();
    assert!(b.moteur.octets() > avant && r.taille == TAILLE);
    b.moteur.fermer_canaux();
    assert!(b.rendre(&c).1 == nue);
    assert_eq!(b.moteur.octets(), avant, "mémoire gardée après l'analyse");

    let terre = b.systeme.rang(&Nom::new("kerr:terre").unwrap()).unwrap();
    let vu = &c.corps[terre];
    let focale = f64::from(TAILLE.1) * 0.5 / tan(c.champ * 0.5);
    let unite = |v: Vec3| Vec3::new(v.x / vu.rayons.0, v.y / vu.rayons.0, v.z / vu.rayons.1);
    let o = unite(vu.axes.appliquer(-vu.vers));
    let vraie = |x: f64, y: f64| {
        let d = Vec3::new(
            (x - f64::from(TAILLE.0) * 0.5) / focale,
            (f64::from(TAILLE.1) * 0.5 - y) / focale,
            -1.0,
        );
        let d = c.axes.transposee().appliquer(d).unitaire().unwrap();
        let u = unite(vu.axes.appliquer(d));
        let (k, m) = (u.scalaire(u), o.scalaire(u));
        let r = m * m - k * (o.scalaire(o) - 1.0);
        (r > 0.0).then(|| (-m - r.sqrt()) / k)
    };
    let (mut points, mut pire, mut decale) = (0, 0.0f64, 0.0f64);
    for (i, v) in r.place.iter().enumerate() {
        let (x, y) = (
            (i % TAILLE.0 as usize) as f64 + 0.5,
            (i / TAILLE.0 as usize) as f64 + 0.5,
        );
        let juste = vraie(x, y);
        if v[1] == 0.0 {
            // Un ciel n'a pas de distance. Au bord, un point à demi couvert peut aller d'un côté ou de l'autre.
            assert!(v[0] == 0.0 && (juste.is_none() || vraie(x, y - 1.5).is_none()));
        } else if let (true, Some(t)) = (v[2] >= 1.0, juste) {
            assert_eq!(v[1] as usize, terre + 1);
            points += 1;
            pire = pire.max((f64::from(v[0]) / t - 1.0).abs());
            if let Some(t) = vraie(x, y + 0.5) {
                decale = decale.max((f64::from(v[0]) / t - 1.0).abs());
            }
        }
    }
    println!("{points} points, pire écart {pire:.1e}, à un demi-point près {decale:.1e}");
    assert!(points > 40_000 && pire < 1e-5 && decale > 100.0 * pire);
    // La lumière est celle des essais, à l'exposition près.
    let l = b.moteur.luminances(&b.p).unwrap();
    let relue = r.lumiere.as_chunks::<8>().0[l.len() / 2 + 200];
    let vert = f64::from(kerr_rendu::cartes::depuis_demi(u16::from_le_bytes([
        relue[2], relue[3],
    ])));
    assert!((vert / f64::from(r.exposition) / f64::from(l[l.len() / 2 + 200][1]) - 1.0).abs() < 1e-3);
}

/// Une tuile au mètre tombe à sa place, la caméra à mille mètres du sol. Le lieu passe par le maillage, la distance, puis la
/// place exacte sous la caméra : une simple direction en simple précision tremblerait d'un demi-mètre.
#[test]
fn une_tuile_au_metre_est_a_sa_place() {
    let mut verrou = banc();
    let b = &mut *verrou;
    let effets = b.moteur.effets;
    b.moteur.effets = Effets {
        nuages: false,
        air: false,
        reflets: false,
        villes: false,
        halo: false,
        ..effets
    };
    let (mut pire, mut pire_decale) = (0f64, f64::INFINITY);
    // Congo, Sumatra, Amazonie : de la terre sur l'équateur, où la verticale passe par le centre. Midi au Soleil.
    let (lieux, places) = if b.lent() { (1, 2) } else { (3, 6) };
    for (longitude, heure) in [(20.0, 11), (101.0, 5), (-62.0, 16)].into_iter().take(lieux) {
        let lon = f64::to_radians(longitude);
        let archives = Archives {
            tables: [(
                "fin/terre-jour.ktui".to_owned(),
                table_de_lieu(Vec3::new(cos(lon), sin(lon), 0.0), 4, 14),
            )]
            .into(),
            pile: 128,
        };
        let mut lire = |origine: Option<f64>| {
            let neuve = b
                .moteur
                .atelier()
                .charger(&b.p, &b.scene, &|f| b.prets.get(f).cloned(), &archives)
                .unwrap();
            let vraie = std::mem::replace(&mut b.gpu, neuve);
            let mut vues = Vec::new();
            for pas in 0..places {
                let est = f64::from(pas) * 7.3;
                let mut p = point("terre", "terre", (longitude, 0.0), 6_378_137.0 + 1000.0, 20.0);
                p.longitude = Radians(lon + est / 6_378_137.0);
                p.solidaire = true;
                let c = b.cliche(&p, date(2026, 3, 21, heure, 0));
                loop {
                    let demandes = b.gpu.demander(&c, TAILLE);
                    if demandes.is_empty() {
                        break;
                    }
                    for d in demandes {
                        b.gpu
                            .poser(&b.p, d.carte, d.cle, Some(&tuile_de_motif(d.cle, origine)));
                    }
                }
                let l = b.rendre(&c).0;
                // Les quatre points autour du centre : leur moyenne y est.
                let (x, y) = ((TAILLE.0 / 2) as usize, (TAILLE.1 / 2) as usize);
                let quatre = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)]
                    .map(|(x, y)| l[y * TAILLE.0 as usize + x]);
                vues.push((
                    est,
                    [0, 1, 2].map(|k| quatre.iter().map(|p| p[k]).sum::<f32>() / 4.0),
                ));
            }
            b.gpu = vraie;
            vues
        };
        // Le même sol uni donne la lumière reçue : le rapport des deux ne garde que la couleur du lieu.
        let uni = lire(None);
        for (decale, pire) in [(0.0, &mut pire), (3.0, &mut pire_decale)] {
            let mut ici = 0f64;
            for ((est, vu), (_, plat)) in lire(Some(lon + decale / 6_378_137.0)).iter().zip(&uni) {
                let attendu = motif(
                    Vec3::new(cos(lon + est / 6_378_137.0), sin(lon + est / 6_378_137.0), 0.0),
                    Some(lon),
                );
                let ecart = |k: usize| (f64::from(vu[k] / plat[k]) - attendu[k] / 0.3).abs();
                ici = ici.max(ecart(0)).max(ecart(1));
            }
            *pire = if decale > 0.0 {
                pire.min(ici)
            } else {
                pire.max(ici)
            };
        }
    }
    b.moteur.effets = effets;
    println!("écart de couleur {pire:.4}, décalé de trois mètres {pire_decale:.4}");
    // Six centièmes par mètre de décalage. La compression des tuiles en ajoute sept : le vert, égal partout sur cette ligne, y
    // varie d'autant.
    assert!(pire < 0.10, "{pire}");
    assert!(pire_decale > 0.18, "{pire_decale}");
}
