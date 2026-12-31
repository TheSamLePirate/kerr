// Lecture des cartes. Une direction géodésique donne la place dans une carte équirectangulaire.

// `atan` à un ou deux dix-millionièmes près, sur toute carte (Cephes). La norme permet à la sienne deux dix-millièmes d'erreur : au
// rayon de la Terre, le pavé se déplacerait d'un kilomètre, et chaque marque de carte aurait ses nuages.
fn arctangente(x: vec2f) -> vec2f {
    let a = abs(x);
    let loin = a > vec2f(0.41421356);
    let y = select(a, (a - 1.0) / (a + 1.0), loin);
    let z = y * y;
    let r = (((8.05374449538e-2 * z - 1.38776856032e-1) * z + 1.99777106478e-1) * z - 3.33329491539e-1) * z * y + y;
    return select(r, r + 0.78539816, loin) * sign(x);
}
// Deux fois l'angle de la moitié : l'argument reste entre −1 et 1, y compris au méridien 180° et aux pôles.
fn place_equirect(n: vec3f) -> vec2f {
    let r = length(n.xy);
    let d = max(abs(n.xy).x + abs(n.xy).y, 1e-20);
    // Quart de tour où tombe la longitude, puis l'angle depuis son milieu.
    let q = vec2f(select(-1.0, 1.0, n.x >= 0.0), select(-1.0, 1.0, n.y >= 0.0));
    let milieu = select(select(-0.75, -0.25, q.x > 0.0), select(0.75, 0.25, q.x > 0.0), q.y > 0.0) * PI;
    let e = (abs(n.y) - abs(n.x)) / d * q.x * q.y;
    let l = max(length(n), 1e-20);
    let a = arctangente(vec2f(e, n.z / (l + r)));
    return vec2f((milieu + a.x) / (2.0 * PI) + 0.5, 0.5 - 2.0 * a.y / PI);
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
