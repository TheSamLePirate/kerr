// Image de l'écran ramenée à la taille du film. Quatre prises entre les points : chaque point du film couvre tout ce qu'il remplace, tant que
// l'écran n'est pas plus de quatre fois plus large.
@group(0) @binding(0) var ecran: texture_2d<f32>;
@group(0) @binding(1) var lisse: sampler;

@vertex
fn couvrir(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// Taille du film [points].
override LARGEUR: f32;
override HAUTEUR: f32;

@fragment
fn reduire(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let t = vec2f(LARGEUR, HAUTEUR);
    // Jamais plus serré que les points de l'écran : à taille égale, l'image passe intacte.
    let e = 0.25 * max(1.0 / t - 1.0 / vec2f(textureDimensions(ecran)), vec2f(0.0));
    let c = place.xy / t;
    var somme = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let d = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0);
        somme += textureSampleLevel(ecran, lisse, c + d * e, 0.0).rgb;
    }
    return vec4f(0.25 * somme, 1.0);
}
