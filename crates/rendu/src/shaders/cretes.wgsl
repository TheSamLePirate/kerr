// Carrés de l'image où le sol en triangles montre deux surfaces : une crête et ce qu'elle laisse voir derrière elle.

@group(0) @binding(0) var sol_vu: texture_multisampled_2d<f32>;
struct Appel {
    sommets: u32,
    carres: atomic<u32>,
    premier_sommet: u32,
    premier_carre: u32,
};
@group(0) @binding(1) var<storage, read_write> appel: Appel;
@group(0) @binding(2) var<storage, read_write> liste: array<u32>;

var<workgroup> deux: atomic<u32>;

@compute @workgroup_size(8, 8)
fn trier(@builtin(global_invocation_id) ici: vec3u, @builtin(local_invocation_index) rang: u32, @builtin(workgroup_id) carre: vec3u) {
    if all(ici.xy < textureDimensions(sol_vu)) {
        let t = vec4f(
            textureLoad(sol_vu, ici.xy, 0).r,
            textureLoad(sol_vu, ici.xy, 1).r,
            textureLoad(sol_vu, ici.xy, 2).r,
            textureLoad(sol_vu, ici.xy, 3).r,
        );
        // Large : un ciel derrière compte aussi, car la sphère peut y reprendre le sol. `sol_ici` tranche.
        if max(max(t.x, t.y), max(t.z, t.w)) > 1.0299 * min(min(t.x, t.y), min(t.z, t.w)) {
            atomicStore(&deux, 1u);
        }
    }
    workgroupBarrier();
    if rang == 0u && atomicLoad(&deux) != 0u {
        liste[atomicAdd(&appel.carres, 1u)] = carre.x | carre.y << 16u;
    }
}
