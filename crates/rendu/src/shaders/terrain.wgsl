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
    // place dans `hauteurs`.
    points: array<vec4f, 16>,
};
@group(0) @binding(0) var<uniform> vue: VueSol;
@group(0) @binding(1) var<storage, read> parcelles: array<Parcelle>;
// Par parcelle : la hauteur de chaque sommet [m], puis d'un sur deux au niveau plus large. `hauteurs.wgsl`.
@group(0) @binding(2) var<storage, read> hauteurs: array<f32>;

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
    // Depuis la caméra, dans les axes du corps [m], au centre du point d'image : c'est par là que passe le rayon qui s'en sert.
    @location(0) p: vec3f,
    // Le même, dans la partie du point que couvre le triangle.
    @location(1) @interpolate(perspective, centroid) couvert: vec3f,
};
@vertex
fn poser(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Sommet {
    let cotes = u32(MAILLES) + 1u;
    // Après la grille, sa jupe : les mêmes points, plus bas.
    let rang = i % (cotes * cotes);
    let g = vec2f(f32(rang % cotes), f32(rang / cotes));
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
    // Une maille rétrécit vers les coins du cube, et la portée avec elle : `etroitesse` dans `terrain.rs`.
    let m = max(abs(n.x), max(abs(n.y), abs(n.z)));
    let fondu = clamp((distance / (portee * m * sqrt(m)) - DEBUT_FONDU) / (1.0 - DEBUT_FONDU), 0.0, 1.0);
    uv -= fract(g * 0.5) * (2.0 / MAILLES) * fondu;
    st = coin + uv * cote;
    n = direction_de_face(face, st.x, st.y);
    // Sa hauteur glisse avec lui, en ligne droite.
    let c = u32(MAILLES);
    let debut = u32(parcelles[k].points[6].w) * ((c + 1u) * (c + 1u) + (c / 2u + 1u) * (c / 2u + 1u));
    let pair = vec2u(g) / 2u;
    let h = mix(hauteurs[debut + rang], hauteurs[debut + (c + 1u) * (c + 1u) + pair.y * (c / 2u + 1u) + pair.x], fondu);
    // Une maille de haut ferme toute fente : deux voisines diffèrent de moins d'un point d'image.
    let jupe = select(0.0, maille_ici * corps.rayons.x, i >= cotes * cotes);
    let p = surface(k, uv) + n * (h - jupe);
    return Sommet(vec4f(dot(p, vue.droite.xyz) * vue.droite.w, dot(p, vue.haut.xyz) * vue.haut.w, vue.avant.w, dot(p, vue.avant.xyz)), p, p);
}

// Distance de la caméra au sol, en espace unité. Zéro : pas de sol.
@fragment
fn distance_au_sol(s: Sommet) -> @location(0) vec4f {
    let au_centre = length(s.p / corps.rayons.xyz);
    let couvert = length(s.couvert / corps.rayons.xyz);
    // Prolongé jusqu'au centre, un triangle vu par la tranche part à l'infini et laisse un point noir. Partout ailleurs, le centre
    // est le bon : vu en biais de très loin, un demi-point d'écart enfonce le sol de plusieurs kilomètres.
    return vec4f(select(couvert, au_centre, abs(au_centre - couvert) < 0.03 * couvert && dot(s.p, s.couvert) > 0.0), 0.0, 0.0, 0.0);
}
