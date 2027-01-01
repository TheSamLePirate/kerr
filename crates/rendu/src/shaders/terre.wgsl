// Planète à sol, eau, nuages et air. Deux passes sur le même rectangle : l'air et le sol éteignent ce qui est derrière,
// puis ajoutent leur lumière.
//
// corps.a : inverse du rayon [1/m], altitude moyenne des nuages (espace unité), luminance des villes [cd/m²], pente² des vagues.

// Ce qu'une vue peut demander. `moteur.rs` ferme ce qui ne sert pas à la sienne : même jamais pris, un chemin pris dans le
// programme coûte des registres à chaque point, sept millisecondes sur vingt-trois près du sol.
// Chaque point sait refaire son trajet dans l'air, et l'ombre des nuages. Sinon, le volume et la demi-définition suffisent.
override TRAJETS: bool = true;
// Des nuages assez lointains pour être plats.
override NAPPES: bool = true;
// Des nuages assez proches pour les volumes de `pres.rs`.
override PROCHES: bool = true;
// Un corps peut cacher le Soleil.
override ECLIPSES: bool = true;
// Seulement ce que montre un point derrière une crête, ajouté après coup. Peu de points en ont besoin, et tous le payaient : une
// milliseconde et demie au sol.
override SECONDE: bool = false;
// Des lieux sans tuile de relief : leur ombre se cherche tout le long du trajet. Même jamais prise, cette recherche coûtait deux
// millisecondes au sol.
override SANS_TUILE: bool = true;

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
    if !ECLIPSES {
        return 1.0;
    }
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
        t.lumiere += t.passe * source * ds * part_sortie(m.extinction * ds);
        t.passe *= etape;
    }
    return t;
}

