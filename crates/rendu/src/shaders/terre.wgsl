// Planète à sol, eau, nuages et air. Deux passes sur le même rectangle : l'air et le sol éteignent ce qui est derrière,
// puis ajoutent leur lumière.
//
// corps.a : inverse du rayon [1/m], altitude des nuages (espace unité), luminance des villes [cd/m²], pente² des vagues.

@group(1) @binding(1) var<uniform> air: Air;
@group(1) @binding(2) var transmission: texture_2d<f32>;
@group(1) @binding(3) var diffusion: texture_2d<f32>;
@group(1) @binding(4) var ciel: texture_2d<f32>;
@group(1) @binding(5) var lisse: sampler;
@group(1) @binding(6) var carte: sampler;
@group(1) @binding(7) var jour: texture_cube<f32>;
@group(1) @binding(8) var nuages: texture_cube<f32>;
@group(1) @binding(9) var nuit: texture_cube<f32>;
@group(1) @binding(10) var eau: texture_cube<f32>;
@group(1) @binding(11) var relief: texture_2d<f32>;
@group(1) @binding(12) var grille_jour: texture_2d_array<u32>;
@group(1) @binding(13) var pile_jour: texture_2d_array<f32>;
@group(1) @binding(14) var grille_eau: texture_2d_array<u32>;
@group(1) @binding(15) var pile_eau: texture_2d_array<f32>;
@group(1) @binding(16) var bruit: texture_3d<f32>;
@group(1) @binding(17) var repete: sampler;

// Transmission vers une source de rayon apparent `taille`, qui se couche progressivement derrière l'horizon.
fn vers_source(r: f32, mu: f32, taille: f32) -> vec3f {
    let bord = cosinus_horizon(r);
    let passe = textureSampleLevel(transmission, lisse, place_transmission(air, r, max(mu, bord)), 0.0).rgb;
    return passe * smoothstep(-taille, taille, mu - bord);
}
fn multiple(r: f32, mus: f32) -> vec3f {
    let t = vec2f(32.0);
    let x = vec2f(mus * 0.5 + 0.5, (r - 1.0) / (air.bornes.x - 1.0));
    return textureSampleLevel(diffusion, lisse, (clamp(x, vec2f(0.0), vec2f(1.0)) * (t - 1.0) + 0.5) / t, 0.0).rgb;
}
fn eclairement_ciel(r: f32, mus: f32) -> vec3f {
    let t = vec2f(72.0, 16.0);
    let x = vec2f((mus + 0.35) / 1.35, (r - 1.0) / (0.2 * (air.bornes.x - 1.0)));
    return textureSampleLevel(ciel, lisse, (clamp(x, vec2f(0.0), vec2f(1.0)) * (t - 1.0) + 0.5) / t, 0.0).rgb;
}

// Part de l'étoile laissée par le corps écran, au point p de l'espace unité.
fn eclipse(p: vec3f) -> f32 {
    let e = vers_ecran(p * corps.rayons.xyz);
    if e.x < 0.0 {
        return 1.0;
    }
    return part_visible(corps.lumieres[0].direction.w, e.y, e.x);
}

// Sources qui comptent quand la première se tient entre les hauteurs (sinus) `bas` et `haut` : premier et dernier rang.
// Soleil à 6° sous l'horizon, le crépuscule éclaire encore cent fois plus que la pleine Lune. À 20°, il n'éclaire plus.
fn sources(bas: f32, haut: f32) -> vec2i {
    return vec2i(select(0, 1, haut < -0.35), select(1, 0, bas > -0.1 || corps.lumieres[1].eclairement.w <= 0.0));
}

struct Trajet {
    lumiere: vec3f,
    passe: vec3f,
};

