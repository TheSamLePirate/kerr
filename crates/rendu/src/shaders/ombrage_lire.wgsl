// Carte de l'ombre des nuages, vue depuis l'astre qui les éclaire : `ombrage.rs`. Un point de l'air s'y projette le long du rayon.
//
// Ce qui se range est la lumière qui passe, pas l'épaisseur : une moyenne de cases reste alors juste. Relue dans la lumière des volumes,
// une case à demi couverte passait pour un voile, et l'ombre d'un petit nuage noircissait tout le ciel alentour, sans un seul rayon.
struct Ombrage {
    // Repère au sol. est.w, nord.w : demi-côtés des deux premières étendues [rad].
    est: vec4f,
    nord: vec4f,
    // w : altitude du plan de la carte, sous tous les nuages [m].
    haut: vec4f,
    // Direction de l'astre. w : 1 si la carte est prête.
    source: vec4f,
    // Pour le calcul : altitude au-dessus de tous les nuages [m], première rangée, étendue. w : un si le relief fait
    // de l'ombre dans l'air, plus deux si les nuages en font.
    calcul: vec4f,
    // x : demi-côté de la troisième étendue [rad]. y : part de l'ombre du relief, selon l'altitude de la caméra.
    large: vec4f,
};

fn ombrage_de(o: Ombrage, quoi: u32) -> bool {
    return (u32(o.calcul.w) & quoi) != 0u;
}

// Direction d'une case, au sol.
fn place_ombrage(o: Ombrage, p: vec3f) -> vec2f {
    return vec2f(dot(p, o.est.xyz), dot(p, o.nord.xyz)) / max(dot(p, o.haut.xyz), 0.01);
}

// Autour de la caméra, puis plus loin : part de lumière directe, base et sommet de ce qui fait l'ombre, chacun compté pour l'ombre
// qu'il fait, et toute la lumière qui traverse. Une seconde tranche, au premier niveau, dit sous quelle altitude le relief cache l'astre.
@group(0) @binding(16) var ombrage_pres: texture_3d<f32>;
@group(0) @binding(17) var ombrage_loin: texture_3d<f32>;
@group(0) @binding(19) var ombrage_large: texture_3d<f32>;
@group(0) @binding(18) var<uniform> ombrage: Ombrage;

struct Ombree {
    // Lumière directe, puis toute celle qui traverse, même en désordre. Déjà comptées pour ce que la carte sait.
    v: vec2f,
    // Part que la carte ne connaît pas.
    reste: f32,
    // Part de l'astre que le relief laisse voir d'ici. Le sol a la sienne, plus fine : il ne s'en sert pas.
    libre: f32,
};
// Où le rayon qui passe en `p` coupe le plan de la carte. z : un s'il le coupe et si la carte est celle de cet astre.
fn sur_la_carte(p: vec3f, u: vec3f) -> vec3f {
    if ombrage.source.w <= 0.5 || dot(u, ombrage.source.xyz) <= 0.9999 {
        return vec3f(0.0);
    }
    // Sur la sphère. Sous cette forme, deux grands nombres ne se retranchent pas.
    let r = length(p);
    let plan = 1.0 + ombrage.haut.w * corps.a.x;
    let b = dot(p, u);
    let c = (plan - r) * (plan + r);
    let q = b * b + c;
    if b <= 0.0 || q <= 0.0 {
        return vec3f(0.0);
    }
    return vec3f(place_ombrage(ombrage, p + u * (c / (b + sqrt(q)))), 1.0);
}
// Ce qu'une case laisse à cette altitude. Au milieu ou au-dessus des nuages, seuls ceux qui restent plus haut font de l'ombre.
fn passe_ici(v: vec4f, h: f32) -> vec2f {
    let ombre = max(1.0 - v.x, 1.0e-3);
    let bas = v.y / ombre * PLAFOND;
    let haut = max(v.z / ombre * PLAFOND, bas + 50.0);
    let part = clamp((haut - h) / (haut - bas), 0.0, 1.0);
    return select(pow(max(v.xw, vec2f(1.0e-4)), vec2f(part)), v.xw, part >= 1.0);
}
// Part de l'astre que laisse une crête de cette altitude [m].
fn sous_la_crete(crete: f32, h: f32, large: f32) -> f32 {
    let doux = 30.0 + 0.5 * large / corps.a.x;
    return 1.0 - (1.0 - smoothstep(crete - doux, crete + doux, h)) * smoothstep(0.0, doux, crete);
}

