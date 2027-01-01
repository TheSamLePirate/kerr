// De la lumière exposée à l'écran sRGB, primaires Rec. 709.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var halo: texture_2d<f32>;
@group(0) @binding(2) var lisse: sampler;
// x : part de lumière diffusée par l'optique. y : contraste, z : couleur, un pour une image neutre. w : ombres ouvertes.
@group(0) @binding(3) var<uniform> reglage: vec4f;

struct Etat {
    facteur: f32,
    mesure: f32,
    reserve: vec2f,
};
@group(0) @binding(4) var<storage, read> etat: Etat;
// Clartés de `locale.wgsl` : somme et nombre, par case de l'image et par luminance.
@group(0) @binding(5) var clartes: texture_3d<f32>;

struct Sommet {
    @builtin(position) place: vec4f,
    @location(0) uv: vec2f,
};
@vertex
fn ecran(@builtin(vertex_index) i: u32) -> Sommet {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Sommet(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}

// Courbe de référence d'ACES 1.0 pour un écran SDR, ajustée par Stephen Hill (MIT, voir AVIS-TIERS.md).
fn courbe(c: vec3f) -> vec3f {
    let entree = mat3x3f(vec3f(0.59719, 0.07600, 0.02840), vec3f(0.35458, 0.90834, 0.13383), vec3f(0.04823, 0.01566, 0.83777));
    let sortie = mat3x3f(vec3f(1.60475, -0.10208, -0.00327), vec3f(-0.53108, 1.10813, -0.07276), vec3f(-0.07367, -0.00605, 1.07602));
    let v = entree * c;
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return clamp(sortie * (a / b), vec3f(0.0), vec3f(1.0));
}
fn srgb(l: vec3f) -> vec3f {
    return select(1.055 * pow(l, vec3f(1.0 / 2.4)) - 0.055, l * 12.92, l <= vec3f(0.0031308));
}
// Blanc de l'image : une feuille blanche en plein Soleil, hors de l'air. La Lune et les sommets des nuages y sont neutres.
const BLANC = vec3f(1.0, 1.0, 1.0);

// Développement de l'image, comme un tirage photo : creuse les sombres sans brûler les clairs. La lumière calculée ne change pas.
fn developper(c: vec3f) -> vec3f {
    let l = max(dot(c, vec3f(0.2126, 0.7152, 0.0722)), 1e-6);
    let voulu = 0.5 * pow(l / 0.5, reglage.y);
    return max(mix(vec3f(l), c, reglage.z), vec3f(0.0)) * (voulu / l);
}

// Vision de nuit : sous le dixième de cd/m², les bâtonnets remplacent les cônes. Plus de couleurs, le bleu paraît plus clair
// que le rouge (Purkinje) et l'ensemble tire vers le bleu. Une ville garde les siennes : elle est mille fois plus claire.
fn nocturne(c: vec3f) -> vec3f {
    let l = dot(c, vec3f(0.2126, 0.7152, 0.0722)) / etat.facteur;
    let batonnets = 1.0 - smoothstep(-2.0, 0.3, log2(max(l, 1e-9)) / 3.3219);
    let gris = dot(c, vec3f(0.08, 0.62, 0.30));
    return mix(c, gris * vec3f(0.68, 0.94, 1.42), 0.78 * batonnets);
}

// Exposition locale. L'œil passe d'une vallée sombre au ciel clair et s'habitue à chacun ; l'écran montre les deux à la fois. On
// rapproche donc les grandes plages de clarté du milieu, sans toucher au détail qu'elles portent.
const MILIEU = -2.0;
// Rend le facteur à appliquer. `l` : clarté du point sans la lumière diffusée par l'optique, comme la grille la compte. Avec elle, l'éclat
// du Soleil dans un ciel sombre passait par des clartés que la grille ne connaît pas, et finissait par un bord net.
fn ouverture(l: f32, uv: vec2f) -> f32 {
    if reglage.w <= 0.0 || l <= exp2(-12.0) {
        return 1.0;
    }
    let lu = textureSampleLevel(clartes, lisse, vec3f(uv, (log2(l) + 12.0) / 18.0), 0.0).xy;
    if lu.y <= 1.0e-4 {
        return 1.0;
    }
    // Le disque du Soleil et son éclat sont trop petits pour faire une plage : les retenir dessinait un cadre autour d'eux.
    // Une correction qui change plus vite que la clarté renverserait leur ordre : elle s'efface en douceur dans les hautes lumières.
    let sur = smoothstep(0.002, 0.05, lu.y) * (1.0 - smoothstep(-0.5, 3.0, log2(l)));
    let ecart = max(MILIEU - lu.x / lu.y, -2.0);
    // Ce qui est vraiment noir le reste : le ciel de la nuit, une ombre sur la Lune. Et une nuit ne devient pas un jour pâle.
    let sombre = 0.55 * ecart * (1.0 - smoothstep(4.0, 8.0, ecart)) * smoothstep(-1.0, 2.0, log2(max(etat.mesure, 1.0e-6)) / 3.3219);
    return exp2(sur * reglage.w * select(0.25 * ecart, sombre, ecart > 0.0));
}

fn developpee(s: Sommet) -> vec3f {
    let nette = textureLoad(scene, vec2u(s.place.xy), 0).rgb;
    let diffuse = textureSampleLevel(halo, lisse, s.uv, 0.0).rgb;
    let gris = vec3f(0.2126, 0.7152, 0.0722);
    let vue = mix(nette, diffuse, reglage.x);
    // On ouvre le paysage, pas l'éblouissement : celui du Soleil deviendrait une boule blanche.
    let eblouie = clamp(reglage.x * dot(diffuse, gris) / max(dot(vue, gris), 1.0e-12), 0.0, 1.0);
    let c = nocturne(vue) * mix(ouverture(dot(nette, gris), s.uv), 1.0, eblouie);
    return srgb(courbe(developper(c * BLANC)));
}

@fragment
fn afficher(s: Sommet) -> @location(0) vec4f {
    return vec4f(developpee(s) + bruit(vec2u(s.place.xy)) / 255.0, 1.0);
}

// Image plus petite que l'écran, rangée sur dix bits : `agrandir` pose le bruit de l'écran.
@fragment
fn ranger(s: Sommet) -> @location(0) vec4f {
    return vec4f(developpee(s) + bruit(vec2u(s.place.xy)) / 1023.0, 1.0);
}
