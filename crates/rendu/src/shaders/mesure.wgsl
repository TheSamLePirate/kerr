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
// Un point compte pour autant de parts.
const PARTS = 64.0;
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
// Un paysage de nuit est uni, une ville ne l'est pas : la luminance moyenne des points éclairés est loin sous celle de ses lampes. Entre
// ces deux rapports, on passe de l'une à l'autre.
const UNI = vec2f(0.35, 0.65);
// Quelques points restés clairs dans un ciel noir ne font pas un paysage. Parts de l'image.
const PAYSAGE = vec2f(0.02, 0.2);

// Un groupe compte chez lui un carré de 64 points, puis ajoute son compte à celui de l'image : toute la carte écrivant dans les mêmes
// casiers, cette mesure prenait une milliseconde.
const COTE = 4u;
var<workgroup> siens: array<atomic<u32>, 176>;

@compute @workgroup_size(8, 8)
fn compter(@builtin(workgroup_id) groupe: vec3u, @builtin(local_invocation_id) id: vec3u, @builtin(local_invocation_index) rang: u32) {
    let t = textureDimensions(scene);
    for (var i = 0u; i < COTE * COTE; i++) {
        let p = ((groupe.xy * 8u + id.xy) * COTE + vec2u(i % COTE, i / COTE)) * 2u;
        if any(p >= t) {
            continue;
        }
        let c = textureLoad(scene, p, 0).rgb;
        let l = dot(c, vec3f(0.2126, 0.7152, 0.0722)) / etat.facteur;
        if l > exp2(BAS) {
            // Partagé entre les deux casiers voisins : un ciel presque uni qui passe de l'un à l'autre ne fait pas sauter l'exposition.
            let x = clamp((log2(l) - BAS) * FIN - 0.5, 0.0, 174.0);
            let part = u32(fract(x) * PARTS + 0.5);
            atomicAdd(&siens[u32(x)], u32(PARTS) - part);
            atomicAdd(&siens[u32(x) + 1u], part);
        }
    }
    workgroupBarrier();
    for (var k = rang; k < 176u; k += 64u) {
        let n = atomicLoad(&siens[k]);
        if n > 0u {
            atomicAdd(&casiers[k], n);
        }
    }
}

@compute @workgroup_size(1)
fn adapter() {
    // Moyenne pondérée par le carré de la luminance : ce qui est le plus éclairé commande, même petit dans l'image.
    var source = 0.0;
    for (var i = u32((20.0 - BAS) * FIN); i < 176u; i++) {
        source += f32(atomicLoad(&casiers[i]));
    }
    let filtre = smoothstep(FILTRE.x, FILTRE.y, source / PARTS / reglage.v.w);
    let plafond = PLAFOND * pow(exp2(32.0) / PLAFOND, filtre);
    var haut = 0.0;
    var bas = 0.0;
    var somme = 0.0;
    var comptes = 0.0;
    for (var i = 0u; i < 176u; i++) {
        let n = f32(atomicExchange(&casiers[i], 0u));
        let l = min(exp2(BAS + (f32(i) + 0.5) / FIN), plafond);
        haut += n * l * l * l;
        bas += n * l * l;
        somme += n * l;
        comptes += n;
    }
    let mesure = max(select(PLANCHER, haut / bas, bas > 0.0), PLANCHER);
    let dizaines = log2(mesure) / 3.3219;
    let uni = smoothstep(UNI.x, UNI.y, somme / max(comptes, 1.0) / mesure)
        * smoothstep(PAYSAGE.x, PAYSAGE.y, comptes / PARTS / reglage.v.w);
    let cle = CLE * mix(mix(NUIT, 1.0, uni), 1.0, smoothstep(-1.0, 2.0, dizaines))
        * mix(PENOMBRE, 1.0, smoothstep(-1.8, mix(-0.4, 1.0, uni), dizaines));
    let voulu = cle / mesure * exp2(reglage.v.y);
    // S'éblouir est plus rapide que s'habituer au noir.
    let vitesse = select(1.2, 4.0, voulu < etat.facteur);
    let k = select(1.0 - exp(-reglage.v.x * vitesse), 1.0, reglage.v.z > 0.0);
    etat.facteur = clamp(etat.facteur * pow(voulu / etat.facteur, k), 1e-10, 1e4);
    etat.mesure = mesure;
}
