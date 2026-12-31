// Carte de l'ombre des nuages, vue depuis l'astre qui les éclaire : `ombrage.rs`. Un point de l'air s'y projette le long du rayon.
//
// Ce qui se range est la lumière qui passe, pas l'épaisseur : une moyenne de cases reste alors juste. Relue dans la lumière des volumes,
// une case à demi couverte passait pour un voile, et l'ombre d'un petit nuage noircissait tout le ciel alentour, sans un seul rayon.
struct Ombrage {
    // Repère au sol. est.w, nord.w : demi-côtés des deux étendues [rad].
    est: vec4f,
    nord: vec4f,
    // w : altitude du plan de la carte, sous tous les nuages [m].
    haut: vec4f,
    // Direction de l'astre. w : 1 si la carte est prête.
    source: vec4f,
    // Pour le calcul : altitude au-dessus de tous les nuages [m], première rangée, étendue. w : un si le relief fait
    // de l'ombre dans l'air, plus deux si les nuages en font.
    calcul: vec4f,
    // x : demi-côté de la troisième étendue, que seul l'air lit [rad].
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

// `u` : vers l'astre. `travers` : largeur à moyenner, en travers des rayons.
fn lire_ombrage(p: vec3f, u: vec3f, travers: f32) -> Ombree {
    let h = altitude(p);
    var o = vec2f(0.0);
    var reste = 1.0;
    var libre = 1.0;
    let place = sur_la_carte(p, u);
    if place.z > 0.0 {
        for (var i = 0; i < 2 && reste > 0.0; i++) {
            let demi = select(ombrage.est.w, ombrage.nord.w, i == 1);
            let t = place.xy / demi;
            let dedans = reste * (1.0 - smoothstep(0.85, 0.98, max(abs(t.x), abs(t.y))));
            if dedans <= 0.0 {
                continue;
            }
            let case_ici = 2.0 * demi / f32(textureDimensions(ombrage_pres).x);
            let niveau = clamp(log2(max(travers / case_ici, 1.0)), 0.0, 5.0);
            let lieu = vec3f(t * 0.5 + 0.5, 0.25);
            var v: vec4f;
            if i == 0 { v = textureSampleLevel(ombrage_pres, lisse, lieu, niveau); } else { v = textureSampleLevel(ombrage_loin, lisse, lieu, niveau); }
            o += dedans * passe_ici(v, h);
            reste -= dedans;
            if ombrage_de(ombrage, 1u) {
                let en_haut = vec3f(lieu.xy, 0.75);
                var crete: f32;
                if i == 0 { crete = textureSampleLevel(ombrage_pres, lisse, en_haut, 0.0).x; } else { crete = textureSampleLevel(ombrage_loin, lisse, en_haut, 0.0).x; }
                libre -= dedans * (1.0 - sous_la_crete(crete * PLAFOND, h, max(travers, case_ici)));
            }
        }
    }
    return Ombree(o, reste, libre);
}
