// Image développée plus petite que l'écran, agrandie en suivant les contours. D'après EASU de FidelityFX Super Resolution 1 (AMD, MIT, voir
// AVIS-TIERS.md) : douze points autour, pesés par un noyau de Lanczos étiré le long du contour et serré en travers. Quatre à la fois.

@group(0) @binding(0) var petite: texture_2d<f32>;
// Largeur et hauteur de l'image, puis de l'écran [points].
@group(0) @binding(1) var<uniform> tailles: vec4f;
@group(0) @binding(2) var lisse: sampler;

@vertex
fn ecran(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// Sous cet écart entre voisins, il n'y a pas de contour à suivre.
const UNI = 2.0 / 255.0;

// Direction et netteté du contour autour d'un point `c`, d'après ses quatre voisins. x, y : direction. z : netteté, de zéro à un.
fn contour(haut: f32, gauche: f32, c: f32, droite: f32, bas: f32) -> vec3f {
    let d = vec2f(droite - gauche, bas - haut);
    let pire = max(vec2f(max(abs(droite - c), abs(c - gauche)), max(abs(bas - c), abs(c - haut))), vec2f(1e-5));
    let net = clamp(abs(d) / pire, vec2f(0.0), vec2f(1.0));
    return vec3f(d, dot(net, net));
}

struct Noyau {
    dir: vec2f,
    serre: vec2f,
    lobe: f32,
};
// Poids de quatre points, à ces distances.
fn peser(n: Noyau, x: vec4f, y: vec4f) -> vec4f {
    let u = (x * n.dir.x + y * n.dir.y) * n.serre.x;
    let v = (y * n.dir.x - x * n.dir.y) * n.serre.y;
    let d2 = min(u * u + v * v, vec4f(1.0 / n.lobe));
    let a = 0.4 * d2 - 1.0;
    let b = n.lobe * d2 - 1.0;
    return (1.5625 * a * a - 0.5625) * b * b;
}

@fragment
fn agrandir(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let grain = bruit(vec2u(place.xy)) / 255.0;
    let q = place.xy * tailles.xy / tailles.zw - 0.5;
    let o = floor(q);
    let u = q - o;
    //      b c
    //    e f g h
    //    i j k l
    //      n o
    // Une lecture par carré de quatre, dans l'ordre bas gauche, bas droite, haut droite, haut gauche.
    let t = 1.0 / tailles.xy;
    let p_bc = (o + vec2f(1.0, -1.0)) * t;
    let p_ef = (o + vec2f(0.0, 1.0)) * t;
    let p_gh = (o + vec2f(2.0, 1.0)) * t;
    let p_no = (o + vec2f(1.0, 3.0)) * t;
    // Le vert suffit à trouver les contours.
    let v_bc = textureGather(1, petite, lisse, p_bc);
    let v_ef = textureGather(1, petite, lisse, p_ef);
    let v_gh = textureGather(1, petite, lisse, p_gh);
    let v_no = textureGather(1, petite, lisse, p_no);
    // Les quatre points les plus proches : f g j k.
    let r_ef = textureGather(0, petite, lisse, p_ef);
    let r_gh = textureGather(0, petite, lisse, p_gh);
    let b_ef = textureGather(2, petite, lisse, p_ef);
    let b_gh = textureGather(2, petite, lisse, p_gh);
    let bas = vec3f(
        min(min(r_ef.y, r_ef.z), min(r_gh.x, r_gh.w)),
        min(min(v_ef.y, v_ef.z), min(v_gh.x, v_gh.w)),
        min(min(b_ef.y, b_ef.z), min(b_gh.x, b_gh.w)),
    );
    let haut = vec3f(
        max(max(r_ef.y, r_ef.z), max(r_gh.x, r_gh.w)),
        max(max(v_ef.y, v_ef.z), max(v_gh.x, v_gh.w)),
        max(max(b_ef.y, b_ef.z), max(b_gh.x, b_gh.w)),
    );
    if all(haut - bas < vec3f(UNI)) {
        let w = vec4f((1.0 - u.x) * (1.0 - u.y), u.x * (1.0 - u.y), (1.0 - u.x) * u.y, u.x * u.y);
        let uni = vec3f(
            dot(w, vec4f(r_ef.z, r_gh.w, r_ef.y, r_gh.x)),
            dot(w, vec4f(v_ef.z, v_gh.w, v_ef.y, v_gh.x)),
            dot(w, vec4f(b_ef.z, b_gh.w, b_ef.y, b_gh.x)),
        );
        return vec4f(uni + grain, 1.0);
    }
    let s = contour(v_bc.x, v_ef.w, v_ef.z, v_gh.w, v_ef.y) * ((1.0 - u.x) * (1.0 - u.y))
        + contour(v_bc.y, v_ef.z, v_gh.w, v_gh.z, v_gh.x) * (u.x * (1.0 - u.y))
        + contour(v_ef.z, v_ef.x, v_ef.y, v_gh.x, v_no.w) * ((1.0 - u.x) * u.y)
        + contour(v_gh.w, v_ef.y, v_gh.x, v_gh.y, v_no.z) * (u.x * u.y);
    let long2 = dot(s.xy, s.xy);
    let dir = select(vec2f(1.0, 0.0), s.xy / sqrt(max(long2, 1e-12)), long2 > 1.0 / 32768.0);
    let net = 0.25 * s.z * s.z;
    let etire = 1.0 / max(abs(dir.x), abs(dir.y));
    let n = Noyau(dir, vec2f(1.0 + (etire - 1.0) * net, 1.0 - 0.5 * net), 0.5 - 0.29 * net);
    let x = vec4f(0.0, 1.0, 1.0, 0.0) - u.x;
    let y = vec4f(1.0, 1.0, 0.0, 0.0) - u.y;
    // Des carrés du haut et du bas, une seule rangée compte.
    let w_bc = peser(n, x, y - 2.0) * vec4f(1.0, 1.0, 0.0, 0.0);
    let w_ef = peser(n, x - 1.0, y);
    let w_gh = peser(n, x + 1.0, y);
    let w_no = peser(n, x, y + 2.0) * vec4f(0.0, 0.0, 1.0, 1.0);
    let somme = vec3f(
        dot(w_bc, textureGather(0, petite, lisse, p_bc)) + dot(w_ef, r_ef) + dot(w_gh, r_gh) + dot(w_no, textureGather(0, petite, lisse, p_no)),
        dot(w_bc, v_bc) + dot(w_ef, v_ef) + dot(w_gh, v_gh) + dot(w_no, v_no),
        dot(w_bc, textureGather(2, petite, lisse, p_bc)) + dot(w_ef, b_ef) + dot(w_gh, b_gh) + dot(w_no, textureGather(2, petite, lisse, p_no)),
    );
    let poids = dot(w_bc + w_ef + w_gh + w_no, vec4f(1.0));
    // Jamais plus clair ni plus sombre que les quatre points les plus proches : aucun liseré.
    return vec4f(clamp(somme / poids, bas, haut) + grain, 1.0);
}