// Lecture sans angles entre seize cases (spline cubique uniforme), en quatre prises. Lue entre quatre cases, l'ombre d'un petit nuage montrait
// leurs coins sur la mer.
fn lire_rond(i: i32, uv: vec2f) -> vec4f {
    let t = vec2f(textureDimensions(ombrage_pres).xy);
    let c = floor(uv * t - 0.5);
    let f = uv * t - 0.5 - c;
    let g = 1.0 - f;
    let a = (g * g * g + 4.0 + f * f * (3.0 * f - 6.0)) / 6.0;
    let b = 1.0 - a;
    // Place de chaque paire, là où le mélange ordinaire lui donne ses deux poids.
    let u = (c - 0.5 + (4.0 + f * f * (3.0 * f - 6.0)) / (6.0 * a)) / t;
    let v = (c + 1.5 + f * f * f / (6.0 * b)) / t;
    return a.y * (a.x * lire_carte(i, u, 0.25, 0.0) + b.x * lire_carte(i, vec2f(v.x, u.y), 0.25, 0.0)) + b.y * (a.x * lire_carte(i, vec2f(u.x, v.y), 0.25, 0.0) + b.x * lire_carte(i, v, 0.25, 0.0));
}
// `z` : tranche. Un quart : les nuages. Trois quarts : le relief.
fn lire_carte(i: i32, uv: vec2f, z: f32, niveau: f32) -> vec4f {
    if i == 0 {
        return textureSampleLevel(ombrage_pres, lisse, vec3f(uv, z), niveau);
    } else if i == 1 {
        return textureSampleLevel(ombrage_loin, lisse, vec3f(uv, z), niveau);
    }
    return textureSampleLevel(ombrage_large, lisse, vec3f(uv, z), niveau);
}

// `u` : vers l'astre. `travers` : largeur à moyenner, en travers des rayons. `rond` : pour le sol, où le contour d'une ombre se voit.
fn lire_ombrage(p: vec3f, u: vec3f, travers: f32, rond: bool) -> Ombree {
    let h = altitude(p);
    var o = vec2f(0.0);
    var reste = 1.0;
    var libre = 1.0;
    let place = sur_la_carte(p, u);
    if place.z > 0.0 {
        for (var i = 0; i < 3 && reste > 0.0; i++) {
            let demi = vec3f(ombrage.est.w, ombrage.nord.w, ombrage.large.x)[i];
            let t = place.xy / demi;
            let dedans = reste * (1.0 - smoothstep(0.85, 0.98, max(abs(t.x), abs(t.y))));
            if dedans <= 0.0 {
                continue;
            }
            let case_ici = 2.0 * demi / f32(textureDimensions(ombrage_pres).x);
            let niveau = clamp(log2(max(travers / case_ici, 1.0)), 0.0, 5.0);
            let lieu = t * 0.5 + 0.5;
            var v = vec4f(0.0);
            let angles = select(1.0, min(niveau, 1.0), rond);
            if angles > 0.0 {
                v = angles * lire_carte(i, lieu, 0.25, niveau);
            }
            if angles < 1.0 {
                v += (1.0 - angles) * lire_rond(i, lieu);
            }
            o += dedans * passe_ici(v, h);
            reste -= dedans;
            if ombrage_de(ombrage, 1u) && ombrage.large.y > 0.0 {
                let crete = lire_carte(i, lieu, 0.75, 0.0).x * PLAFOND;
                libre -= ombrage.large.y * dedans * (1.0 - sous_la_crete(crete, h, max(travers, case_ici)));
            }
        }
    }
    return Ombree(o, reste, libre);
}