// Lumière diffusée par l'air entre les abscisses a et b, vue depuis a. `serre` : où regrouper les pas.
// Contre 96, 48 et 192 pas, les nombres retenus (8, 3 et 20) s'écartent de deux niveaux sur 255 au plus : sol, limbe, soir.
fn traverser(r: Rayon, a: f32, b: f32, pas: i32, serre: f32) -> Trajet {
    var t = Trajet(vec3f(0.0), vec3f(1.0));
    let g = air.aerosols.w;
    var phases: array<vec2f, 2>;
    for (var j = 0; j < 2; j++) {
        let c = dot(r.d, normalize(corps.lumieres[j].direction.xyz));
        phases[j] = vec2f(phase_molecules(c), phase_aerosols(g, c));
    }
    let soleil = corps.lumieres[0].direction.xyz;
    let mu_a = dot(normalize(r.q + r.d * a), soleil);
    let mu_b = dot(normalize(r.q + r.d * b), soleil);
    let j_utiles = sources(min(mu_a, mu_b), max(mu_a, mu_b));
    let n = f32(pas);
    // Variation quadratique autour de `serre` : dense là où l'air l'est.
    let va = sqrt(max(serre - a, 0.0));
    let vb = sqrt(max(b - serre, 0.0));
    var avant = a;
    for (var i = 0; i < pas; i++) {
        let v = mix(-va, vb, f32(i + 1) / n);
        let apres = serre + v * abs(v);
        let ds = apres - avant;
        let s = 0.5 * (avant + apres);
        avant = apres;
        let p = r.q + r.d * s;
        let l = length(p);
        // Différence de carrés : l'altitude garde sa précision au ras du sol.
        let h = max((r.b2 - 1.0 + s * s) / (l + 1.0), 0.0);
        let m = milieu(air, h);
        let u = p / l;
        var source = vec3f(0.0);
        for (var j = j_utiles.x; j <= j_utiles.y; j++) {
            let source_j = corps.lumieres[j];
            if source_j.eclairement.w <= 0.0 {
                continue;
            }
            let mu = dot(u, source_j.direction.xyz);
            let direct = vers_source(1.0 + h, mu, source_j.direction.w);
            let part = direct * (m.molecules * phases[j].x + m.aerosols * phases[j].y) + multiple(1.0 + h, mu) * (m.molecules + m.aerosols);
            source += part * source_j.eclairement.rgb * select(1.0, eclipse(p), j == 0);
        }
        let etape = exp(-m.extinction * ds);
        t.lumiere += t.passe * (source - source * etape) / m.extinction;
        t.passe *= etape;
    }
    return t;
}

fn hauteur(n: vec3f, niveau: f32) -> f32 {
    return textureSampleLevel(relief, carte, place_equirect(n), niveau).r;
}

// Lecture d'une carte en cube sous une empreinte allongée : plusieurs prises rondes le long du grand axe.
// Le filtrage anisotrope d'un cube laisse trop de liberté aux machines : Metal et Direct3D ne rendaient pas la même Terre.
struct Prises {
    // Grand axe de l'empreinte, d'un bout à l'autre, en direction.
    axe: vec3f,
    nombre: i32,
    // Largeur d'une prise, en part de face.
    largeur: f32,
};
fn prises(n: vec3f, e: Empreinte) -> Prises {
    let f = face_de(n);
    let ma = dot(n, f.m);
    let place = vec2f(dot(n, f.s), dot(n, f.t)) / ma;
    let x = (vec2f(dot(e.x, f.s), dot(e.x, f.t)) - place * dot(e.x, f.m)) * (0.5 / ma);
    let y = (vec2f(dot(e.y, f.s), dot(e.y, f.t)) - place * dot(e.y, f.m)) * (0.5 / ma);
    // Axes de l'ellipse : valeurs propres de JᵀJ.
    let a = dot(x, x);
    let b = dot(x, y);
    let c = dot(y, y);
    let ecart = length(vec2f(0.5 * (a - c), b));
    let long = sqrt(0.5 * (a + c) + ecart);
    let court = sqrt(max(0.5 * (a + c) - ecart, 0.0));
    let nombre = clamp(ceil(long / max(court, long * 0.01) - 0.3), 1.0, 8.0);
    let angle = select(0.0, 0.5 * atan2(2.0 * b, a - c), ecart > 1e-6 * (a + c));
    return Prises(e.x * cos(angle) + e.y * sin(angle), i32(nombre), max(court, long / nombre));
}
fn lire_cube(t: texture_cube<f32>, n: vec3f, p: Prises) -> vec3f {
    let niveau = max(log2(p.largeur * f32(textureDimensions(t).x)), 0.0);
    var somme = vec3f(0.0);
    for (var i = 0; i < p.nombre; i++) {
        let k = (f32(i) + 0.5) / f32(p.nombre) - 0.5;
        somme += textureSampleLevel(t, carte, n + p.axe * k, niveau).rgb;
    }
    return somme / f32(p.nombre);
}

