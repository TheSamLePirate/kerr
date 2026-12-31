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
// Tuiles présentes : couleur, eau, relief. `tuiles.wgsl`.
@group(1) @binding(12) var<storage, read> index_tuiles: array<Index, 3>;
@group(1) @binding(13) var pile_jour: texture_2d_array<f32>;
// Horizon vers le Soleil, dans les mêmes couches que `pile_relief`. `horizon.wgsl`.
@group(1) @binding(14) var horizons: texture_2d_array<f32>;
@group(1) @binding(15) var pile_eau: texture_2d_array<f32>;
// Grain des nuages : fond doux, bourgeons de trois tailles.
@group(1) @binding(16) var grain: texture_3d<f32>;
@group(1) @binding(17) var repete: sampler;
@group(1) @binding(18) var matiere: texture_cube<f32>;
@group(1) @binding(19) var pile_relief: texture_2d_array<f32>;
// Plus haut sommet et plus basse base par région, voisines comprises.
@group(1) @binding(20) var bornes: texture_cube<f32>;
@group(1) @binding(21) var net: sampler;
// Plus haut sol par région, voisines comprises.
@group(1) @binding(22) var sommets: texture_cube<f32>;
// Pavé de ciel : distance au bord, quatre familles. `formes.rs`.
@group(1) @binding(23) var pave: texture_3d<f32>;
struct Formes {
    // Dix-sept par niveau de détail du pavé.
    seuils: array<vec4f, 102>,
    // Épaisseur pour laquelle chaque famille est dessinée [km].
    epaisseurs: vec4f,
};
@group(1) @binding(24) var<uniform> formes: Formes;
// Matière du sol sous la mesure : formes mêlées de quatre tailles. `bruit.rs`.
@group(1) @binding(25) var bruit: texture_3d<f32>;
// Plus bas et plus haut sommet des nuages autour de chaque point. `bornes.rs`.
@group(1) @binding(26) var nappes: texture_cube<f32>;
// Première composante de `bruit`, et sa différence avec le point suivant dans les trois sens.
@group(1) @binding(27) var bruit_du_sol: texture_3d<f32>;
