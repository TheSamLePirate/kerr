// Ce que le maillage et la cuisson des horizons lisent d'un corps.
@group(1) @binding(1) var carte: sampler;
@group(1) @binding(2) var relief: texture_2d<f32>;
@group(1) @binding(3) var<storage, read> index_tuiles: array<Index, 3>;
@group(1) @binding(4) var pile_relief: texture_2d_array<f32>;
@group(1) @binding(5) var sommets: texture_cube<f32>;
@group(1) @binding(6) var net: sampler;
@group(1) @binding(7) var bruit: texture_3d<f32>;
@group(1) @binding(8) var repete: sampler;
@group(1) @binding(9) var pentes: texture_2d_array<f32>;
