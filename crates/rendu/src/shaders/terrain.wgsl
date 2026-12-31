// Sol en triangles. Il ne rend qu'une distance : la couleur et la lumière viennent ensuite, une fois par point d'image.
//
// Chaque parcelle donne seize points de l'ellipsoïde, calculés en double précision depuis la caméra. Le programme n'ajoute
// que de petits nombres : au ras du sol comme en orbite, un sommet tient sa place à bien moins d'un point près.

struct VueSol {
    // Axes de la caméra dans ceux du corps. w : échelle vers l'image, en largeur puis en hauteur ; plan proche [m].
    droite: vec4f,
    haut: vec4f,
    avant: vec4f,
    // Altitude d'où se comptent les distances [m].
    reference: vec4f,
};
struct Parcelle {
    // Lignes de quatre points [m]. En w : face, abscisse et ordonnée du coin, côté [−1, 1], maille [rad], portée [m], puis
    // coin en tuiles du niveau 16, compte et reste, et côté dans cette unité.
    points: array<vec4f, 16>,
};
@group(0) @binding(0) var<uniform> vue: VueSol;
@group(0) @binding(1) var<storage, read> parcelles: array<Parcelle>;

// Mailles par côté de parcelle. Même nombre dans `terrain.rs`.
const MAILLES = 32.0;
// Part de la portée où une parcelle commence à prendre la forme du niveau plus large.
const DEBUT_FONDU = 0.8;

// Poids des quatre points, placés en 0, 1/3, 2/3 et 1.
fn poids(x: f32) -> vec4f {
    let a = x - 1.0 / 3.0;
    let b = x - 2.0 / 3.0;
    let c = x - 1.0;
    return vec4f(-4.5 * a * b * c, 13.5 * x * b * c, -13.5 * x * a * c, 4.5 * x * a * b);
}
fn surface(k: u32, uv: vec2f) -> vec3f {
    let x = poids(uv.x);
    let y = poids(uv.y);
    var p = vec3f(0.0);
    for (var j = 0u; j < 4u; j++) {
        for (var i = 0u; i < 4u; i++) {
            p += parcelles[k].points[4u * j + i].xyz * (x[i] * y[j]);
        }
    }
    return p;
}
struct Sommet {
    @builtin(position) place: vec4f,
    // Depuis la caméra, dans les axes du corps [m]. Lu dans la partie visible du triangle : prolongé au-delà d'un triangle vu par la
    // tranche, il partait à l'infini et laissait un point noir.
    @location(0) @interpolate(perspective, centroid) p: vec3f,
};
@vertex
fn poser(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Sommet {
    let cotes = u32(MAILLES) + 1u;
    let g = vec2f(f32(i % cotes), f32(i / cotes));
    let face = u32(parcelles[k].points[0].w);
    let coin = vec2f(parcelles[k].points[1].w, parcelles[k].points[2].w);
    let cote = parcelles[k].points[3].w;
    let maille_ici = parcelles[k].points[4].w;
    let portee = parcelles[k].points[5].w;
    var uv = g / MAILLES;
    var st = coin + uv * cote;
    var n = direction_de_face(face, st.x, st.y);
    // Plus loin, un sommet sur deux glisse sur son voisin : au bord de la portée, il ne reste que le niveau plus large.
    let distance = length(surface(k, uv) + n * vue.reference.x);
    let fondu = clamp((distance / portee - DEBUT_FONDU) / (1.0 - DEBUT_FONDU), 0.0, 1.0);
    uv -= fract(g * 0.5) * (2.0 / MAILLES) * fondu;
    st = coin + uv * cote;
    n = direction_de_face(face, st.x, st.y);
    let q = &parcelles[k];
    let lieu = Lieu(face, vec2i(vec2f((*q).points[6].w, (*q).points[7].w)), vec2f((*q).points[8].w, (*q).points[9].w) + uv * (*q).points[10].w);
    let h = hauteur_au(lieu, n, maille_ici * (1.0 + fondu)) / corps.a.x;
    let p = surface(k, uv) + n * h;
    return Sommet(vec4f(dot(p, vue.droite.xyz) * vue.droite.w, dot(p, vue.haut.xyz) * vue.haut.w, vue.avant.w, dot(p, vue.avant.xyz)), p);
}

// Distance de la caméra au sol, en espace unité. Zéro : pas de sol.
@fragment
fn distance_au_sol(s: Sommet) -> @location(0) vec4f {
    return vec4f(length(s.p / corps.rayons.xyz), 0.0, 0.0, 0.0);
}
