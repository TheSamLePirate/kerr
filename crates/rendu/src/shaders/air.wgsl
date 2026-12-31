// Air en couches. Espace unité : le rayon du corps vaut 1, les coefficients sont donnés par rayon.

struct Air {
    // Diffusion des molécules. w : inverse de leur hauteur d'échelle.
    molecules: vec4f,
    // Absorption de l'ozone. w : altitude du maximum.
    ozone: vec4f,
    // Aérosols : diffusion, extinction, inverse de la hauteur d'échelle, asymétrie.
    aerosols: vec4f,
    // Rayon du sommet, inverse de la demi-épaisseur d'ozone, sinus et cosinus réservés.
    bornes: vec4f,
};

struct Milieu {
    molecules: vec3f,
    aerosols: f32,
    extinction: vec3f,
};

fn milieu(air: Air, h: f32) -> Milieu {
    let m = air.molecules.xyz * exp(-h * air.molecules.w);
    let a = exp(-h * air.aerosols.z);
    let o = air.ozone.xyz * max(1.0 - abs(h - air.ozone.w) * air.bornes.y, 0.0);
    return Milieu(m, a * air.aerosols.x, m + a * air.aerosols.y + o);
}

// Part de sa lumière qu'une tranche d'épaisseur optique `x` laisse sortir, en moyenne : (1 − exp(−x)) / x. Vers le sommet de l'air, `x` vaut
// un dix-millionième et la soustraction n'avance plus que par marches de dix pour cent.
fn part_sortie(x: vec3f) -> vec3f {
    return select((1.0 - exp(-x)) / max(x, vec3f(1e-3)), 1.0 - x * (0.5 - x / 6.0), x < vec3f(0.01));
}

// Tables indexées par l'altitude h et le cosinus µ avec la verticale. Correspondance de Bruneton : fine vers l'horizon.
fn place_transmission(air: Air, r: f32, mu: f32) -> vec2f {
    let H = sqrt(air.bornes.x * air.bornes.x - 1.0);
    let rho = sqrt(max(r * r - 1.0, 0.0));
    let d = max(-r * mu + sqrt(max(r * r * (mu * mu - 1.0) + air.bornes.x * air.bornes.x, 0.0)), 0.0);
    let dmin = air.bornes.x - r;
    let dmax = rho + H;
    let t = vec2f(256.0, 64.0);
    return (vec2f((d - dmin) / (dmax - dmin), rho / H) * (t - 1.0) + 0.5) / t;
}

fn cosinus_horizon(r: f32) -> f32 {
    return -sqrt(max(1.0 - 1.0 / (r * r), 0.0));
}

fn phase_molecules(c: f32) -> f32 {
    return 3.0 / (16.0 * PI) * (1.0 + c * c);
}
// Cornette et Shanks : normalisée, avec le lobe vers l'avant des aérosols.
fn phase_aerosols(g: f32, c: f32) -> f32 {
    let k = 3.0 / (8.0 * PI) * (1.0 - g * g) / (2.0 + g * g);
    return k * (1.0 + c * c) / pow(max(1.0 + g * g - 2.0 * g * c, 1e-4), 1.5);
}
