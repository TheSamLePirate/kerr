// Lecture des tuiles fines. La grille dit, pour chaque case du niveau le plus fin, la meilleure tuile présente et celle
// qu'elle remplace. Réglage d'une carte : x premier niveau, y dernier niveau, z 1 si la carte a des tuiles.

const TUILE = 512.0;
const TUILE_MARGE = 8.0;
const TUILE_GRANDE = 528.0;

struct Face {
    rang: u32,
    // Axes de la face : abscisse, ordonnée, perpendiculaire.
    s: vec3f,
    t: vec3f,
    m: vec3f,
};

fn face_de(d: vec3f) -> Face {
    let a = abs(d);
    if a.x >= a.y && a.x >= a.z {
        let k = select(-1.0, 1.0, d.x > 0.0);
        return Face(select(1u, 0u, d.x > 0.0), vec3f(0.0, 0.0, -k), vec3f(0.0, -1.0, 0.0), vec3f(k, 0.0, 0.0));
    }
    if a.y >= a.z {
        let k = select(-1.0, 1.0, d.y > 0.0);
        return Face(select(3u, 2u, d.y > 0.0), vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, k), vec3f(0.0, k, 0.0));
    }
    let k = select(-1.0, 1.0, d.z > 0.0);
    return Face(select(5u, 4u, d.z > 0.0), vec3f(k, 0.0, 0.0), vec3f(0.0, -1.0, 0.0), vec3f(0.0, 0.0, k));
}

struct PlaceTuile {
    presente: bool,
    // Part de la meilleure tuile, face à celle d'avant.
    part: f32,
    // Couche et place dans la tuile. Couche d'avant négative : aucune.
    couche: vec2i,
    a: vec2f,
    b: vec2f,
    // Passage des déplacements de la direction à ceux de la tuile.
    echelle: vec2f,
    face: Face,
    uv: vec2f,
    ma: f32,
};

fn placer(grille: texture_2d_array<u32>, d: vec3f, reglage: vec4f) -> PlaceTuile {
    var p: PlaceTuile;
    p.face = face_de(d);
    p.ma = dot(d, p.face.m);
    p.uv = vec2f(dot(d, p.face.s), dot(d, p.face.t)) / p.ma * 0.5 + 0.5;
    let cote = exp2(reglage.y);
    let c = textureLoad(grille, vec2u(clamp(p.uv * cote, vec2f(0.0), vec2f(cote - 1.0))), p.face.rang, 0).r;
    p.presente = (c >> 31u) == 1u;
    p.part = f32((c >> 24u) & 127u) / 127.0;
    let na = exp2(f32((c >> 8u) & 15u));
    let rb = (c >> 20u) & 15u;
    let nb = exp2(f32(rb));
    p.couche = vec2i(i32(c & 255u), select(i32((c >> 12u) & 255u), -1, rb == 15u));
    p.a = (fract(min(p.uv * na, vec2f(na - 1e-4))) * TUILE + TUILE_MARGE) / TUILE_GRANDE;
    p.b = (fract(min(p.uv * nb, vec2f(nb - 1e-4))) * TUILE + TUILE_MARGE) / TUILE_GRANDE;
    p.echelle = vec2f(na, nb) * (TUILE / TUILE_GRANDE);
    return p;
}

// Déplacement sur la face pour un petit déplacement e de la direction.
fn glisser(p: PlaceTuile, e: vec3f) -> vec2f {
    let c = (p.uv * 2.0 - 1.0) * dot(e, p.face.m);
    return (vec2f(dot(e, p.face.s), dot(e, p.face.t)) - c) / p.ma * 0.5;
}

// Part à donner aux tuiles face à la carte de base, quand un point d'image couvre `largeur` radians.
fn part_fine(reglage: vec4f, largeur: f32) -> f32 {
    let base = 0.5 * PI / (TUILE * exp2(reglage.x - 1.0));
    return reglage.z * (1.0 - smoothstep(0.65, 0.95, largeur / base));
}

// Le filtrage anisotrope s'étend le long du grand axe : il ne doit pas sortir de la marge de la tuile, plus mince à
// chaque niveau réduit. `g` : déplacement à borner, `autre` : l'axe opposé.
fn borner(g: vec2f, autre: vec2f, echelle: f32) -> vec2f {
    let long = length(g) * echelle;
    let reduit = exp2(max(log2(min(long, length(autre) * echelle) * TUILE_GRANDE), 0.0));
    let place = 2.0 * max(TUILE_MARGE - reduit, reduit) / TUILE_GRANDE;
    return g * min(1.0, place / max(long, 1e-9));
}

// Couleur fine en rgb, sa part en a. ex et ey : empreinte du point d'image.
fn lire_fine(grille: texture_2d_array<u32>, pile: texture_2d_array<f32>, s: sampler, d: vec3f, ex: vec3f, ey: vec3f, reglage: vec4f) -> vec4f {
    // Le plus petit axe de l'empreinte fixe le détail, comme le filtrage anisotrope.
    let part = part_fine(reglage, min(length(ex), length(ey)));
    if part <= 0.0 {
        return vec4f(0.0);
    }
    let p = placer(grille, d, reglage);
    if !p.presente {
        return vec4f(0.0);
    }
    let gx = borner(glisser(p, ex), glisser(p, ey), p.echelle.x);
    let gy = borner(glisser(p, ey), glisser(p, ex), p.echelle.x);
    var c = textureSampleGrad(pile, s, p.a, p.couche.x, gx * p.echelle.x, gy * p.echelle.x).rgb;
    if p.part < 1.0 {
        if p.couche.y < 0 {
            return vec4f(c, part * p.part);
        }
        c = mix(textureSampleGrad(pile, s, p.b, p.couche.y, gx * p.echelle.y, gy * p.echelle.y).rgb, c, p.part);
    }
    return vec4f(c, part);
}
