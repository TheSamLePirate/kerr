// Exposition automatique : histogramme des luminances des corps, avant le ciel, puis adaptation de l'œil.

struct Reglage {
    // Pas de temps [s], correction [diaphragmes], 1 pour une adaptation immédiate, points comptés.
    v: vec4f,
};
struct Etat {
    facteur: f32,
    mesure: f32,
    reserve: vec2f,
};
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var<storage, read_write> casiers: array<atomic<u32>, 176>;
@group(0) @binding(2) var<storage, read_write> etat: Etat;
@group(0) @binding(3) var<uniform> reglage: Reglage;

// Casiers d'un quart de diaphragme, de 2^-12 à 2^32 cd/m² : le Soleil y tient.
const BAS = -12.0;
const FIN = 4.0;
// Au-delà d'un nuage en plein soleil, la source elle-même : elle n'a pas à assombrir la scène.
const PLAFOND = 30000.0;
// Sauf si elle remplit l'image : comme derrière un filtre solaire, c'est alors elle qu'on regarde. Parts de l'image.
const FILTRE = vec2f(0.002, 0.01);
// Ciel nocturne sans corps éclairé.
const PLANCHER = 4e-3;
// Valeur donnée, avant la courbe de sortie, à la luminance de référence.
const CLE = 0.65;
// De nuit, l'image monte jusqu'à ce facteur : les villes éblouissent un peu, mais la terre autour se devine.
const NUIT = 2.6;
// Sous la seule Lune, l'œil ne rattrape plus tout : un paysage à deux centièmes de cd/m² reste une nuit, pas un jour pâle.
const PENOMBRE = 0.14;

@compute @workgroup_size(8, 8)
fn compter(@builtin(global_invocation_id) id: vec3u) {
    let t = textureDimensions(scene);
    let p = id.xy * 2u;
    if any(p >= t) {
        return;
    }
    let c = textureLoad(scene, p, 0).rgb;
    let l = dot(c, vec3f(0.2126, 0.7152, 0.0722)) / etat.facteur;
    if l > exp2(BAS) {
        atomicAdd(&casiers[u32(clamp((log2(l) - BAS) * FIN, 0.0, 175.0))], 1u);
    }
}

@compute @workgroup_size(1)
fn adapter() {
    // Moyenne pondérée par le carré de la luminance : ce qui est le plus éclairé commande, même petit dans l'image.
    var source = 0.0;
    for (var i = u32((20.0 - BAS) * FIN); i < 176u; i++) {
        source += f32(atomicLoad(&casiers[i]));
    }
    let filtre = smoothstep(FILTRE.x, FILTRE.y, source / reglage.v.w);
    let plafond = PLAFOND * pow(exp2(32.0) / PLAFOND, filtre);
    var haut = 0.0;
    var bas = 0.0;
    for (var i = 0u; i < 176u; i++) {
        let n = f32(atomicExchange(&casiers[i], 0u));
        let l = min(exp2(BAS + (f32(i) + 0.5) / FIN), plafond);
        haut += n * l * l * l;
        bas += n * l * l;
    }
    let mesure = max(select(PLANCHER, haut / bas, bas > 0.0), PLANCHER);
    let dizaines = log2(mesure) / 3.3219;
    let cle = CLE * mix(NUIT, 1.0, smoothstep(-1.0, 2.0, dizaines)) * mix(PENOMBRE, 1.0, smoothstep(-1.8, -0.4, dizaines));
    let voulu = cle / mesure * exp2(reglage.v.y);
    // S'éblouir est plus rapide que s'habituer au noir.
    let vitesse = select(1.2, 4.0, voulu < etat.facteur);
    let k = select(1.0 - exp(-reglage.v.x * vitesse), 1.0, reglage.v.z > 0.0);
    etat.facteur = clamp(etat.facteur * pow(voulu / etat.facteur, k), 1e-10, 1e4);
    etat.mesure = mesure;
}
