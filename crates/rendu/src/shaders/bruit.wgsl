// Bruit triangulaire d'un pas de quantification : les dégradés du ciel ne se découpent pas en bandes.
fn bruit(p: vec2u) -> vec3f {
    var h = p.x * 1664525u + p.y * 1013904223u + 3266489917u;
    h ^= h >> 15u;
    h *= 2246822519u;
    h ^= h >> 13u;
    h *= 3266489917u;
    h ^= h >> 16u;
    let a = vec3f(f32(h & 1023u), f32((h >> 10u) & 1023u), f32((h >> 20u) & 1023u)) / 1023.0;
    h = h * 1664525u + 1013904223u;
    h ^= h >> 16u;
    let b = vec3f(f32(h & 1023u), f32((h >> 10u) & 1023u), f32((h >> 20u) & 1023u)) / 1023.0;
    return a - b;
}
