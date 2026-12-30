// Lumière diffusée par l'optique : chaîne de réductions puis d'agrandissements, sans seuil. L'énergie est conservée.

@group(0) @binding(0) var entree: texture_2d<f32>;
@group(0) @binding(1) var lisse: sampler;

struct Sommet {
    @builtin(position) place: vec4f,
    @location(0) uv: vec2f,
};
@vertex
fn ecran(@builtin(vertex_index) i: u32) -> Sommet {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Sommet(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}
fn lire(uv: vec2f) -> vec3f {
    return textureSampleLevel(entree, lisse, uv, 0.0).rgb;
}

// Treize lectures bilinéaires : un point brillant qui bouge ne fait pas battre le halo.
@fragment
fn reduire(s: Sommet) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(entree));
    let c = lire(s.uv);
    let croix = lire(s.uv + t * vec2f(-2.0, 0.0)) + lire(s.uv + t * vec2f(2.0, 0.0)) + lire(s.uv + t * vec2f(0.0, -2.0)) + lire(s.uv + t * vec2f(0.0, 2.0));
    let coins = lire(s.uv + t * vec2f(-2.0, -2.0)) + lire(s.uv + t * vec2f(2.0, -2.0)) + lire(s.uv + t * vec2f(-2.0, 2.0)) + lire(s.uv + t * vec2f(2.0, 2.0));
    let pres = lire(s.uv + t * vec2f(-1.0, -1.0)) + lire(s.uv + t * vec2f(1.0, -1.0)) + lire(s.uv + t * vec2f(-1.0, 1.0)) + lire(s.uv + t * vec2f(1.0, 1.0));
    return vec4f(c * 0.125 + croix * 0.0625 + coins * 0.03125 + pres * 0.125, 1.0);
}

// Tente 3 × 3, ajoutée au niveau plus fin par le mélange de la cible.
@fragment
fn agrandir(s: Sommet) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(entree));
    var c = lire(s.uv) * 4.0;
    c += (lire(s.uv + t * vec2f(-1.0, 0.0)) + lire(s.uv + t * vec2f(1.0, 0.0)) + lire(s.uv + t * vec2f(0.0, -1.0)) + lire(s.uv + t * vec2f(0.0, 1.0))) * 2.0;
    c += lire(s.uv + t * vec2f(-1.0, -1.0)) + lire(s.uv + t * vec2f(1.0, -1.0)) + lire(s.uv + t * vec2f(-1.0, 1.0)) + lire(s.uv + t * vec2f(1.0, 1.0));
    return vec4f(c / 16.0, 1.0);
}
