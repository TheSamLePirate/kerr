// Le même sol que `dessiner`, réuni à celui des images précédentes. `lissage.rs`.

struct Lissage {
    // Lignes de la matrice qui rend la place dans l'image d'avant d'une direction prise depuis sa caméra.
    lignes: array<vec4f, 3>,
    // Chemin de la caméra depuis l'image d'avant, espace unité. w : images déjà réunies.
    chemin: vec4f,
    // Point de référence de l'image d'avant, puis décalage de la prise de cette image [points].
    reference: vec4f,
    // Part à renouveler parce que la lumière a changé.
    renouveler: vec4f,
};
@group(2) @binding(0) var ancien: texture_2d<f32>;
@group(2) @binding(1) var entre: sampler;
@group(2) @binding(2) var<uniform> lissage: Lissage;

// Part gardée par une image quand la vue bouge : assez pour que les bords suivent, assez peu pour qu'ils restent lisses.
const EN_MOUVEMENT = 0.1;

// Une distance, telle qu'un demi-flottant la garde à un millième près : d'un caillou au pied à un cratère à mille kilomètres.
fn ranger_distance(t: f32) -> f32 {
    return sqrt(t * corps.rayons.x);
}
fn relire_distance(v: f32) -> f32 {
    return v * v / corps.rayons.x;
}

// Distance d'un point voisin, si c'est le même sol. Sinon celle d'ici.
fn distance_voisine(place: vec2i, t: f32) -> f32 {
    let v = textureLoad(sol_vu, clamp(place, vec2i(0), vec2i(image.taille.xy) - 1), 0).r;
    return select(t, v, v > 0.0 && abs(v - t) < 0.3 * t);
}

@fragment
fn lisser(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    let c = lire_maillage(r, place.xy);
    if c.part <= 0.0 {
        return vec4f(0.0);
    }
    // La prise d'à côté, sur le même plan.
    let e = lissage.reference.zw;
    let ici = vec2i(place.xy);
    let gx = distance_voisine(ici + vec2i(select(-1, 1, e.x >= 0.0), 0), c.t) - c.t;
    let gy = distance_voisine(ici + vec2i(0, select(-1, 1, e.y >= 0.0)), c.t) - c.t;
    let a_cote = rayon(place.xy + e);
    let t = c.t + gx * abs(e.x) + gy * abs(e.y);
    let neuf = eclairer(a_cote, Contact(c.part, a_cote.camera + t, t));
    let garde = vec4f(neuf, ranger_distance(c.t));
    if lissage.chemin.w < 0.5 {
        return garde;
    }
    let p = r.d * c.t + lissage.chemin.xyz;
    let a = vec3f(dot(lissage.lignes[0].xyz, p), dot(lissage.lignes[1].xyz, p), dot(lissage.lignes[2].xyz, p));
    let avant = a.xy / a.z + lissage.reference.xy;
    if a.z <= 0.0 || any(avant < vec2f(1.0)) || any(avant > image.taille.xy - 1.0) {
        return garde;
    }
    // Était-ce ce sol ? Les quatre points autour le disent, à la pente près.
    let attendue = length(p);
    let marge = 0.01 * attendue + 1.5 * (abs(gx) + abs(gy));
    let coin = vec2i(floor(avant - 0.5));
    var bas = vec3f(1e9);
    var haut = vec3f(0.0);
    var bons = 0.0;
    for (var i = 0; i < 4; i++) {
        let v = textureLoad(ancien, coin + vec2i(i & 1, i >> 1u), 0);
        let bon = v.a > 0.0 && abs(relire_distance(v.a) - attendue) < marge;
        bons += select(0.0, 1.0, bon);
        bas = select(bas, min(bas, v.rgb), bon);
        haut = select(haut, max(haut, v.rgb), bon);
    }
    if bons < 1.0 {
        return garde;
    }
    let bouge = length(avant - place.xy);
    let eclat = eclat_change(normalize(r.q + r.d * c.s), r.d, p / attendue);
    // Immobile, la même place exactement. En mouvement, une lecture qui n'adoucit pas, sans dépasser ses voisins.
    var vieux = textureLoad(ancien, vec2i(avant), 0).rgb;
    if bouge > 0.01 {
        vieux = clamp(lire_ancien(avant), bas, haut);
    }
    vieux *= eclat;
    let part = max(max(1.0 / (lissage.chemin.w + 1.0), EN_MOUVEMENT * smoothstep(0.02, 0.5, bouge)), lissage.renouveler.x);
    return vec4f(mix(vieux, neuf, part), garde.a);
}

