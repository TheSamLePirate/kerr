// Remplissage des volumes proches : la forme d'abord, puis la matière moyenne de chaque case, puis la lumière qui la
// traverse. Cônes et poids d'après `bake.glsl` de cloud-lab (Lovis Odin, MIT).
@group(3) @binding(0) var forme_ecrite: texture_storage_3d<rgba16float, write>;
@group(3) @binding(1) var<uniform> ici: Proche;
@group(3) @binding(2) var ecrit: texture_storage_3d<rgba8unorm, write>;
// La forme pour la matière, la matière pour la lumière.
@group(3) @binding(3) var lu: texture_3d<f32>;

// Extinction rangée au plus [1/m].
const DENSE = 0.09;

fn point_pres(id: vec3u, t: vec3u) -> vec3f {
    let s = (vec2f(id.xy) + 0.5) / vec2f(t.xy) * 2.0 - 1.0;
    let n = normalize(ici.haut.xyz + ici.est.xyz * (s.x * ici.est.w) + ici.nord.xyz * (s.y * ici.est.w));
    let h = mix(ici.nord.w, ici.haut.w, (f32(id.z) + 0.5) / f32(t.z));
    return n * (1.0 + h * corps.a.x);
}

// Extinction au moins égale à celle-ci au cœur d'un nuage d'eau vu de près [1/m] : vingt mètres de vue, comme un cumulus.
// La mesure, moyennée sur des kilomètres, en donne moins et rendrait des bords de brume.
const COEUR = 0.045;
@compute @workgroup_size(8, 8, 1)
fn sculpter_pres(@builtin(global_invocation_id) id0: vec3u) {
    let id = id0 + vec3u(0u, 0u, u32(ici.source.w));
    let t = textureDimensions(forme_ecrite);
    if any(id >= t) {
        return;
    }
    textureStore(forme_ecrite, id, sculpter(point_pres(id, t), ici.etat.y, ici.etat.y, COEUR));
}

@compute @workgroup_size(8, 8, 1)
fn remplir(@builtin(global_invocation_id) id0: vec3u) {
    let id = id0 + vec3u(0u, 0u, u32(ici.source.w));
    let t = textureDimensions(ecrit);
    if any(id >= t) {
        return;
    }
    let f = textureSampleLevel(lu, lisse, (vec3f(id) + 0.5) / vec3f(t), 0.0);
    let case_ici = ici.etat.y * f32(textureDimensions(lu).x) / f32(t.x);
    let v = finir(f, point_pres(id, t) * (0.001 / corps.a.x), case_ici, ici.etat.y);
    // Une case à demi couverte arrête la moitié de la lumière.
    let part = clamp(0.5 + v.y / case_ici, 0.0, 1.0) * v.x;
    let e = part * f.y;
    textureStore(ecrit, id, vec4f(min(e / DENSE, 1.0), 1.0 - exp(-90.0 * e), 0.0, 1.0));
}

fn matiere_a(p: vec3f, niveau: f32) -> vec2f {
    let v = place_pres(ici, p);
    if v.z > 1.0 || v.z < 0.0 || any(abs(v.xy - 0.5) > vec2f(0.5)) {
        return vec2f(0.0);
    }
    return textureSampleLevel(lu, lisse, v.xyz, niveau).rg;
}

@compute @workgroup_size(8, 8, 1)
fn eclairer_pres(@builtin(global_invocation_id) id0: vec3u) {
    let id = id0 + vec3u(0u, 0u, u32(ici.source.w));
    let t = textureDimensions(ecrit);
    if any(id >= t) {
        return;
    }
    let p = point_pres(id, t);
    let n = normalize(p);
    let u = ici.source.xyz;
    let m = corps.a.x;
    // Côté d'une case [m].
    let case_ici = 2.0 * ici.est.w / f32(t.x) / m;
    var tau = 0.0;
    var s = max(63.0, 0.6 * case_ici);
    var q = p;
    for (var i = 0; i < 15; i++) {
        let milieu_ici = q + u * (0.49 * s * m);
        let v = place_pres(ici, milieu_ici);
        if v.z > 1.0 || altitude(milieu_ici) < -50.0 || tau > 85.0 {
            break;
        }
        if any(abs(v.xy - 0.5) > vec2f(0.49)) {
            // Au-delà du volume, le grand cache prend la suite.
            let loin = place_lueur(milieu_ici);
            if loin.w > 0.5 {
                tau += tau_lueur(textureSampleLevel(lueur, lisse, loin.xyz, 0.0).r);
            }
            break;
        }
        tau += s * DENSE * textureSampleLevel(lu, lisse, v.xyz, max(log2(0.5 * s / case_ici), 0.0)).r;
        q += u * (s * m);
        s *= 1.304;
    }
    let pas = log2(72.0 / case_ici);
    let couvert = 0.31 * matiere_a(p + n * (110.0 * m), max(1.0 + pas, 0.0)).g + 0.30 * matiere_a(p + n * (320.0 * m), max(2.0 + pas, 0.0)).g
        + 0.23 * matiere_a(p + n * (740.0 * m), max(3.0 + pas, 0.0)).g + 0.16 * matiere_a(p + n * (1540.0 * m), max(4.0 + pas, 0.0)).g;
    let masse = matiere_a(p, max(1.0 + pas, 0.0)).g;
    let cote = normalize(u - n * dot(u, n) + vec3f(1e-6));
    let dessous = 0.26 * matiere_a(p - n * (120.0 * m), max(1.0 + pas, 0.0)).g + 0.28 * matiere_a(p - n * (290.0 * m), max(2.0 + pas, 0.0)).g
        + 0.24 * matiere_a(p + (cote * 380.0 - n * 160.0) * m, max(2.0 + pas, 0.0)).g + 0.22 * matiere_a(p + (cote * 890.0 - n * 300.0) * m, max(3.0 + pas, 0.0)).g;
    textureStore(ecrit, id, vec4f(1.0 / (1.0 + 0.24 * tau), exp(-3.8 * couvert),
        masse * (0.67 * exp(-0.21 * tau) + 0.33 * exp(-0.047 * tau)), exp(-4.15 * dessous)));
}
