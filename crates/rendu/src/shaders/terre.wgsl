// Planète à sol, eau, nuages et air. Deux passes sur le même rectangle : l'air et le sol éteignent ce qui est derrière,
// puis ajoutent leur lumière.
//
// corps.a : inverse du rayon [1/m], altitude moyenne des nuages (espace unité), luminance des villes [cd/m²], pente² des vagues.

// Ce qui varie doucement, calculé juste avant à demi-définition. Lumières exposées.
// Volume des nuages accumulé d'image en image, à pleine définition [cd/m² / 16], puis part du fond qui passe.
@group(2) @binding(0) var volume_plein: texture_2d<f32>;
// Air au-dessus des nuages, puis part du Soleil laissée au sol par les nuages.
@group(2) @binding(1) var dessus_demi: texture_2d<f32>;
// Air entre les nuages et le sol, puis distance des nuages. Négative : rien là, c'est la distance de leur altitude.
@group(2) @binding(2) var dessous_demi: texture_2d<f32>;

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
    if !effet(AIR) {
        return t;
    }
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

// Le plus haut sommet de la Terre, en mètres.
const EVEREST = 8900.0;

// `ombre_lue` : ombre des nuages déjà calculée pour la première source. Négative : à calculer ici.
fn sol(p: vec3f, n: vec3f, r: Rayon, s: f32, ombre_lue: f32) -> vec3f {
    let e = empreinte(r, s, n);
    let q = prises(n, e);
    let fine = lire_fine(grille_jour, pile_jour, carte, n, e.x, e.y, corps.fines[0]);
    var couleur = fine.rgb;
    if fine.a < 1.0 {
        couleur = mix(lire_cube(jour, n, q).rgb, fine.rgb, fine.a);
    }
    let rivage = lire_fine(grille_eau, pile_eau, carte, n, e.x, e.y, corps.fines[1]);
    var mer = rivage.r;
    if rivage.a < 1.0 {
        mer = mix(lire_cube(eau, n, q).r, rivage.r, rivage.a);
    }
    let largeur = sqrt(length(e.x) * length(e.y));
    var bosse = n;
    let fine_ici = maille_ici(n, largeur);
    if effet(RELIEF) {
        let b = base_locale(n);
        let pente = pente_mesuree(n, b, max(largeur, fine_ici)) * (1.0 - mer);
        bosse = normalize(n - b.est * pente.x - b.nord * pente.y);
    }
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
        var ombre = ombre_lue;
        if ombre < 0.0 || j > 0 {
            ombre = ombre_nuages(p, u, mu, largeur, true);
        }
        let cache = select(1.0, eclipse(p), j == 0);
        let direct = l.eclairement.rgb * vers_source(1.0, mu, l.direction.w) * (ombre * cache);
        let diffus = l.eclairement.rgb * eclairement_ciel(1.0, mu) * (mix(0.22, 1.0, ombre) * cache);
        var frappe = max(dot(bosse, u), 0.0) * smoothstep(-0.01, 0.02, mu);
        // Au-delà de deux kilomètres par point, une vallée dans l'ombre ne se voit plus.
        if j == 0 && frappe > 0.0 && mu < 0.6 && largeur < 3.0e-4 && effet(OMBRES_RELIEF) && effet(RELIEF) {
            let h = hauteur(n, largeur);
            frappe *= ombre_relief(n * (1.0 + h + 0.3 * largeur), u, l.direction.w, largeur, fine_ici, vec2f(0.0, EVEREST * corps.a.x));
        }
        // Un versant voit moins de ciel, et un peu du sol d'en face.
        let ouvert = 0.5 + 0.5 * dot(bosse, n);
        total += couleur / PI * (direct * frappe + diffus * ouvert);
        if mer > 0.0 && effet(REFLETS) {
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
    let soir = 1.0 - smoothstep(-0.10, 0.05, hauteur_soleil);
    if !effet(VILLES) || soir <= 0.0 {
        return total;
    }
    // Sodium en périphérie, diodes plus blanches dans les centres denses. Éteintes le jour.
    let code = lire_cube(nuit, n, q).r;
    let villes = select(pow((code + 0.055) / 1.055, 2.4), code / 12.92, code <= 0.04045);
    total += mix(vec3f(1.55, 0.88, 0.32), vec3f(1.2, 0.97, 0.72), sqrt(villes)) * (villes * soir * corps.a.z);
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

// Vrai si le sol est devant la caméra, et non derrière elle.
fn touche_le_sol(r: Rayon) -> bool {
    return r.b2 < 1.0 && r.camera < -sqrt(1.0 - r.b2);
}

// Volume des nuages le long d'un rayon. Un point y est aussi large que l'écart entre deux rayons voisins.
fn volume_ici(r: Rayon, place: vec2f, entree: f32) -> Volume {
    let plafond = 1.0 + PLAFOND * corps.a.x;
    if r.b2 >= plafond * plafond {
        return Volume(vec3f(0.0), 1.0, 0.0);
    }
    let demi = sqrt(plafond * plafond - r.b2);
    let debut = max(-demi, entree);
    let bout = select(demi, -sqrt(max(1.0 - r.b2, 0.0)), touche_le_sol(r));
    if bout <= debut {
        return Volume(vec3f(0.0), 1.0, debut);
    }
    // Suite R2 de Roberts sur les points de l'écran : deux voisins tirent toujours des nombres éloignés. Un tour de la trame
    // plus tard, le même point en tire un autre.
    let point_plein = floor(place * image.demi.z + image.demi.xy);
    let tour = floor(image.demi.w / (image.demi.z * image.demi.z));
    let graine = fract(dot(point_plein, vec2f(0.75487767, 0.56984029)) + 0.61803399 * tour);
    // Depuis la couche ou plus bas, il y a plus à chercher, et moins de points à calculer deux fois.
    let dedans = dot(corps.o.xyz, corps.o.xyz) < plafond * plafond;
    return traverser_nuages(r, debut, bout, i32(image.arriere.w) * select(1, 3, dedans), graine);
}

struct Doux {
    @location(0) volume: vec4f,
    @location(1) dessus: vec4f,
    @location(2) dessous: vec4f,
};
// Au-delà de cette largeur de point, une nappe suffit. En deçà de la moitié, le volume seul.
const VOLUME_MAX = 5.0e-4;
const UNITE_VOLUME = 16.0;
// Passe à demi-définition : volume des nuages, air et ombre au sol. Le volume bouge d'une fraction de point à chaque image,
// `cumul.wgsl` réunit les images.
@fragment
fn nuager(@builtin(position) place: vec4f) -> Doux {
    var o = Doux(vec4f(0.0, 0.0, 0.0, 1.0), vec4f(0.0, 0.0, 0.0, 1.0), vec4f(0.0));
    let r = rayon(place.xy * image.demi.z + image.demi.xy);
    let plafond = 1.0 + PLAFOND * corps.a.x;
    // Air devant la caméra, puis nuages : elle peut être au-dessus d'eux, dedans ou dessous, et regarder vers le haut.
    let sortie = sqrt(max(air.bornes.x * air.bornes.x - r.b2, 0.0));
    let entree = max(-sortie, r.camera);
    if r.b2 >= plafond * plafond || r.camera >= sqrt(plafond * plafond - r.b2) {
        return o;
    }
    let sol_devant = touche_le_sol(r);
    let haut = 1.0 + corps.a.y;
    // Au-dessus de l'horizon, le rayon rase les nuages au plus bas de sa course.
    let s = max(select(0.0, -sqrt(max(haut * haut - r.b2, 0.0)), r.b2 < 1.0), entree);
    // Vers le ciel depuis le sol, le repère du mouvement est la sortie de la couche.
    let bout_couche = select(sqrt(plafond * plafond - r.b2), -sqrt(max(1.0 - r.b2, 0.0)), sol_devant);
    let repere = select(bout_couche, s, s > r.camera);
    let largeur = point_a(r, repere);
    o.dessous.a = r.camera - repere;
    if effet(NUAGES) && image.arriere.w > 0.0 && largeur < VOLUME_MAX {
        var v = volume_ici(r, place.xy, r.camera);
        if (!sol_devant || s <= r.camera) && v.passe < 0.999 {
            // Vers l'horizon, le ciel ou depuis la couche même, l'air placé devant dépend du nuage touché, proche ou très
            // loin : il s'accumule avec lui.
            let bout = select(sortie, -sqrt(max(1.0 - r.b2, 0.0)), sol_devant);
            let ici = clamp(v.s, entree, bout);
            let devant = traverser(r, entree, ici, 10, clamp(0.0, entree, ici));
            v.lumiere = devant.lumiere * (1.0 - v.passe) + devant.passe * v.lumiere;
        }
        o.volume = vec4f(min(v.lumiere / UNITE_VOLUME, vec3f(ECRETAGE)), v.passe);
        if v.passe < 0.99 {
            o.dessous.a = v.s - r.camera;
        }
    }
    if !sol_devant {
        return o;
    }
    let fin = -sqrt(max(1.0 - r.b2, 0.0));
    o.dessus = vec4f(exposer(traverser(r, entree, s, 8, s).lumiere), 1.0);
    o.dessous = vec4f(exposer(traverser(r, s, fin, 3, fin).lumiere), o.dessous.a);
    let p = r.q + r.d * fin;
    let ns = normale(p);
    let u = corps.lumieres[0].direction.xyz;
    let mu = dot(ns, u);
    if mu > -0.12 {
        let es = empreinte(r, fin, ns);
        o.dessus.a = ombre_nuages(p, u, mu, sqrt(length(es.x) * length(es.y)), o.volume.a > 0.02);
    }
    return o;
}
fn doux(t: texture_2d<f32>, place: vec2f) -> vec4f {
    return textureSampleLevel(t, lisse, (place - image.demi.xy) / (image.demi.z * vec2f(textureDimensions(t))), 0.0);
}
// Part de la lumière qui monte d'un point jusqu'au sommet de l'air, vers la caméra.
fn montee(p: vec3f, d: vec3f) -> vec3f {
    if !effet(AIR) {
        return vec3f(1.0);
    }
    let l = length(p);
    return textureSampleLevel(transmission, lisse, place_transmission(air, l, -dot(p, d) / l), 0.0).rgb;
}

// Nuages accumulés en ce point, s'il est assez proche pour les montrer en volume.
fn volume_de(r: Rayon, s: f32, place: vec2f) -> vec4f {
    if !effet(NUAGES) || image.arriere.w <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let part = 1.0 - smoothstep(0.6 * VOLUME_MAX, 0.95 * VOLUME_MAX, point_a(r, s));
    let v = textureLoad(volume_plein, vec2i(place), 0);
    return mix(vec4f(0.0, 0.0, 0.0, 1.0), vec4f(v.rgb * UNITE_VOLUME, v.a), part);
}

// Première passe : ce qui reste du fond derrière la planète.
@fragment
fn eteindre(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    let sommet = air.bornes.x;
    if r.b2 >= sommet * sommet || r.camera >= sqrt(sommet * sommet - r.b2) {
        return vec4f(1.0);
    }
    let c = couverture(r);
    var t = vec3f(1.0);
    if effet(AIR) {
        if dot(corps.o.xyz, corps.o.xyz) < sommet * sommet {
            // Depuis l'air même : du regard jusqu'à la sortie.
            let l = length(corps.o.xyz);
            t = textureSampleLevel(transmission, lisse, place_transmission(air, l, r.camera / l), 0.0).rgb;
        } else {
            // Du point le plus bas jusqu'au sommet, deux fois : l'air est symétrique.
            let demi = textureSampleLevel(transmission, lisse, place_transmission(air, max(sqrt(r.b2), 1.0), 0.0), 0.0).rgb;
            t = demi * demi;
        }
    }
    t *= 1.0 - c.sol;
    let reste = mix(vec3f(1.0), t * volume_de(r, 0.0, place.xy).a, corps.d0.w);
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
        // Au-dessus du bord : l'air d'un côté à l'autre, et les nuages qui dépassent de l'horizon.
        let bord = traverser(r, entree, sortie, 20, max(entree, 0.0)).lumiere;
        let v = volume_de(r, 0.0, place.xy);
        lumiere += (1.0 - c.sol) * (v.rgb + v.a * bord);
    }
    if c.sol > 0.0 {
        let haut = 1.0 + corps.a.y;
        let s_nuage = max(-sqrt(max(haut * haut - r.b2, 0.0)), entree);
        let p_nuage = normalize(r.q + r.d * s_nuage);
        let n_nuage = normale(p_nuage);
        let q = prises(n_nuage, empreinte(r, s_nuage, n_nuage));
        let e_nuage = empreinte(r, s_nuage, n_nuage);
        let largeur = sqrt(length(e_nuage.x) * length(e_nuage.y));
        // Le volume quand l'image peut le montrer, la couche plate de loin, un fondu entre les deux.
        let part = select(0.0, 1.0 - smoothstep(0.6 * VOLUME_MAX, 0.95 * VOLUME_MAX, point_a(r, s_nuage)), image.arriere.w > 0.0 && effet(NUAGES));
        var volume = vec4f(0.0, 0.0, 0.0, 1.0);
        let ici = s_nuage;
        let p = r.q + r.d * c.fin;
        var dessus: Trajet;
        var dessous = Trajet(vec3f(0.0), vec3f(1.0));
        var ombre = -1.0;
        // Près du bord, tout change d'un point à l'autre : le calcul s'y refait en entier.
        let loin_du_bord = 1.0 - sqrt(r.b2) > 12.0 * point_a(r, 0.0);
        let demi = c.sol >= 1.0 && loin_du_bord && dot(corps.o.xyz, corps.o.xyz) >= sommet * sommet;
        if c.sol >= 1.0 && loin_du_bord {
            ombre = doux(dessus_demi, place.xy).a;
        }
        if demi {
            let a = doux(dessus_demi, place.xy);
            dessus = Trajet(a.rgb / exposition.facteur, montee(r.q + r.d * ici, r.d));
            dessous = Trajet(doux(dessous_demi, place.xy).rgb / exposition.facteur, montee(p, r.d) / max(dessus.passe, vec3f(1e-4)));
        } else {
            dessus = traverser(r, entree, ici, 8, ici);
        }
        if part > 0.0 {
            volume = textureLoad(volume_plein, vec2i(place.xy), 0);
            volume = vec4f(volume.rgb * UNITE_VOLUME, volume.a);
        }
        var plate = Nappe(vec3f(0.0), 1.0);
        if part < 1.0 && effet(NUAGES) {
            plate = nappe(n_nuage, r, q, largeur);
        }
        let reste = mix(plate.passe, volume.a, part);
        var fond = vec3f(0.0);
        if reste > 0.005 {
            if !demi {
                // Depuis la couche ou plus bas, tout le trajet est ici.
                dessous = traverser(r, ici, c.fin, select(3, 12, ici <= r.camera), c.fin);
            }
            fond = dessous.lumiere + dessous.passe * sol(p, normale(p), r, c.fin, ombre);
        }
        let voilee = volume.rgb * part + plate.lumiere * (1.0 - part);
        lumiere += c.sol * (dessus.lumiere + dessus.passe * (fond * reste + voilee));
    }
    return vec4f(exposer(lumiere * corps.d0.w), 0.0);
}
