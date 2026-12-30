// Lecture des cartes. Une direction géodésique donne la place dans une carte équirectangulaire.

fn place_equirect(n: vec3f) -> vec2f {
    return vec2f(atan2(n.y, n.x) / (2.0 * PI) + 0.5, 0.5 - asin(clamp(n.z, -1.0, 1.0)) / PI);
}

// Dérivée de cette place pour un petit déplacement e de la direction. Sans saut au méridien 180°.
fn variation_equirect(n: vec3f, e: vec3f) -> vec2f {
    let r2 = max(n.x * n.x + n.y * n.y, 1e-8);
    return vec2f((n.x * e.y - n.y * e.x) / (r2 * 2.0 * PI), -e.z / (PI * sqrt(max(1.0 - n.z * n.z, 1e-8))));
}

struct Base {
    est: vec3f,
    nord: vec3f,
};
fn base_locale(n: vec3f) -> Base {
    let est = normalize(select(vec3f(-n.y, n.x, 0.0), vec3f(0.0, 1.0, 0.0), n.x * n.x + n.y * n.y < 1e-10));
    return Base(est, cross(n, est));
}
