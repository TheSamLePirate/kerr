// Trois tables calculées une fois par atmosphère : transmission, diffusion multiple, éclairement du sol par le ciel.

@group(0) @binding(0) var<uniform> air: Air;
@group(0) @binding(1) var sortie: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var transmission: texture_2d<f32>;
@group(0) @binding(3) var diffusion: texture_2d<f32>;
@group(0) @binding(4) var filtre: sampler;

@compute @workgroup_size(8, 8)
fn calculer_transmission(@builtin(global_invocation_id) id: vec3u) {
    let t = vec2f(textureDimensions(sortie));
    let x = vec2f(id.xy) / (t - 1.0);
    let sommet = air.bornes.x;
    let H = sqrt(sommet * sommet - 1.0);
    let rho = H * x.y;
    let r = sqrt(rho * rho + 1.0);
    let d = (sommet - r) + x.x * (rho + H - (sommet - r));
    let mu = select((H * H - rho * rho - d * d) / (2.0 * r * d), 1.0, d <= 0.0);
    // Trapèzes : exact pour des couches plus épaisses que le pas, vérifié contre une intégration fine sur processeur.
    var somme = vec3f(0.0);
    let n = 256;
    for (var i = 0; i <= n; i++) {
        let s = d * f32(i) / f32(n);
        let h = sqrt(max(s * s + 2.0 * r * mu * s + r * r, 1.0)) - 1.0;
        somme += milieu(air, h).extinction * select(1.0, 0.5, i == 0 || i == n);
    }
    textureStore(sortie, id.xy, vec4f(exp(-somme * d / f32(n)), 1.0));
}

fn transmettre(r: f32, mu: f32) -> vec3f {
    if mu < cosinus_horizon(r) {
        return vec3f(0.0);
    }
    return textureSampleLevel(transmission, filtre, place_transmission(air, r, mu), 0.0).rgb;
}

// Hillaire, 2020 : ordres supérieurs supposés isotropes, sommés en série géométrique.
@compute @workgroup_size(8, 8)
fn calculer_diffusion(@builtin(global_invocation_id) id: vec3u) {
    let t = vec2f(textureDimensions(sortie));
    let x = vec2f(id.xy) / (t - 1.0);
    let mus = x.x * 2.0 - 1.0;
    let r = 1.0 + clamp(x.y, 0.002, 0.998) * (air.bornes.x - 1.0);
    let soleil = vec3f(sqrt(max(1.0 - mus * mus, 0.0)), 0.0, mus);
    let o = vec3f(0.0, 0.0, r);
    var recue = vec3f(0.0);
    var renvoi = vec3f(0.0);
    let n = 8;
    for (var i = 0; i < n * n; i++) {
        let u = (f32(i / n) + 0.5) / f32(n);
        let v = (f32(i % n) + 0.5) / f32(n);
        let c = 1.0 - 2.0 * u;
        let s = sqrt(1.0 - c * c);
        let d = vec3f(s * cos(2.0 * PI * v), s * sin(2.0 * PI * v), c);
        let sol = c < cosinus_horizon(r);
        let a = r * c;
        let bas = -a - sqrt(max(a * a - r * r + 1.0, 0.0));
        let haut = -a + sqrt(max(a * a - r * r + air.bornes.x * air.bornes.x, 0.0));
        let longueur = select(haut, bas, sol);
        var passe = vec3f(1.0);
        let pas = 40;
        for (var k = 0; k < pas; k++) {
            let dt = longueur / f32(pas);
            let p = o + d * (dt * (f32(k) + 0.5));
            let rp = length(p);
            let m = milieu(air, rp - 1.0);
            let diffuse = m.molecules + m.aerosols;
            let etape = exp(-m.extinction * dt);
            let direct = transmettre(rp, dot(p, soleil) / rp) * diffuse / (4.0 * PI);
            let part = passe * dt * part_sortie(m.extinction * dt);
            recue += direct * part;
            renvoi += diffuse * part;
            passe *= etape;
        }
        if sol {
            // Sol d'albédo 0,3 : la moyenne terrestre.
            let p = normalize(o + d * longueur);
            recue += passe * transmettre(1.0, dot(p, soleil)) * max(dot(p, soleil), 0.0) * 0.3 / PI;
        }
    }
    let ordre2 = recue / f32(n * n);
    let f = renvoi / f32(n * n);
    textureStore(sortie, id.xy, vec4f(ordre2 / (1.0 - f), 1.0));
}

// Éclairement horizontal reçu du ciel entier, sans le direct. Abscisse : µ du soleil. Ordonnée : altitude jusqu'à 20 %.
@compute @workgroup_size(8, 8)
fn calculer_ciel(@builtin(global_invocation_id) id: vec3u) {
    let t = vec2f(textureDimensions(sortie));
    let x = vec2f(id.xy) / (t - 1.0);
    let mus = x.x * 1.35 - 0.35;
    let r = 1.0 + x.y * 0.2 * (air.bornes.x - 1.0);
    let soleil = vec3f(sqrt(max(1.0 - mus * mus, 0.0)), 0.0, mus);
    let o = vec3f(0.0, 0.0, r);
    var somme = vec3f(0.0);
    let n = 16;
    for (var i = 0; i < n * n; i++) {
        // Tirage en cosinus : chaque direction pèse autant dans l'éclairement.
        let c = sqrt((f32(i / n) + 0.5) / f32(n));
        let s = sqrt(1.0 - c * c);
        let a = 2.0 * PI * (f32(i % n) + 0.5) / f32(n);
        let d = vec3f(s * cos(a), s * sin(a), c);
        let longueur = -r * c + sqrt(r * r * (c * c - 1.0) + air.bornes.x * air.bornes.x);
        let angle = dot(d, soleil);
        let pm = phase_molecules(angle);
        let pa = phase_aerosols(air.aerosols.w, angle);
        var passe = vec3f(1.0);
        let pas = 32;
        for (var k = 0; k < pas; k++) {
            // Pas serrés près du sol, où l'air est dense.
            let u0 = f32(k) / f32(pas);
            let u1 = f32(k + 1) / f32(pas);
            let dt = longueur * (u1 * u1 - u0 * u0);
            let p = o + d * (longueur * 0.5 * (u1 * u1 + u0 * u0));
            let rp = length(p);
            let m = milieu(air, rp - 1.0);
            let ms = dot(p, soleil) / rp;
            let multiple = textureSampleLevel(diffusion, filtre, place_diffusion(rp, ms), 0.0).rgb;
            let source = transmettre(rp, ms) * (m.molecules * pm + m.aerosols * pa) + multiple * (m.molecules + m.aerosols);
            let etape = exp(-m.extinction * dt);
            somme += passe * source * dt * part_sortie(m.extinction * dt);
            passe *= etape;
        }
    }
    textureStore(sortie, id.xy, vec4f(somme * PI / f32(n * n), 1.0));
}

fn place_diffusion(r: f32, mus: f32) -> vec2f {
    let t = vec2f(32.0);
    return (vec2f(mus * 0.5 + 0.5, (r - 1.0) / (air.bornes.x - 1.0)) * (t - 1.0) + 0.5) / t;
}
