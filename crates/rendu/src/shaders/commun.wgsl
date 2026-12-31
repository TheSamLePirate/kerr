// Partagé par toutes les passes. Luminances en cd/m², éclairements en lux, multipliés par l'exposition à l'écriture.

// Plus grande valeur écrite : sous le maximum du demi-flottant, pour que les sommes restent finies.
const ECRETAGE = 60000.0;

struct Image {
    // Largeur, hauteur [points], distance focale [points], années depuis J2000.
    taille: vec4f,
    // Axes de la caméra en axes inertiels : droite, haut, arrière. droite.w : plus petite exposition du ciel étoilé.
    // haut.w : effets allumés, un bit chacun. arriere.w : pas du volume des nuages, zéro pour des nuages plats.
    droite: vec4f,
    haut: vec4f,
    arriere: vec4f,
    // Vitesse de l'observateur rapportée à c. w : part de lumière diffusée par l'optique.
    beta: vec4f,
    // Points que calcule la passe des nuages : décalage dans l'image, points d'image par point calculé, rang de l'image.
    demi: vec4f,
};

struct Exposition {
    // Facteur appliqué aux luminances de cette image.
    facteur: f32,
    // Luminance de référence mesurée [cd/m²].
    mesure: f32,
    reserve: vec2f,
};

@group(0) @binding(0) var<uniform> image: Image;
@group(0) @binding(1) var<storage, read> exposition: Exposition;
// Distance de la caméra au sol en triangles, en espace unité. Zéro : pas de sol.
@group(0) @binding(2) var sol_vu: texture_multisampled_2d<f32>;

// Cadrage du volume d'air. Espace unité. `aerien_lire.wgsl`.
struct Aerien {
    // Verticale sous la caméra. w : hauteur de l'horizon [rad], négative.
    haut: vec4f,
    // Vers l'avant, à plat. w : demi-ouverture en azimut.
    devant: vec4f,
    // Vers le côté, à plat. w : un si le volume sert, jusqu'à deux si les nuages font de l'ombre dans l'air. Sinon chaque point fait son trajet, avec -w fois plus de pas.
    cote: vec4f,
    // Étendue sous l'horizon, au-dessus, distance à l'horizon, distance au centre.
    bornes: vec4f,
};
// Lumière que l'air ajoute, brume de la première source sans sa phase, part qui passe.
@group(0) @binding(3) var volume_air: texture_3d<f32>;
@group(0) @binding(4) var volume_brume: texture_3d<f32>;
@group(0) @binding(5) var volume_passe: texture_3d<f32>;
@group(0) @binding(6) var<uniform> aerien: Aerien;
// Carrés qui bordent une crête : colonne, ligne. `cretes.wgsl` les trouve.
@group(0) @binding(7) var<storage, read> cretes: array<u32>;

// Effets que le joueur allume ou éteint. Mêmes rangs que `Effets::bits`.
const NUAGES = 1u;
const OMBRES_NUAGES = 2u;
const OMBRES_RELIEF = 4u;
const AIR = 8u;
const VILLES = 16u;
const REFLETS = 32u;
const RELIEF = 64u;
const DETAIL_LUNE = 128u;
const DETAIL_SOL = 256u;
fn effet(bit: u32) -> bool {
    return (u32(image.haut.w) & bit) != 0u;
}

fn exposer(luminance: vec3f) -> vec3f {
    return min(max(luminance, vec3f(0.0)) * exposition.facteur, vec3f(ECRETAGE));
}

// Le ciel étoilé garde au moins l'exposition d'un œil habitué au noir. Zéro : même exposition que le reste.
fn exposer_ciel(luminance: vec3f) -> vec3f {
    return min(max(luminance, vec3f(0.0)) * max(exposition.facteur, image.droite.w), vec3f(ECRETAGE));
}

// Triangle couvrant l'écran. Le rectangle utile est fixé par la découpe.
@vertex
fn plein_ecran(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}