// Normale du relief, mesurée sur la largeur que l'image peut montrer.
fn normale_relief(n: vec3f, largeur: f32) -> vec3f {
    let maille = 2.0 * PI / f32(textureDimensions(relief).x);
    let e = max(largeur, maille);
    let niveau = log2(e / maille);
    let b = base_locale(n);
    let k = corps.a.x / (2.0 * e);
    let x = (hauteur(normalize(n + b.est * e), niveau) - hauteur(normalize(n - b.est * e), niveau)) * k;
    let y = (hauteur(normalize(n + b.nord * e), niveau) - hauteur(normalize(n - b.nord * e), niveau)) * k;
    return normalize(n - b.est * x - b.nord * y);
}

struct Voile {
    opacite: f32,
    albedo: f32,
};
fn voile(c: f32) -> Voile {
    // La carte donne un blanc relatif. Épaisseur et albédo réglés pour que la Terre entière ait l'éclat mesuré par EPIC.
    let tau = c * (1.6 + 15.0 * c);
    return Voile(1.0 - exp(-tau), 0.38 + 0.42 * c);
}

// Détail des nuages sous la maille de la carte (2,4 km) : bruit accroché au lieu, donc retrouvé au retour. Il creuse les
// bords et le relief sans changer la couverture moyenne, qui reste celle du satellite.
// Tours du bruit par rayon terrestre : une période de 40 km, puis 5,3 et 0,8. Formes de 10 km à 25 m.
const TOURS = vec3f(160.0, 1210.0, 8100.0);
const POIDS_GRAIN = vec3f(0.62, 0.40, 0.25);
// `largeur` : celle d'un point d'image, en rayons. Trop petit pour l'image, le bruit retombe de lui-même à zéro.
fn grain(n: vec3f, largeur: f32) -> f32 {
    // Un cran plus doux que la finesse de l'image : au ras du point, ce détail deviendrait un grain qui fourmille.
    let niveau = log2(largeur * TOURS * 64.0) + 1.0;
    if niveau.x > 5.0 {
        return 0.0;
    }
    // Chaque taille a ses axes : les périodes ne s'alignent ni entre elles ni avec les méridiens.
    let a = vec3f(dot(n, vec3f(0.36, 0.48, -0.8)), dot(n, vec3f(-0.8, 0.6, 0.0)), dot(n, vec3f(0.48, 0.64, 0.6)));
    let b = vec3f(dot(n, vec3f(0.6, 0.0, 0.8)), dot(n, vec3f(0.64, 0.6, -0.48)), dot(n, vec3f(-0.48, 0.8, 0.36)));
    var somme = POIDS_GRAIN.x * textureSampleLevel(bruit, repete, a * TOURS.x, max(niveau.x, 0.0)).r;
    if niveau.y < 5.0 {
        somme += POIDS_GRAIN.y * textureSampleLevel(bruit, repete, b * TOURS.y, max(niveau.y, 0.0)).r;
    }
    if niveau.z < 5.0 {
        somme += POIDS_GRAIN.z * textureSampleLevel(bruit, repete, n * TOURS.z, max(niveau.z, 0.0)).r;
    }
    return somme;
}
fn sculpter(c: f32, g: f32) -> f32 {
    // Ni ciel clair ni masse pleine : le détail vit dans les bords et les voiles.
    let part = smoothstep(0.0, 0.25, c) * (1.0 - 0.65 * smoothstep(0.6, 1.0, c));
    return clamp(c + 0.75 * g * part, 0.0, 1.0);
}

