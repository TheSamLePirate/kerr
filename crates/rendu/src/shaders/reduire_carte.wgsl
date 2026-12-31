// Niveau suivant d'une carte d'ombre : chaque case est la moyenne de quatre.
@group(0) @binding(0) var sortie: texture_storage_3d<rgba16float, write>;
@group(0) @binding(1) var source: texture_3d<f32>;

@compute @workgroup_size(8, 8, 1)
fn reduire(@builtin(global_invocation_id) id: vec3u) {
    if any(id >= textureDimensions(sortie)) {
        return;
    }
    var somme = vec4f(0.0);
    for (var i = 0u; i < 4u; i++) {
        somme += textureLoad(source, vec3u(2u * id.xy + vec2u(i & 1u, i >> 1u), 0u), 0);
    }
    textureStore(sortie, id, 0.25 * somme);
}