// Le même trajet depuis la caméra, lu dans le volume de cette image.
fn air_vu(r: Rayon, s: f32) -> Trajet {
    let e = atan2(r.camera, sqrt(r.b2)) - aerien.haut.w;
    let c = course(aerien, e);
    let profondeur = cran_du_trajet(e, (s - r.camera + c.camera - c.debut) / max(c.longueur, 1e-9));
    let azimut = atan2(dot(r.d, aerien.cote.xyz), dot(r.d, aerien.devant.xyz)) / aerien.devant.w;
    let n = vec3f(vec3u(AZIMUTS, HAUTEURS, PROFONDEURS));
    let place = (vec3f(clamp(0.5 + 0.5 * azimut, 0.0, 1.0) * (n.x - 1.0), cran_de(aerien, e), profondeur * (n.z - 1.0)) + 0.5) / n;
    let k = dot(r.d, normalize(corps.lumieres[source_vive(aerien)].direction.xyz));
    let lumiere = textureSampleLevel(volume_air, lisse, place, 0.0).rgb
        + textureSampleLevel(volume_brume, lisse, place, 0.0).rgb * phase_aerosols(air.aerosols.w, k);
    return Trajet(lumiere * UNITE_VOLUME, textureSampleLevel(volume_passe, lisse, place, 0.0).rgb);
}
// Air entre les abscisses a et b, par le volume s'il est prêt. Les autres nombres servent au trajet point par point.
fn air_entre(r: Rayon, a: f32, b: f32, pas: i32, serre: f32) -> Trajet {
    if b <= a || !effet(AIR) {
        return Trajet(vec3f(0.0), vec3f(1.0));
    }
    if TRAJETS && aerien.cote.w <= 0.0 {
        return traverser(r, a, b, pas * max(i32(-aerien.cote.w), 1), serre);
    }
    let loin = air_vu(r, b);
    if a <= max(r.camera, -sqrt(max(air.bornes.x * air.bornes.x - r.b2, 0.0))) {
        return loin;
    }
    let pres = air_vu(r, a);
    let passe = max(pres.passe, vec3f(1e-4));
    return Trajet(max(loin.lumiere - pres.lumiere, vec3f(0.0)) / passe, min(loin.passe / passe, vec3f(1.0)));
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

// Part des lumières de la nuit allumées, selon le sinus de la hauteur du Soleil.
fn soir(hauteur_soleil: f32) -> f32 {
    return 1.0 - smoothstep(-0.10, 0.05, hauteur_soleil);
}
// Sodium en périphérie, diodes plus blanches dans les centres denses. Éteintes le jour.
fn lumiere_des_villes(code: f32, hauteur_soleil: f32) -> vec3f {
    if !effet(VILLES) {
        return vec3f(0.0);
    }
    let villes = select(pow((code + 0.055) / 1.055, 2.4), code / 12.92, code <= 0.04045);
    return mix(vec3f(1.55, 0.88, 0.32), vec3f(1.2, 0.97, 0.72), sqrt(villes)) * (villes * soir(hauteur_soleil) * corps.a.z);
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

// Sol vu par un point d'image. Le maillage donne une ou deux surfaces, la crête et ce qu'elle laisse voir derrière elle. La
// sphère comble le reste : tout le sol de très loin, et les fentes qu'un maillage peut laisser.
struct SolVu {
    // Part du point d'image occupée par le sol.
    sol: f32,
    // Abscisse de la surface la plus proche, puis de l'autre, et la part de celle-ci dans le sol.
    fin: f32,
    fin2: f32,
    part2: f32,
    // Leurs distances à la caméra, avec toute leur précision.
    t: f32,
    t2: f32,
};
// Le sol en triangles peut être celui d'un astre plus proche.
fn prise_du_sol(place: vec2f, prise: i32) -> f32 {
    return select(0.0, textureLoad(sol_vu, vec2i(place), prise).r, corps.aplati.w > 0.0);
}
fn sol_ici(r: Rayon, place: vec2f) -> SolVu {
    var t: vec4f;
    for (var k = 0; k < 4; k++) {
        t[k] = prise_du_sol(place, k);
    }
    let c = couverture(r);
    if max(max(t.x, t.y), max(t.z, t.w)) <= 0.0 {
        return SolVu(c.sol, c.fin, c.fin, 0.0, c.fin - r.camera, 0.0);
    }
    if touche_le_sol(r) {
        t = select(t, vec4f(c.fin - r.camera), t <= vec4f(0.0));
    }
    let vus = t > vec4f(0.0);
    let u = select(vec4f(1e9), t, vus);
    let proche = min(min(u.x, u.y), min(u.z, u.w));
    let un = select(vec4f(0.0), vec4f(1.0), u < vec4f(1.03 * proche));
    let deux = select(vec4f(0.0), vec4f(1.0), vus) - un;
    let n1 = dot(un, vec4f(1.0));
    let n2 = dot(deux, vec4f(1.0));
    let t1 = dot(t, un) / n1;
    let t2 = select(t1, dot(t, deux) / max(n2, 1.0), n2 > 0.0);
    return SolVu(0.25 * (n1 + n2), r.camera + t1, r.camera + t2, n2 / (n1 + n2), t1, t2);
}
// Distance du sol au centre d'un point, ramenée à ce rayon, qui passe à côté. De l'espace, un tiers de point sur une planète vue en
// biais fait plusieurs kilomètres : tout l'air bas. Là-haut, la sphère dit la pente mieux que ses voisins.
fn ramener_au_rayon(r: Rayon, place: vec2f, t: f32) -> f32 {
    let c = rayon(floor(place) + 0.5);
    if dot(corps.o.xyz, corps.o.xyz) < air.bornes.x * air.bornes.x || !touche_le_sol(r) || !touche_le_sol(c) {
        return t;
    }
    return t + (sqrt(1.0 - c.b2) + c.camera) - (sqrt(1.0 - r.b2) + r.camera);
}
// Abscisse du sol en ce point, une seule prise : pour ce qui varie doucement. Après la caméra, ou rien : la sortie `sinon`.
fn bout_au_sol(r: Rayon, place: vec2f, sinon: f32) -> f32 {
    let t = prise_du_sol(place, 0);
    if t > 0.0 {
        return r.camera + ramener_au_rayon(r, place, t);
    }
    return select(sinon, -sqrt(max(1.0 - r.b2, 0.0)), touche_le_sol(r));
}

// Le même pour la demi-définition. Au bord d'une crête, le ciel reprend le sol d'à côté : son ombre s'étale jusque-là, sinon un
// liseré clair suivrait la crête. Avant la caméra : aucun sol ici.
fn sol_voisin(r: Rayon, place: vec2f) -> f32 {
    let rien = r.camera - 1.0;
    var s = bout_au_sol(r, place, rien);
    let k = image.demi.z;
    let bord = image.taille.xy - 1.0;
    for (var i = 0; i < 4 && s < r.camera; i++) {
        let ecart = select(vec2f(0.0, k), vec2f(k, 0.0), (i & 1) == 0) * select(-1.0, 1.0, i < 2);
        let t = prise_du_sol(clamp(place + ecart, vec2f(0.0), bord), 0);
        s = select(rien, r.camera + t, t > 0.0);
    }
    return s;
}

// Vrai si le sol est devant la caméra, et non derrière elle.
fn touche_le_sol(r: Rayon) -> bool {
    return r.b2 < 1.0 && r.camera < -sqrt(1.0 - r.b2);
}

// Vrai si la caméra est dans l'air. L'air devant un nuage s'arrête alors à ce nuage, et s'accumule avec lui. Jusqu'à l'altitude moyenne
// des nuages, un rayon au ras de l'horizon en traversait cent kilomètres de trop : une ligne droite coupait les grands nuages.
fn dans_l_air() -> bool {
    return dot(corps.o.xyz, corps.o.xyz) < air.bornes.x * air.bornes.x;
}

// Volume des nuages le long d'un rayon. Un point y est aussi large que l'écart entre deux rayons voisins.
fn volume_ici(r: Rayon, place: vec2f, entree: f32) -> Volume {
    let plafond = 1.0 + PLAFOND * corps.a.x;
    if r.b2 >= plafond * plafond {
        return Volume(vec3f(0.0), 1.0, 0.0);
    }
    let demi = sqrt(plafond * plafond - r.b2);
    let debut = max(-demi, entree);
    let bout = min(demi, bout_au_sol(r, place * image.demi.z + image.demi.xy, demi));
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
// Ombre des nuages au sol, à l'abscisse `s`. Un seul appel par programme : recopiée à chaque endroit qui en a besoin, cette longue
// recherche en faisait un que le rendu logiciel de Windows n'arrivait plus à traduire.
fn ombre_au_sol(r: Rayon, s: f32) -> f32 {
    let p = r.q + r.d * s;
    let n = normale_haute(p);
    // L'astre qui éclaire ce lieu : la Lune quand le Soleil ne touche plus le sol.
    let la_nuit = dot(n, corps.lumieres[0].direction.xyz) <= -0.12 && corps.lumieres[1].eclairement.w > 0.0;
    let u = corps.lumieres[select(0, 1, la_nuit)].direction.xyz;
    let mu = dot(n, u);
    if mu <= -0.12 {
        return 1.0;
    }
    let e = empreinte(r, s, n);
    return ombre_nuages(p, u, mu, sqrt(length(e.x) * length(e.y)));
}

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
        if (!sol_devant || dans_l_air()) && v.passe < 0.999 {
            let bout = select(sortie, -sqrt(max(1.0 - r.b2, 0.0)), sol_devant);
            let ici = clamp(v.s, entree, bout);
            let devant = air_entre(r, entree, ici, 10, clamp(0.0, entree, ici));
            v.lumiere = devant.lumiere * (1.0 - v.passe) + devant.passe * v.lumiere;
        }
        o.volume = vec4f(min(v.lumiere / UNITE_VOLUME, vec3f(ECRETAGE)), v.passe);
        if v.passe < 0.99 {
            o.dessous.a = v.s - r.camera;
        }
    }
    let sol = sol_voisin(r, place.xy * image.demi.z + image.demi.xy);
    if sol < r.camera {
        return o;
    }
    let fin = max(sol, s);
    if TRAJETS && aerien.cote.w <= 0.0 {
        o.dessus = vec4f(exposer(traverser(r, entree, s, 8, s).lumiere), 1.0);
        o.dessous = vec4f(exposer(traverser(r, s, fin, 3, fin).lumiere), o.dessous.a);
    }
    // Un rayon qui frôle l'horizon a son point le plus bas loin derrière la montagne qui l'arrête.
    o.dessus.a = ombre_au_sol(r, sol);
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

// Nuages accumulés en ce point, devant le ciel ou devant le sol. Un point à cheval sur une crête n'a que ceux de sa première prise :
// l'autre côté se lit chez ses voisins. Sans cela, la montagne se découpait en escalier sur les nuages.
fn volume_devant(place: vec2f, ciel: bool) -> vec4f {
    let ici = vec2i(place);
    let seul = textureLoad(volume_plein, ici, 0);
    if corps.aplati.w <= 0.0 || (prise_du_sol(place, 0) <= 0.0) == ciel {
        return seul;
    }
    var somme = vec4f(0.0);
    var poids = 0.0;
    for (var i = 0; i < 9; i++) {
        let e = vec2i(i % 3, i / 3) - 1;
        let p = clamp(place + vec2f(e), vec2f(0.0), image.taille.xy - 1.0);
        if (prise_du_sol(p, 0) <= 0.0) == ciel {
            let w = 1.0 / f32(dot(e, e));
            somme += w * textureLoad(volume_plein, vec2i(p), 0);
            poids += w;
        }
    }
    return select(seul, somme / max(poids, 1e-3), poids > 0.0);
}
// Ceux du ciel, si ce point est assez proche pour les montrer en volume.
fn volume_de(r: Rayon, s: f32, place: vec2f) -> vec4f {
    if !effet(NUAGES) || image.arriere.w <= 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let part = 1.0 - smoothstep(0.6 * VOLUME_MAX, 0.95 * VOLUME_MAX, point_a(r, s));
    let v = volume_devant(place, true);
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
    let c = sol_ici(r, place.xy);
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

// Deux triangles par carré de crête, serrés sur l'image. Bon pour quelques carrés seulement : l'image entière en carrés coûtait
// 2,4 ms de plus que d'un seul triangle sur M1.
@vertex
fn couvrir_les_cretes(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> @builtin(position) vec4f {
    let c = vec2u(cretes[k] & 65535u, cretes[k] >> 16u);
    let coin = array<vec2u, 6>(vec2u(0u, 0u), vec2u(1u, 0u), vec2u(0u, 1u), vec2u(0u, 1u), vec2u(1u, 0u), vec2u(1u, 1u))[i];
    let p = min(vec2f((c + coin) * 8u), image.taille.xy) / image.taille.xy;
    return vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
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
    let c = sol_ici(r, place.xy);
    if SECONDE && c.part2 <= 0.0 {
        discard;
    }
    var lumiere = vec3f(0.0);

    if !SECONDE && c.sol < 1.0 {
        // Au-dessus du bord : l'air d'un côté à l'autre, et les nuages qui dépassent de l'horizon.
        let bord = air_entre(r, entree, sortie, 20, max(entree, 0.0)).lumiere;
        let v = volume_de(r, 0.0, place.xy);
        lumiere += (1.0 - c.sol) * (v.rgb + v.a * bord);
    }
    if c.sol > 0.0 {
        let haut = 1.0 + corps.a.y;
        let s_nuage = clamp(-sqrt(max(haut * haut - r.b2, 0.0)), entree, max(c.fin, entree));
        let p_nuage = normalize(r.q + r.d * s_nuage);
        let n_nuage = normale(p_nuage);
        let q = prises(n_nuage, empreinte(r, s_nuage, n_nuage));
        let e_nuage = empreinte(r, s_nuage, n_nuage);
        let largeur = sqrt(length(e_nuage.x) * length(e_nuage.y));
        // Le volume quand l'image peut le montrer, la couche plate de loin, un fondu entre les deux.
        let part = select(0.0, 1.0 - smoothstep(0.6 * VOLUME_MAX, 0.95 * VOLUME_MAX, point_a(r, s_nuage)), image.arriere.w > 0.0 && effet(NUAGES));
        var volume = vec4f(0.0, 0.0, 0.0, 1.0);
        let ici = select(s_nuage, entree, dans_l_air());
        let p = r.q + r.d * c.fin;
        var dessus: Trajet;
        var dessous = Trajet(vec3f(0.0), vec3f(1.0));
        // Celle de la passe réduite, toujours : la chercher ici aussi faisait un programme que le rendu logiciel de Windows ne
        // finissait pas de traduire.
        let ombre = doux(dessus_demi, place.xy).a;
        // Près du bord, tout change d'un point à l'autre : le calcul s'y refait en entier.
        let loin_du_bord = 1.0 - sqrt(r.b2) > 12.0 * point_a(r, 0.0);
        let demi = TRAJETS && c.sol >= 1.0 && loin_du_bord && dot(corps.o.xyz, corps.o.xyz) >= sommet * sommet && aerien.cote.w <= 0.0 && aerien.cote.w >= -1.0;
        if demi {
            let a = doux(dessus_demi, place.xy);
            dessus = Trajet(a.rgb / exposition.facteur, montee(r.q + r.d * ici, r.d));
            dessous = Trajet(doux(dessous_demi, place.xy).rgb / exposition.facteur, montee(p, r.d) / max(dessus.passe, vec3f(1e-4)));
        } else {
            dessus = air_entre(r, entree, ici, 8, ici);
        }
        if part > 0.0 {
            volume = volume_devant(place.xy, false);
            volume = vec4f(volume.rgb * UNITE_VOLUME, volume.a);
        }
        var plate = Nappe(vec3f(0.0), 1.0);
        if NAPPES && part < 1.0 && effet(NUAGES) {
            plate = nappe(n_nuage, r, q, largeur);
            if dans_l_air() {
                let devant = air_entre(r, entree, s_nuage, 8, s_nuage);
                plate.lumiere = devant.lumiere * (1.0 - plate.passe) + devant.passe * plate.lumiere;
            }
        }
        let reste = mix(plate.passe, volume.a, part);
        var fond = vec3f(0.0);
        if SECONDE && reste > 0.005 {
            // Derrière une crête : son propre air et son propre sol, dans la proportion des prises.
            let p2 = r.q + r.d * c.fin2;
            let air2 = air_entre(r, ici, c.fin2, 6, c.fin2);
            fond = (air2.lumiere + air2.passe * sol(p2, normale_haute(p2), r, c.fin2, c.t2, ombre)) * c.part2;
        } else if reste > 0.005 {
            if !demi {
                // Depuis la couche ou plus bas, tout le trajet est ici.
                dessous = air_entre(r, ici, c.fin, select(3, 12, ici <= r.camera), c.fin);
            }
            fond = (dessous.lumiere + dessous.passe * sol(p, normale_haute(p), r, c.fin, c.t, ombre)) * (1.0 - c.part2);
        }
        let voilee = volume.rgb * part + plate.lumiere * (1.0 - part);
        if SECONDE {
            lumiere = c.sol * dessus.passe * fond * reste;
        } else {
            lumiere += c.sol * (dessus.lumiere + dessus.passe * (fond * reste + voilee));
        }
    }
    return vec4f(exposer(lumiere * corps.d0.w), 0.0);
}