// Ce sol renvoie la lumière selon l'angle entre la source et le regard : le regard a tourné, l'ancienne valeur avec lui. `n` : la verticale.
fn eclat_change(n: vec3f, ici: vec3f, avant: vec3f) -> f32 {
    let de_jour = dot(n, corps.lumieres[0].direction.xyz) > 0.0;
    let u = select(corps.lumieres[1].direction.xyz, corps.lumieres[0].direction.xyz, de_jour);
    let mu0 = max(dot(n, u), 0.02);
    let a = renvoi_du_sol(mu0, max(-dot(n, ici), 0.02), acos(clamp(-dot(u, ici), -1.0, 1.0)));
    let b = renvoi_du_sol(mu0, max(-dot(n, avant), 0.02), acos(clamp(-dot(u, avant), -1.0, 1.0)));
    return clamp(a / max(b, 1e-6), 0.5, 2.0);
}

// Catmull et Rom, en cinq prises, comme `lire_histoire` dans `cumul.wgsl`.
fn lire_ancien(place: vec2f) -> vec3f {
    let t = image.taille.xy;
    let c = floor(place - 0.5) + 0.5;
    let f = place - c;
    let a = f * (-0.5 + f * (1.0 - 0.5 * f));
    let b = 1.0 + f * f * (-2.5 + 1.5 * f);
    let d = f * (0.5 + f * (2.0 - 1.5 * f));
    let e = f * f * (-0.5 + 0.5 * f);
    let m = b + d;
    let pm = (c + d / m) / t;
    let pa = (c - 1.0) / t;
    let pe = (c + 2.0) / t;
    var s = textureSampleLevel(ancien, entre, pm, 0.0).rgb * (m.x * m.y);
    s += textureSampleLevel(ancien, entre, vec2f(pm.x, pa.y), 0.0).rgb * (m.x * a.y);
    s += textureSampleLevel(ancien, entre, vec2f(pa.x, pm.y), 0.0).rgb * (a.x * m.y);
    s += textureSampleLevel(ancien, entre, vec2f(pe.x, pm.y), 0.0).rgb * (e.x * m.y);
    s += textureSampleLevel(ancien, entre, vec2f(pm.x, pe.y), 0.0).rgb * (m.x * e.y);
    return s / (m.x * m.y + m.x * a.y + a.x * m.y + e.x * m.y + m.x * e.y);
}

// Une crête devant un autre sol : ce point d'image couvre les deux. La couleur rangée est celle du plus proche. L'autre se lit chez le
// voisin qui le montre, et compte pour la part de ses prises. Rien à redessiner.
fn deux_sols(ici: vec2i) -> vec3f {
    let c = textureLoad(ancien, ici, 0).rgb;
    var t: vec4f;
    var proche = 1e9;
    for (var k = 0; k < 4; k++) {
        t[k] = textureLoad(sol_vu, ici, k).r;
        proche = min(proche, select(1e9, t[k], t[k] > 0.0));
    }
    let vus = select(vec4f(0.0), vec4f(1.0), t > vec4f(0.0));
    let autres = vus * select(vec4f(0.0), vec4f(1.0), t >= vec4f(1.03 * proche));
    let n = dot(autres, vec4f(1.0));
    if n < 0.5 {
        return c;
    }
    let loin = dot(t, autres) / n;
    var derriere = c;
    var pire = 0.5 * (loin - proche);
    for (var i = 0; i < 9; i++) {
        let v = textureLoad(ancien, clamp(ici + vec2i(i % 3, i / 3) - 1, vec2i(0), vec2i(image.taille.xy) - 1), 0);
        let ecart = abs(relire_distance(v.a) - loin);
        if v.a > 0.0 && ecart < pire {
            pire = ecart;
            derriere = v.rgb;
        }
    }
    return mix(c, derriere, n / dot(vus, vec4f(1.0)));
}

// Pose ce sol dans l'image, avec ses bords.
@fragment
fn poser_lisse(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let part = lire_maillage(rayon(place.xy), place.xy).part * corps.d0.w;
    if part <= 0.0 {
        discard;
    }
    return vec4f(exposer(deux_sols(vec2i(place.xy))) * part, part);
}
