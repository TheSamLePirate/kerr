// Ce que l'image montre en chaque point, en grandeurs relues par l'analyse : distance, corps, détail. `canaux.rs`.
//
// Lu après les programmes de chaque corps, dont il reprend les fonctions : la surface notée ici est celle qu'ils éclairent.

struct Couvre {
    @builtin(position) place: vec4f,
    // Rang du corps dans la scène, compté depuis un.
    @location(0) @interpolate(flat) corps: u32,
};
@vertex
fn couvrir_corps(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Couvre {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Couvre(vec4f(p * 2.0 - 1.0, 0.0, 1.0), k);
}

struct Canaux {
    // Distance de la caméra à la surface la plus proche [m], corps, part du point couverte, part cachée par les nuages en volume.
    @location(0) place: vec4f,
    // Niveau montré par la couleur, puis par le relief, niveau que ce point peut montrer, côté d'un point au sol [m].
    @location(1) detail: vec4f,
};

fn ranger_canaux(v: Couvre, r: Rayon, t: f32, part: f32, nuages: f32, detail: vec4f) -> Canaux {
    if part <= 0.0 || t <= 0.0 || corps.d0.w <= 0.0 {
        discard;
    }
    return Canaux(vec4f(length(r.d * t * corps.rayons.xyz), f32(v.corps), part * corps.d0.w, nuages), detail);
}
