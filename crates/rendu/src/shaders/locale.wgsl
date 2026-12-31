// Exposition locale : la clarté moyenne autour de chaque point, à luminance voisine. L'œil s'habitue à l'ombre d'une vallée sans
// perdre le ciel au-dessus. Une moyenne ordinaire laisserait un halo le long des crêtes ; celle-ci les respecte, car chaque
// case de l'image range à part les points clairs et les points sombres (grille bilatérale, Chen, Paris et Durand, 2007).

const COLONNES = 32u;
const RANGEES = 18u;
const ETAGES = 24u;
// De 2^-12 à 2^6 en lumière exposée, trois quarts de diaphragme par étage.
const BAS = -12.0;
const HAUTEUR = 0.75;
// Un point compte pour autant de parts, partagées entre deux étages.
const PARTS = 64.0;
// Un point lu sur quatre, de chaque côté.
const ECART = 4u;

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> cases: array<atomic<u32>, 13824>;
@group(0) @binding(2) var clarte: texture_storage_3d<rgba16float, write>;

fn rang(c: vec3u) -> u32 {
    return (c.y * COLONNES + c.x) * ETAGES + c.z;
}

@compute @workgroup_size(8, 8)
fn ranger_clartes(@builtin(global_invocation_id) id: vec3u) {
    let t = textureDimensions(scene);
    let p = id.xy * ECART + ECART / 2u;
    if any(p >= t) {
        return;
    }
    let l = dot(textureLoad(scene, p, 0).rgb, vec3f(0.2126, 0.7152, 0.0722));
    if l <= exp2(BAS) {
        return;
    }
    let x = clamp((log2(l) - BAS) / HAUTEUR - 0.5, 0.0, f32(ETAGES) - 1.001);
    let part = u32(fract(x) * PARTS + 0.5);
    let c = rang(vec3u(p * vec2u(COLONNES, RANGEES) / t, u32(x)));
    atomicAdd(&cases[c], u32(PARTS) - part);
    atomicAdd(&cases[c + 1u], part);
}

// Somme des clartés et nombre de points, étalés sur les cases et les étages voisins.
@compute @workgroup_size(4, 4, 4)
fn etaler_clartes(@builtin(global_invocation_id) id: vec3u) {
    if any(id >= vec3u(COLONNES, RANGEES, ETAGES)) {
        return;
    }
    var somme = vec2f(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = vec2i(id.xy) + vec2i(x, y);
            if any(c < vec2i(0)) || any(c >= vec2i(i32(COLONNES), i32(RANGEES))) {
                continue;
            }
            let pres = f32((2 - abs(x)) * (2 - abs(y)));
            for (var z = max(i32(id.z) - 4, 0); z <= min(i32(id.z) + 4, i32(ETAGES) - 1); z++) {
                let e = f32(z - i32(id.z)) / 2.0;
                let n = f32(atomicLoad(&cases[rang(vec3u(vec2u(c), u32(z)))])) * pres * exp(-0.5 * e * e);
                somme += n * vec2f(BAS + (f32(z) + 0.5) * HAUTEUR, 1.0);
            }
        }
    }
    // Rapporté au nombre de points d'une case : les demi-flottants gardent leur précision.
    let t = textureDimensions(scene);
    let plein = PARTS * 16.0 * f32(t.x * t.y) / f32(COLONNES * RANGEES * ECART * ECART);
    textureStore(clarte, id, vec4f(somme / plein, 0.0, 0.0));
}
