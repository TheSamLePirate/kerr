// Finesse du sol montrée en un point, en niveaux de tuile : un de plus, deux fois plus fin. Elle suit la distance sans marche tant que
// la tuile voulue est là, et varie peu à peu pendant un fondu. Un saut ici est un saut à l'image.

fn niveau_montre(rang: u32, l: Lieu, n: vec3f, largeur: f32, reglage: vec4f) -> f32 {
    let voulu = log2(0.5 * PI / TUILE / largeur);
    // La carte de base vaut des tuiles du niveau d'avant.
    let base = min(voulu, reglage.x - 1.0);
    let part = part_fine(reglage, largeur);
    if part <= 0.0 {
        return base;
    }
    let p = placer(rang, l, n, largeur, reglage);
    if !p.presente {
        return base;
    }
    let ici = min(voulu, log2(p.echelle.x * TUILE_GRANDE / TUILE));
    let avant = select(base, min(voulu, log2(p.echelle.y * TUILE_GRANDE / TUILE)), p.couche.y >= 0);
    return mix(base, mix(avant, ici, p.part), part);
}

// `t` : distance à la caméra, en espace unité.
fn detail_du_sol(r: Rayon, t: f32) -> vec4f {
    let n = normale_haute(r.q + r.d * (r.camera + t));
    var depuis = r;
    depuis.camera = 0.0;
    let e = empreinte(depuis, t, n);
    let fin = min(length(e.x), length(e.y));
    let largeur = sqrt(length(e.x) * length(e.y));
    var l = lieu_de(n);
    if corps.aplati.w > 0.0 {
        l = lieu_vu(r.d * t * corps.rayons.xyz, n);
    }
    return vec4f(
        niveau_montre(0u, l, n, fin, corps.fines[0]),
        niveau_montre(2u, l, n, largeur, corps.fines[2]),
        log2(0.5 * PI / TUILE / fin),
        largeur * corps.rayons.x,
    );
}
