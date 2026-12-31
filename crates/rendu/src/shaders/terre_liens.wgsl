// Ce que lisent la Terre et le cache de lumière de ses nuages.
@group(1) @binding(1) var<uniform> air: Air;
@group(1) @binding(2) var transmission: texture_2d<f32>;
@group(1) @binding(3) var diffusion: texture_2d<f32>;
@group(1) @binding(4) var ciel: texture_2d<f32>;
@group(1) @binding(5) var lisse: sampler;
@group(1) @binding(6) var carte: sampler;
@group(1) @binding(7) var jour: texture_cube<f32>;
@group(1) @binding(8) var nuages: texture_cube<f32>;
@group(1) @binding(9) var nuit: texture_cube<f32>;
@group(1) @binding(10) var eau: texture_cube<f32>;
@group(1) @binding(11) var relief: texture_2d<f32>;
@group(1) @binding(12) var grille_jour: texture_2d_array<u32>;
@group(1) @binding(13) var pile_jour: texture_2d_array<f32>;
@group(1) @binding(14) var grille_eau: texture_2d_array<u32>;
@group(1) @binding(15) var pile_eau: texture_2d_array<f32>;
// Grain des nuages : fond doux, bourgeons de trois tailles.
@group(1) @binding(16) var grain: texture_3d<f32>;
@group(1) @binding(17) var repete: sampler;
@group(1) @binding(18) var matiere: texture_cube<f32>;
@group(1) @binding(19) var grille_relief: texture_2d_array<u32>;
@group(1) @binding(20) var pile_relief: texture_2d_array<f32>;
// Plus haut sommet et plus basse base par région, voisines comprises.
@group(1) @binding(21) var bornes: texture_cube<f32>;
@group(1) @binding(22) var net: sampler;
// Plus haut sol par région, voisines comprises.
@group(1) @binding(23) var sommets: texture_cube<f32>;
// Pavé de ciel : distance au bord, quatre familles. `formes.rs`.
@group(1) @binding(24) var pave: texture_3d<f32>;
struct Formes {
    // Dix-sept par niveau de détail du pavé.
    seuils: array<vec4f, 102>,
    // Épaisseur pour laquelle chaque famille est dessinée [km].
    epaisseurs: vec4f,
};
@group(1) @binding(25) var<uniform> formes: Formes;
