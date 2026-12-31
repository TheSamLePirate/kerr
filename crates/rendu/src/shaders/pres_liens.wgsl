// Nuages proches : trois volumes emboîtés autour de la caméra, du plus fin au plus large. `pres.rs`.
struct Proche {
    // Repère au sol. est.w : demi-côté [rad]. nord.w, haut.w : altitudes du bas et du haut du volume [m].
    est: vec4f,
    nord: vec4f,
    haut: vec4f,
    // Direction de l'astre qui l'éclaire. w : première tranche à calculer.
    source: vec4f,
    // x : sa part dans l'image, zéro s'il n'est pas prêt. y : côté d'une case de forme [km].
    etat: vec4f,
};
@group(3) @binding(8) var forme_0: texture_3d<f32>;
@group(3) @binding(9) var forme_1: texture_3d<f32>;
@group(3) @binding(10) var forme_2: texture_3d<f32>;
@group(3) @binding(11) var eclat_0: texture_3d<f32>;
@group(3) @binding(12) var eclat_1: texture_3d<f32>;
@group(3) @binding(13) var eclat_2: texture_3d<f32>;
@group(3) @binding(14) var<uniform> proches: array<Proche, 3>;

// Place dans un volume proche, de 0 à 1. w : 1 dedans, 0 dehors, un fondu au bord.
fn place_pres(b: Proche, p: vec3f) -> vec4f {
    let l = length(p);
    let w = p / l;
    let z = dot(w, b.haut.xyz);
    let t = vec2f(dot(w, b.est.xyz), dot(w, b.nord.xyz)) / (max(z, 0.01) * b.est.w);
    let v = ((l - 1.0) / corps.a.x - b.nord.w) / max(b.haut.w - b.nord.w, 1.0);
    let bord = 1.0 - smoothstep(0.82, 0.97, max(abs(t.x), abs(t.y)));
    return vec4f(t * 0.5 + 0.5, v, select(0.0, bord * b.etat.x, z > 0.5));
}
// Plus basse base des volumes prêts [m]. Le petit peut manquer, sans nuage tout près, quand les grands en portent.
fn bas_pres() -> f32 {
    var bas = 1.0e6;
    for (var i = 0; i < 3; i++) {
        if proches[i].etat.x > 0.0 {
            bas = min(bas, proches[i].nord.w);
        }
    }
    return bas;
}
fn part_pres(p: vec3f) -> f32 {
    if !PROCHES {
        return 0.0;
    }
    return max(max(place_pres(proches[0], p).w, place_pres(proches[1], p).w), place_pres(proches[2], p).w);
}

struct Lue {
    f: vec4f,
    // Côté des cases lues [km]. Zéro : hors des volumes.
    garde: f32,
};
// Au bord d'un volume, chaque rayon passe au suivant à une distance tirée au sort : le raccord se fond. De même en altitude, avec le
// calcul lointain.
var<private> TIRAGE: f32 = 0.0;
fn lire_forme(p: vec3f) -> Lue {
    if !PROCHES {
        return Lue(vec4f(0.0), 0.0);
    }
    for (var i = 0; i < 3; i++) {
        let v = place_pres(proches[i], p);
        if v.w <= TIRAGE {
            continue;
        }
        let garde = proches[i].etat.y;
        // Au-dessus et au-dessous du volume, rien : la distance est celle de la hauteur.
        let dehors = max(v.z - 1.0, -v.z) * 0.001 * (proches[i].haut.w - proches[i].nord.w);
        if dehors > 0.0 {
            return Lue(vec4f(-1.0, -dehors, 0.22, 0.5), garde);
        }
        if i == 0 { return Lue(textureSampleLevel(forme_0, lisse, v.xyz, 0.0), garde); }
        if i == 1 { return Lue(textureSampleLevel(forme_1, lisse, v.xyz, 0.0), garde); }
        return Lue(textureSampleLevel(forme_2, lisse, v.xyz, 0.0), garde);
    }
    return Lue(vec4f(0.0), 0.0);
}

struct Relue {
    // Astre visible, ciel ouvert, masse éclairée, lumière d'en bas.
    v: vec4f,
    part: f32,
};
// Lumière venue de `u`. `niveau` : flou voulu, compté en cases du volume le plus fin.
fn relire_pres(p: vec3f, u: vec3f, niveau: f32) -> Relue {
    return relire_vers(p, u, niveau, 0.0);
}
// La même depuis le dessous des volumes : l'air clair n'y est pas rangé, et chacun a sa propre base. `mu` : hauteur de la
// source, le trajet la suit jusqu'à la base de chaque volume. Zéro : le point est déjà à sa place.
fn relire_vers(p: vec3f, u: vec3f, niveau: f32, mu: f32) -> Relue {
    const LIBRE = vec4f(1.0, 1.0, 0.0, 1.0);
    var r = Relue(vec4f(0.0), 0.0);
    // Chaque volume complète le bord fondu du précédent.
    for (var i = 0; i < 3 && r.part < 1.0; i++) {
        var q = p;
        if mu > 0.0 {
            q += u * (max(proches[i].nord.w * corps.a.x - (length(p) - 1.0), 0.0) / mu);
        }
        let v = place_pres(proches[i], q);
        if v.w <= 0.0 || dot(u, proches[i].source.xyz) < 0.9999 {
            continue;
        }
        let n = max(niveau - 1.8 * f32(i), 0.0);
        var e: vec4f;
        if i == 0 { e = textureSampleLevel(eclat_0, lisse, v.xyz, n); } else if i == 1 { e = textureSampleLevel(eclat_1, lisse, v.xyz, n); } else { e = textureSampleLevel(eclat_2, lisse, v.xyz, n); }
        // Au-dessus du volume, rien ne gêne plus.
        e = mix(e, LIBRE, smoothstep(0.98, 1.02, v.z));
        let part = (1.0 - r.part) * v.w;
        r.v += part * e;
        r.part += part;
    }
    if r.part > 0.0 {
        r.v /= r.part;
    } else {
        r.v = LIBRE;
    }
    return r;
}
