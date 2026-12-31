// Fond du ciel : Voie lactée, puis étoiles et planètes en points de flux constant. Dessiné après les corps, là où leur
// opacité laisse passer (canal alpha de la cible).

@group(1) @binding(0) var voie: texture_2d<f32>;
@group(1) @binding(1) var lisse: sampler;
// Six nombres par étoile : direction, mouvement par an. Puis éclairement [lux] par couleur.
struct Etoile {
    direction: vec4f,
    mouvement: vec4f,
    eclairement: vec4f,
};
@group(1) @binding(2) var<storage, read> etoiles: array<Etoile>;

// Cent fois la valeur 0,1 de la carte : 20 magnitudes par seconde d'arc carrée, soit 1,08e-3 cd/m².
const LUMINANCE_VOIE = 1.08e-2;

fn decoder(c: vec3f) -> vec3f {
    // Seize diaphragmes sur huit bits. Le noir reste noir.
    return select(exp2(16.0 * c - 16.0), vec3f(0.0), c < vec3f(0.002));
}

@fragment
fn voie_lactee(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let v = vec2f(place.x - 0.5 * image.taille.x, 0.5 * image.taille.y - place.y) / image.taille.z;
    let vu = normalize(image.droite.xyz * v.x + image.haut.xyz * v.y - image.arriere.xyz);
    // Aberration défaite au premier ordre : vingt secondes d'arc, bien moins qu'un point de cette carte.
    let d = normalize(vu - image.beta.xyz);
    let u = 0.5 - atan2(d.y, d.x) / (2.0 * PI);
    let uv = vec2f(fract(u), acos(clamp(d.z, -1.0, 1.0)) / PI);
    let niveau = log2(f32(textureDimensions(voie).y) / (PI * image.taille.z));
    let l = textureSampleLevel(voie, lisse, uv, max(niveau, 0.0)).rgb;
    return vec4f(exposer_ciel(decoder(l) * LUMINANCE_VOIE), 0.0);
}

struct Point {
    @builtin(position) place: vec4f,
    @location(0) ecart: vec2f,
    @location(1) @interpolate(flat) couleur: vec3f,
};

// Écart type de la tache d'une étoile [points] : le plus petit qui ne scintille pas quand elle glisse.
const TACHE = 0.65;
const PORTEE = 2.5;

@vertex
fn poser(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Point {
    var s: Point;
    s.place = vec4f(2.0, 2.0, 2.0, 1.0);
    let e = etoiles[k];
    let u = normalize(e.direction.xyz + e.mouvement.xyz * image.taille.w);
    let b = image.beta.xyz;
    let c = dot(u, b);
    let d = normalize(u * (1.0 - 0.5 * dot(b, b)) + b * (1.0 + 0.5 * c));
    let z = -dot(d, image.arriere.xyz);
    if z <= 0.01 {
        return s;
    }
    let f = image.taille.z;
    let centre = vec2f(dot(d, image.droite.xyz), dot(d, image.haut.xyz)) * (f / z);
    let demi = 0.5 * image.taille.xy;
    if any(abs(centre) > demi + PORTEE) {
        return s;
    }
    // Angle solide d'un point d'image, loin de l'axe compris.
    let solide = z * z * z / (f * f);
    let pic = exposer_ciel(e.eclairement.rgb / (2.0 * PI * TACHE * TACHE * solide));
    if max(pic.r, max(pic.g, pic.b)) < 1e-3 {
        return s;
    }
    let coin = vec2f(f32(i & 1u), f32((i >> 1u) & 1u)) * 2.0 - 1.0;
    s.ecart = coin * PORTEE;
    s.place = vec4f((centre + s.ecart) / demi, 0.0, 1.0);
    s.couleur = pic;
    return s;
}

@fragment
fn briller(s: Point) -> @location(0) vec4f {
    return vec4f(s.couleur * exp(-dot(s.ecart, s.ecart) / (2.0 * TACHE * TACHE)), 0.0);
}
