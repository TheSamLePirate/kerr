// Lecture des tuiles fines. Une table dit quelles tuiles sont là, et laquelle chacune remplace. Réglage d'une carte : x premier niveau, y dernier niveau, z 1 si la carte a des tuiles,
// w premier niveau des lieux posés sur la Terre entière, ou zéro.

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

fn axes_de_face(rang: u32) -> Face {
    switch rang {
        case 0u: { return Face(0u, vec3f(0.0, 0.0, -1.0), vec3f(0.0, -1.0, 0.0), vec3f(1.0, 0.0, 0.0)); }
        case 1u: { return Face(1u, vec3f(0.0, 0.0, 1.0), vec3f(0.0, -1.0, 0.0), vec3f(-1.0, 0.0, 0.0)); }
        case 2u: { return Face(2u, vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), vec3f(0.0, 1.0, 0.0)); }
        case 3u: { return Face(3u, vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, -1.0), vec3f(0.0, -1.0, 0.0)); }
        case 4u: { return Face(4u, vec3f(1.0, 0.0, 0.0), vec3f(0.0, -1.0, 0.0), vec3f(0.0, 0.0, 1.0)); }
        default: { return Face(5u, vec3f(-1.0, 0.0, 0.0), vec3f(0.0, -1.0, 0.0), vec3f(0.0, 0.0, -1.0)); }
    }
}

// Un lieu d'une face, assez précis pour un caillou. L'unité est la tuile du niveau 16, 153 m sur Terre : un compte entier, et
// un reste qui garde toute la précision autour de la caméra. Un seul nombre pour toute la face s'arrêterait au mètre.
struct Lieu {
    face: u32,
    base: vec2i,
    reste: vec2f,
};
const NIVEAU_LIEU = 16u;
const LIEUX = 65536.0;

fn lieu_de(d: vec3f) -> Lieu {
    let f = face_de(d);
    return Lieu(f.rang, vec2i(0), (vec2f(dot(d, f.s), dot(d, f.t)) / dot(d, f.m) * 0.5 + 0.5) * LIEUX);
}
// Lieu voisin : `d` sa direction, qui se déplace de `e`. Exact, sans soustraire de grands nombres.
fn decaler(l: Lieu, d: vec3f, e: vec3f) -> Lieu {
    let f = axes_de_face(l.face);
    let m = dot(d, f.m);
    let place = vec2f(dot(d, f.s), dot(d, f.t)) / m;
    let em = dot(e, f.m);
    return Lieu(l.face, l.base, l.reste + (vec2f(dot(e, f.s), dot(e, f.t)) - place * em) / (m + em) * (0.5 * LIEUX));
}

// Lieu d'un point du sol vu à `v` mètres de la caméra, de direction `d`. La caméra a sa place exacte sur chaque face.
fn lieu_vu(v: vec3f, d: vec3f) -> Lieu {
    let face = face_de(d).rang;
    let ref_face = corps.lieux[face];
    if ref_face.w < 0.0 {
        return lieu_de(d);
    }
    let n0 = corps.sous_camera.xyz;
    // Montée du point au-dessus de la caméra : sur un astre aplati, elle déplace un peu sa verticale.
    let monte = dot(v, n0) + dot(v, v) * corps.aplati.z;
    let e = vec3f(v.xy, v.z * corps.aplati.x + corps.aplati.y * monte) * corps.sous_camera.w;
    return decaler(Lieu(face, vec2i(ref_face.xy), ref_face.zw), n0, e);
}

struct Rangement {
    tuile: vec2u,
    // Place dans la tuile, de 0 à 1.
    dans: vec2f,
};
fn ranger(l: Lieu, niveau: u32) -> Rangement {
    let k = NIVEAU_LIEU - niveau;
    let t = (vec2f(l.base & vec2i((1 << k) - 1)) + l.reste) / f32(1u << k);
    let e = floor(t);
    // Au bord d'une face, la marge de la tuile prend la suite.
    let tuile = clamp((l.base >> vec2u(k)) + vec2i(e), vec2i(0), vec2i((1 << niveau) - 1));
    return Rangement(vec2u(tuile), t - e + vec2f((l.base >> vec2u(k)) + vec2i(e) - tuile));
}