fn sol(p: vec3f, n: vec3f, r: Rayon, s: f32) -> vec3f {
    let e = empreinte(r, s, n);
    let q = prises(n, e);
    let fine = lire_fine(grille_jour, pile_jour, carte, n, e.x, e.y, corps.fines[0]);
    let couleur = mix(lire_cube(jour, n, q).rgb, fine.rgb, fine.a);
    let rivage = lire_fine(grille_eau, pile_eau, carte, n, e.x, e.y, corps.fines[1]);
    let mer = mix(lire_cube(eau, n, q).r, rivage.r, rivage.a);
    let largeur = sqrt(length(e.x) * length(e.y));
    let bosse = mix(normale_relief(n, largeur), n, mer);
    let vue = -r.d;
    var total = vec3f(0.0);
    let hauteur_soleil = dot(n, corps.lumieres[0].direction.xyz);
    let j_utiles = sources(hauteur_soleil, hauteur_soleil);
    for (var j = j_utiles.x; j <= j_utiles.y; j++) {
        let l = corps.lumieres[j];
        if l.eclairement.w <= 0.0 {
            continue;
        }
        let u = l.direction.xyz;
        let mu = dot(n, u);
        if mu < -0.12 {
            continue;
        }
        // Ombre du nuage qui se trouve entre ce lieu et la source.
        let decale = normalize(n + (u - n * mu) * (corps.a.y / max(mu, 0.15)));
        let ombre = 1.0 - 0.85 * voile(sculpter(lire_cube(nuages, decale, q).r, grain(decale, largeur))).opacite;
        let cache = select(1.0, eclipse(p), j == 0);
        let direct = l.eclairement.rgb * vers_source(1.0, mu, l.direction.w) * (ombre * cache);
        let diffus = l.eclairement.rgb * eclairement_ciel(1.0, mu) * (mix(0.45, 1.0, ombre) * cache);
        let frappe = max(dot(bosse, u), 0.0) * smoothstep(-0.01, 0.02, mu);
        total += couleur / PI * (direct * frappe + diffus);
        if mer > 0.0 {
            // Reflet sur les pentes de vagues de Cox et Munk, Fresnel de l'eau.
            let m = normalize(vue + u);
            let cn = max(dot(n, m), 1e-3);
            let tan2 = (1.0 - cn * cn) / (cn * cn);
            let pentes = exp(-tan2 / corps.a.w) / (PI * corps.a.w);
            let f = 0.02 + 0.98 * pow(1.0 - max(dot(vue, m), 0.0), 5.0);
            let muv = max(dot(n, vue), 0.05);
            let eclat = f * pentes / (4.0 * cn * cn * cn * cn * muv);
            let fv = 0.02 + 0.98 * pow(1.0 - muv, 5.0);
            total += mer * (direct * smoothstep(0.0, 0.02, mu) * eclat + diffus / PI * fv);
        }
    }
    // Sodium en périphérie, diodes plus blanches dans les centres denses. Éteintes le jour.
    let code = lire_cube(nuit, n, q).r;
    let villes = select(pow((code + 0.055) / 1.055, 2.4), code / 12.92, code <= 0.04045);
    let soir = 1.0 - smoothstep(-0.10, 0.05, dot(n, corps.lumieres[0].direction.xyz));
    total += mix(vec3f(1.55, 0.88, 0.32), vec3f(1.2, 0.97, 0.72), sqrt(villes)) * (villes * soir * corps.a.z);
    return total;
}

// Lumière d'un nuage, vu d'en haut.
fn nuage(n: vec3f, r: Rayon, c: f32, v: Voile, q: Prises, g: f32, largeur: f32) -> vec3f {
    var total = vec3f(0.0);
    let haut = 1.0 + corps.a.y;
    let hauteur_soleil = dot(n, corps.lumieres[0].direction.xyz);
    let j_utiles = sources(hauteur_soleil, hauteur_soleil);
    for (var j = j_utiles.x; j <= j_utiles.y; j++) {
        let l = corps.lumieres[j];
        if l.eclairement.w <= 0.0 {
            continue;
        }
        let u = l.direction.xyz;
        let mu = dot(n, u);
        // Le sommet du nuage suit son épaisseur : un voisin plus épais du côté de la source lui fait de l'ombre.
        let cote = (u - n * mu) * (corps.a.y * 1.5);
        let voisin = lire_cube(nuages, normalize(n + cote), q).r;
        var pente = voisin - c;
        if largeur * TOURS.x < 0.5 {
            // Même chose à l'échelle du détail : le bourgeon côté source reçoit la lumière, l'autre côté s'assombrit.
            let pas_fin = max(3.0 * largeur, 2.5e-4);
            pente += 0.9 * (grain(normalize(n + normalize(u - n * mu + vec3f(1e-6)) * pas_fin), largeur) - g);
        }
        let creux = clamp(1.0 - 1.6 * pente * (1.0 - 0.7 * max(mu, 0.0)), 0.35, 1.35);
        let cache = select(1.0, eclipse(n * haut), j == 0);
        let direct = vers_source(haut, mu, l.direction.w) * (max(mu, 0.0) + 0.04 * smoothstep(-0.05, 0.1, mu)) * creux;
        // Traversée partielle d'un voile fin : il s'éclaire vers l'avant.
        let avant = 1.0 + (1.0 - v.opacite) * 1.5 * pow(max(dot(r.d, u), 0.0), 8.0);
        total += l.eclairement.rgb * cache * (direct * avant + eclairement_ciel(haut, mu)) * v.albedo / PI;
    }
    return total;
}

