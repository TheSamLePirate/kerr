// Niveau suivant d'un volume : chaque case est la moyenne de huit.
@group(0) @binding(0) var sortie: texture_storage_3d<rgba8unorm, write>;
@group(0) @binding(1) var source: texture_3d<f32>;

override PLEIN = false;
@compute @workgroup_size(8, 8, 1)
fn reduire(@builtin(global_invocation_id) id: vec3u) {
    if any(id >= textureDimensions(sortie)) {
        return;
    }
    var somme = vec4f(0.0);
    var plus = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let v = textureLoad(source, 2u * id + vec3u(i & 1u, (i >> 1u) & 1u, i >> 2u), 0);
        somme += v;
        plus = max(plus, v.b);
    }
    somme /= 8.0;
    if PLEIN {
        // Une case est occupée si l'une des huit l'est.
        somme.b = plus;
    }
    textureStore(sortie, id, somme);
}
