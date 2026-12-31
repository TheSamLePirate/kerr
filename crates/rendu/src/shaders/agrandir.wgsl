// Image développée plus petite que l'écran, agrandie en suivant les contours. D'après EASU de FidelityFX Super Resolution 1 (AMD, MIT, voir
// AVIS-TIERS.md) : douze points autour, pesés par un noyau de Lanczos étiré le long du contour et serré en travers.

@group(0) @binding(0) var petite: texture_2d<f32>;
// Largeur et hauteur de l'image, puis de l'écran [points].
@group(0) @binding(1) var<uniform> tailles: vec4f;

@vertex
fn ecran(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

fn prendre(p: vec2i) -> vec3f {
    return textureLoad(petite, clamp(p, vec2i(0), vec2i(tailles.xy) - 1), 0).rgb;
}
fn clarte(c: vec3f) -> f32 {
    return 0.5 * (c.r + c.b) + c.g;
}

// Direction et netteté du contour autour d'un point `c`, d'après ses quatre voisins. x, y : direction. z : netteté, de zéro à un.
fn contour(haut: f32, gauche: f32, c: f32, droite: f32, bas: f32) -> vec3f {
    let d = vec2f(droite - gauche, bas - haut);
    let pire = max(vec2f(max(abs(droite - c), abs(c - gauche)), max(abs(bas - c), abs(c - haut))), vec2f(1e-5));
    let net = clamp(abs(d) / pire, vec2f(0.0), vec2f(1.0));
    return vec3f(d, dot(net, net));
}

@fragment
fn agrandir(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let q = place.xy * tailles.xy / tailles.zw - 0.5;
    let coin = floor(q);
    let u = q - coin;
    let o = vec2i(coin);
    //      b c
    //    e f g h
    //    i j k l
    //      n o
    let ou = array<vec2i, 12>(
        vec2i(0, -1), vec2i(1, -1),
        vec2i(-1, 0), vec2i(0, 0), vec2i(1, 0), vec2i(2, 0),
        vec2i(-1, 1), vec2i(0, 1), vec2i(1, 1), vec2i(2, 1),
        vec2i(0, 2), vec2i(1, 2),
    );
    var c: array<vec3f, 12>;
    var l: array<f32, 12>;
    for (var i = 0; i < 12; i++) {
        c[i] = prendre(o + ou[i]);
        l[i] = clarte(c[i]);
    }
    let s = contour(l[0], l[2], l[3], l[4], l[7]) * ((1.0 - u.x) * (1.0 - u.y))
        + contour(l[1], l[3], l[4], l[5], l[8]) * (u.x * (1.0 - u.y))
        + contour(l[3], l[6], l[7], l[8], l[10]) * ((1.0 - u.x) * u.y)
        + contour(l[4], l[7], l[8], l[9], l[11]) * (u.x * u.y);
    let long2 = dot(s.xy, s.xy);
    let dir = select(vec2f(1.0, 0.0), s.xy / sqrt(max(long2, 1e-12)), long2 > 1.0 / 32768.0);
    let net = 0.25 * s.z * s.z;
    let etire = 1.0 / max(abs(dir.x), abs(dir.y));
    let serre = vec2f(1.0 + (etire - 1.0) * net, 1.0 - 0.5 * net);
    let lobe = 0.5 - 0.29 * net;
    var somme = vec3f(0.0);
    var poids = 0.0;
    for (var i = 0; i < 12; i++) {
        let e = vec2f(ou[i]) - u;
        let v = vec2f(dot(e, dir), dot(e, vec2f(-dir.y, dir.x))) * serre;
        let d2 = min(dot(v, v), 1.0 / lobe);
        let a = 0.4 * d2 - 1.0;
        let b = lobe * d2 - 1.0;
        let w = (1.5625 * a * a - 0.5625) * b * b;
        somme += c[i] * w;
        poids += w;
    }
    // Jamais plus clair ni plus sombre que les quatre points les plus proches : aucun liseré.
    let bas = min(min(c[3], c[4]), min(c[7], c[8]));
    let haut = max(max(c[3], c[4]), max(c[7], c[8]));
    return vec4f(clamp(somme / poids, bas, haut) + bruit(vec2u(place.xy)) / 255.0, 1.0);
}