struct Couverture {
    // Part du point d'image occupée par le sol.
    sol: f32,
    // Abscisse du sol, ou du point le plus bas.
    fin: f32,
};
fn couverture(r: Rayon) -> Couverture {
    let b = sqrt(r.b2);
    // Le point le plus bas est derrière la caméra : elle regarde vers le ciel, sans sol, même tout près de lui.
    let part = select(clamp(0.5 + (1.0 - b) / max(point_a(r, 0.0), 1e-9), 0.0, 1.0), 0.0, r.camera > 0.0);
    return Couverture(part, -sqrt(max(1.0 - r.b2, 0.0)));
}

// Première passe : ce qui reste du fond derrière la planète.
@fragment
fn eteindre(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    let sommet = air.bornes.x;
    if r.camera > 0.0 || r.b2 >= sommet * sommet {
        return vec4f(1.0);
    }
    let c = couverture(r);
    let bas = max(sqrt(r.b2), 1.0);
    // Du point le plus bas jusqu'au sommet, deux fois : l'air est symétrique.
    let demi = textureSampleLevel(transmission, lisse, place_transmission(air, bas, 0.0), 0.0).rgb;
    let t = demi * demi * (1.0 - c.sol);
    let reste = mix(vec3f(1.0), t, corps.d0.w);
    return vec4f(reste, dot(reste, vec3f(0.2126, 0.7152, 0.0722)));
}

@fragment
fn ajouter(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    let sommet = air.bornes.x;
    if r.b2 >= sommet * sommet {
        discard;
    }
    let sortie = sqrt(sommet * sommet - r.b2);
    let entree = max(-sortie, r.camera);
    if sortie <= entree {
        discard;
    }
    let c = couverture(r);
    var lumiere = vec3f(0.0);

    if c.sol < 1.0 {
        // Au-dessus du bord : l'air seul, d'un côté à l'autre.
        lumiere += (1.0 - c.sol) * traverser(r, entree, sortie, 20, 0.0).lumiere;
    }
    if c.sol > 0.0 {
        let haut = 1.0 + corps.a.y;
        let s_nuage = max(-sqrt(max(haut * haut - r.b2, 0.0)), entree);
        let p_nuage = normalize(r.q + r.d * s_nuage);
        let n_nuage = normale(p_nuage);
        let q = prises(n_nuage, empreinte(r, s_nuage, n_nuage));
        let e_nuage = empreinte(r, s_nuage, n_nuage);
        let largeur = sqrt(length(e_nuage.x) * length(e_nuage.y));
        let g = grain(n_nuage, largeur);
        let carte_nuage = lire_cube(nuages, n_nuage, q).r;
        let brut = sculpter(carte_nuage, g);
        let v = voile(brut);
        let dessus = traverser(r, entree, s_nuage, 8, s_nuage);
        var fond = vec3f(0.0);
        if v.opacite < 0.995 {
            let dessous = traverser(r, s_nuage, c.fin, 3, c.fin);
            let p = r.q + r.d * c.fin;
            fond = dessous.lumiere + dessous.passe * sol(p, normale(p), r, c.fin);
        }
        let voilee = nuage(n_nuage, r, carte_nuage, v, q, g, largeur);
        lumiere += c.sol * (dessus.lumiere + dessus.passe * mix(fond, voilee, v.opacite));
    }
    return vec4f(exposer(lumiere * corps.d0.w), 0.0);
}