// Tuiles présentes de chaque archive. Une table de hachage : elle ne pèse rien pour ce qui n'est pas là, à tout niveau.
struct Index {
    // Par couche : part de son fondu, base et pas de ses hauteurs [m].
    couches: array<vec4f, 512>,
    // Clé, puis couche et couche d'avant. `tuiles.rs` l'écrit.
    cases: array<vec2u, 4096>,
};
fn chercher(rang: u32, face: u32, tuile: vec2u, niveau: u32) -> u32 {
    let cle = tuile.x | tuile.y << 16u;
    let bas = niveau | face << 5u;
    var h = cle * 2654435761u ^ bas * 2246822519u;
    h ^= h >> 15u;
    for (var i = 0u; i < 16u; i++) {
        let c = index_tuiles[rang].cases[(h + i) & 4095u];
        if c.y == 0u {
            return 0u;
        }
        if c.x == cle && (c.y & 255u) == bas {
            return c.y;
        }
    }
    return 0u;
}

struct PlaceTuile {
    presente: bool,
    // Part de la meilleure tuile, face à celle d'avant.
    part: f32,
    // Niveau de chacune.
    niveau: vec2u,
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

// Meilleure tuile présente pour cette finesse [rad]. `rang` : l'archive. `d` : la direction du lieu.
fn placer(rang: u32, l: Lieu, d: vec3f, largeur: f32, reglage: vec4f) -> PlaceTuile {
    var p: PlaceTuile;
    let premier = i32(reglage.x);
    // Un point de tuile au plus aussi large que demandé : ses niveaux réduits font le reste.
    let voulu = clamp(i32(ceil(log2(0.5 * PI / TUILE / largeur))), premier, i32(reglage.y));
    var niveau = voulu;
    var c = chercher(rang, l.face, ranger(l, u32(voulu)).tuile, u32(voulu));
    if c == 0u {
        // Rien d'aussi fin ici. Les niveaux se suivent depuis le plus large, `ecrire` y veille : on coupe en deux.
        var bas = premier - 1;
        var haut = voulu;
        for (var k = 0; k < 5 && haut - bas > 1; k++) {
            let m = (bas + haut) / 2;
            let e = chercher(rang, l.face, ranger(l, u32(m)).tuile, u32(m));
            if e != 0u {
                bas = m;
                c = e;
            } else {
                haut = m;
            }
        }
        niveau = bas;
    }
    if (c >> 31u) == 0u && ((c >> 30u) & 1u) == 1u {
        // Un niveau qui manque : sa case dit quelle tuile plus large est là.
        niveau = i32((c >> 26u) & 15u);
        c = chercher(rang, l.face, ranger(l, u32(niveau)).tuile, u32(niveau));
    }
    p.presente = (c >> 31u) == 1u;
    if !p.presente {
        return p;
    }
    p.face = axes_de_face(l.face);
    p.ma = dot(d, p.face.m);
    p.uv = vec2f(dot(d, p.face.s), dot(d, p.face.t)) / p.ma * 0.5 + 0.5;
    p.couche = vec2i(i32((c >> 8u) & 511u), select(-1, i32((c >> 17u) & 511u), ((c >> 30u) & 1u) == 1u));
    p.part = index_tuiles[rang].couches[p.couche.x].x;
    let nb = (c >> 26u) & 15u;
    p.niveau = vec2u(u32(niveau), nb);
    p.a = (ranger(l, u32(niveau)).dans * TUILE + TUILE_MARGE) / TUILE_GRANDE;
    p.b = (ranger(l, nb).dans * TUILE + TUILE_MARGE) / TUILE_GRANDE;
    p.echelle = vec2f(exp2(f32(niveau)), exp2(f32(nb))) * (TUILE / TUILE_GRANDE);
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

// Une carte bien plus large que le point d'image : sa tuile la plus fine, une seule lecture. La part, en y, est nulle s'il faut
// passer par `lire_fine`. Au sol, le masque de la mer a un point tous les 305 m et coûtait autant que la photo.
fn lire_large(rang: u32, pile: texture_2d_array<f32>, s: sampler, l: Lieu, largeur: f32, reglage: vec4f) -> vec2f {
    let niveau = u32(max(reglage.y, 0.0));
    if reglage.z < 1.0 || largeur * TUILE * exp2(reglage.y) > 0.25 * 0.5 * PI {
        return vec2f(0.0);
    }
    let ici = ranger(l, niveau);
    let c = chercher(rang, l.face, ici.tuile, niveau);
    let couche = (c >> 8u) & 511u;
    // Dernier bit faux : aucune tuile, ou un niveau qui manque.
    if (c >> 31u) == 0u || index_tuiles[rang].couches[couche].x < 1.0 {
        return vec2f(0.0);
    }
    return vec2f(textureSampleLevel(pile, s, (ici.dans * TUILE + TUILE_MARGE) / TUILE_GRANDE, couche, 0.0).r, 1.0);
}

// Un lieu et la Terre entière n'ont pas été photographiés le même jour : ni la même neige, ni la même teinte. Passer de l'une à l'autre d'un
// coup se voyait de l'orbite. La photo du lieu garde d'abord la teinte de la Terre, puis prend la sienne en trois doublements de finesse.
// Son détail n'y perd rien : seule change la couleur moyenne des points de la Terre entière. `fin`, `long` : axes du point d'image [rad].
const PASSAGE = 3.0;
fn teinte_de_la_terre(rang: u32, pile: texture_2d_array<f32>, s: sampler, l: Lieu, d: vec3f, fin: f32, long: f32, reglage: vec4f) -> vec3f {
    let lieu = reglage.w;
    let x = (log2(0.5 * PI / TUILE / fin) - (lieu - 1.0)) / PASSAGE;
    if lieu <= 0.0 || x >= 1.0 {
        return vec3f(1.0);
    }
    let terre = placer(rang, l, d, 0.5 * PI / TUILE / exp2(lieu - 1.0), vec4f(reglage.x, lieu - 1.0, reglage.zw));
    let c = chercher(rang, l.face, ranger(l, u32(lieu)).tuile, u32(lieu));
    if !terre.presente || (c >> 31u) == 0u {
        return vec3f(1.0);
    }
    // Les deux se lisent à la même largeur, et la tuile du lieu n'a que deux niveaux réduits.
    let ecart = min(lieu - f32(terre.niveau.x), 2.0);
    let flou = clamp(log2(long * TUILE * exp2(f32(terre.niveau.x)) / (0.5 * PI)), 0.0, 2.0 - ecart);
    let place = (ranger(l, u32(lieu)).dans * TUILE + TUILE_MARGE) / TUILE_GRANDE;
    let la = textureSampleLevel(pile, s, terre.a, terre.couche.x, flou).rgb;
    let ici = textureSampleLevel(pile, s, place, i32((c >> 8u) & 511u), flou + ecart).rgb;
    let part = 1.0 - smoothstep(0.0, 1.0, x);
    return pow(clamp((la + 0.001) / (ici + 0.001), vec3f(0.03), vec3f(30.0)), vec3f(part));
}

// Côté d'un point de la dernière tuile lue par `lire_fine` [rad]. Zéro : aucune.
var<private> POINT_LU: f32 = 0.0;
// Couleur fine en rgb, sa part en a. ex et ey : empreinte du point d'image.
fn lire_fine(rang: u32, pile: texture_2d_array<f32>, s: sampler, l: Lieu, d: vec3f, ex: vec3f, ey: vec3f, reglage: vec4f) -> vec4f {
    // Le plus petit axe de l'empreinte fixe le détail, comme le filtrage anisotrope.
    let fin = min(length(ex), length(ey));
    let part = part_fine(reglage, fin);
    if part <= 0.0 {
        return vec4f(0.0);
    }
    let p = placer(rang, l, d, fin, reglage);
    if !p.presente {
        return vec4f(0.0);
    }
    POINT_LU = 0.5 * PI / TUILE_GRANDE / p.echelle.x;
    let gx = borner(glisser(p, ex), glisser(p, ey), p.echelle.x);
    let gy = borner(glisser(p, ey), glisser(p, ex), p.echelle.x);
    var c = textureSampleGrad(pile, s, p.a, p.couche.x, gx * p.echelle.x, gy * p.echelle.x).rgb;
    var teinte = vec3f(1.0);
    if reglage.w > 0.0 && f32(p.niveau.x) >= reglage.w {
        teinte = teinte_de_la_terre(rang, pile, s, l, d, fin, max(length(ex), length(ey)), reglage);
        c = min(c * teinte, vec3f(1.0));
    }
    if p.part < 1.0 {
        if p.couche.y < 0 {
            return vec4f(c, part * p.part);
        }
        var avant = textureSampleGrad(pile, s, p.b, p.couche.y, gx * p.echelle.y, gy * p.echelle.y).rgb;
        if f32(p.niveau.y) >= reglage.w {
            avant = min(avant * teinte, vec3f(1.0));
        }
        c = mix(avant, c, p.part);
    }
    return vec4f(c, part);
}
