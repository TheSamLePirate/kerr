// Sol poudreux sous la finesse des relevés : cratères, blocs et ondulations. Inventé, mais accroché au lieu : le même sol revient
// au retour. Lié par le maillage, qui lui donne sa forme, et par `roche.wgsl`, qui l'éclaire. `regolithe.rs` le refait à
// l'identique pour poser la caméra dessus.
//
// Chaque taille a sa grille, tracée sur la face du cube, deux fois plus fine que la précédente. Une maille porte au plus un cratère,
// tout entier chez elle : une seule lecture par taille, et aucune couture. À nombre égal par maille, la population suit la
// loi en D⁻² d'un sol saturé (Minton et al., Icarus 326, 2019).

struct Sol {
    // Pente, dans les axes du corps.
    pente: vec3f,
    // Hauteur ajoutée [rad].
    hauteur: f32,
    // Facteur de la couleur : la matière fraîche est plus claire, le reste varie un peu.
    clarte: f32,
    // Pente du regard qui rase l'obstacle le plus haut vers la source. Très négative : rien.
    horizon: f32,
    // Largeur du bord de cette ombre à l'image, dans la même unité.
    flou: f32,
};

const TAILLES = 12;
// Pente du bruit que vaut un dans `pentes`, par période.
const PENTE_MAX = 32.0;
// Blocs, galets, cailloux : rang de leurs grilles, 6,6 m, 1,7 m et 0,4 m sur la Lune.
const BLOCS = 3;
const TAILLES_BLOCS = 3;

fn battre(x: u32) -> u32 {
    var h = x ^ (x >> 15u);
    h *= 2246822519u;
    h ^= h >> 13u;
    h *= 3266489917u;
    return h ^ (h >> 16u);
}
// Quatre nombres de 0 à 1.
fn semer(cellule: vec2i, face: u32, sel: u32) -> vec4f {
    let q = bitcast<vec2u>(cellule) * vec2u(1597334677u, 3812015801u);
    let a = battre(q.x ^ q.y ^ (face * 8u + sel * 64u + 7u) * 2798796415u);
    let b = battre(a);
    return vec4f(vec4u(a & 65535u, a >> 16u, b & 65535u, b >> 16u)) / 65535.0;
}

struct Maille {
    cellule: vec2i,
    // Place dans la maille, de 0 à 1.
    dans: vec2f,
};
// Maille de côté 2^-k tuiles du niveau 16. Comptée en entiers : exacte partout, sans grand nombre à soustraire.
fn maille_de(l: Lieu, k: i32) -> Maille {
    var base: vec2i;
    var t: vec2f;
    if k <= 0 {
        let m = u32(-k);
        base = l.base >> vec2u(m);
        t = (vec2f(l.base & vec2i((1 << m) - 1)) + l.reste) / f32(1 << m);
    } else {
        base = l.base << vec2u(u32(k));
        t = l.reste * f32(1 << u32(k));
    }
    let e = floor(t);
    return Maille(base + vec2i(e), t - e);
}

// Finesse des relevés les plus fins [rad].
fn finesse_relevee() -> f32 {
    return 0.5 * PI / TUILE / exp2(corps.fines[2].y);
}
fn regolithe_utile(largeur: f32) -> bool {
    return corps.fines[2].z > 0.0 && largeur < 0.5 * finesse_relevee();
}

// `largeur` : finesse demandée [rad]. Ce qui est plus fin ne compte pas. `a` : direction de la source, à plat, de longueur un ; nulle,
// l'horizon n'est pas cherché. `versant` : pente des relevés dans cette direction. `rasant` : pente du rayon de la
// source.
//
// Aucun trajet : le bord d'un cratère est un cercle, et le chemin vers la source le coupe en un point connu. Ce que les tailles
// plus larges ajoutent se prolonge par leur pente.
fn regolithe(l: Lieu, n: vec3f, largeur: f32, a: vec3f, versant: f32, rasant: f32) -> Sol {
    var o = Sol(vec3f(0.0), 0.0, 1.0, -9.0, 0.0);
    let ombre = dot(a, a) > 0.5;
    if !regolithe_utile(largeur) {
        return o;
    }
    let f = axes_de_face(l.face);
    let ma = dot(n, f.m);
    // Une tuile du niveau 16 vers l'abscisse et l'ordonnée de la face, le long du sol [rad].
    let x = (f.s - n * dot(n, f.s)) * (ma * 2.0 / LIEUX);
    let y = (f.t - n * dot(n, f.t)) * (ma * 2.0 / LIEUX);
    // Vers les coins de la face, une maille se resserre : ce qu'elle porte aussi.
    let serre = ma * ma * 2.0 / LIEUX;
    let premier = i32(corps.fines[2].y) - 8;
    let sx = x / length(x);
    let sy = y / length(y);
    var frais = 0.0;
    // Pour chaque taille de bloc, pente et hauteur sans les cratères plus petits que lui : ceux-là ne se creusent pas dans la pierre.
    var large_0 = vec4f(0.0);
    var large_1 = vec4f(0.0);
    var large_2 = vec4f(0.0);
    for (var i = 0; i < TAILLES; i++) {
        let k = premier + i;
        let echelle = exp2(-f32(k));
        let cote = serre * echelle;
        let avant_lui = vec4f(o.pente, o.hauteur);
        large_0 = select(large_0, avant_lui, k <= BLOCS);
        large_1 = select(large_1, avant_lui, k <= BLOCS + 2);
        large_2 = select(large_2, avant_lui, k <= BLOCS + 4);
        // Un cratère de moins de quelques points à l'image n'est qu'un grain qui scintille.
        let vu = 1.0 - smoothstep(0.05, 0.14, largeur / cote);
        if vu <= 0.0 {
            break;
        }
        let m = maille_de(l, k);
        let s = semer(m.cellule, l.face, u32(i));
        // Rayon en part de maille. Bord et rejets compris, le cratère tient dans la sienne.
        let r = mix(0.09, 0.30, s.w * s.w);
        let g = (m.dans - 0.5 - (s.xy - 0.5) * (1.0 - 3.3 * r)) * echelle;
        let vers = x * g.x + y * g.y;
        let d = length(vers);
        let rayon = r * cote;
        if d > 1.66 * rayon {
            continue;
        }
        // Le bord n'est pas un cercle parfait : trois et cinq lobes, un peu.
        let c1 = vec2f(dot(vers, sx), dot(vers, sy)) / max(d, 1e-3 * rayon);
        let c2 = vec2f(c1.x * c1.x - c1.y * c1.y, 2.0 * c1.x * c1.y);
        let c3 = vec2f(c2.x * c1.x - c2.y * c1.y, c2.x * c1.y + c2.y * c1.x);
        let c5 = vec2f(c3.x * c2.x - c3.y * c2.y, c3.x * c2.y + c3.y * c2.x);
        let lobes = (c3.x * (s.x - 0.5) + c3.y * (s.y - 0.5)) * 0.11 + (c5.x * (s.y - 0.5) - c5.y * (s.x - 0.5)) * 0.06;
        let q = d / rayon * (1.0 + lobes);
        if q < 1.45 {
            // Jeune, creux d'un cinquième de son diamètre, au bord net. Vieux, une cuvette douce presque comblée.
            let age = pow(s.z, 3.5);
            let creux = vu * 0.40 * rayon * mix(0.06, 0.9, age);
            let avant = versant + dot(o.pente, a);
            let net = smoothstep(0.05, 0.5, age);
            let bord = net * 0.20 * exp(-14.0 * (q - 1.02) * (q - 1.02));
            let fin = 1.0 - smoothstep(1.2, 1.45, q);
            let doux = max(1.0 - q * q / 1.9, 0.0);
            let fond = mix(-doux * doux, select(0.0, max(q * q - 1.0, -0.92), q < 1.0), net);
            let ici = creux * (fond + bord * fin);
            o.hauteur += ici;
            if ombre {
                // Bord le plus proche vers la source : celui d'en face depuis le fond, celui d'avant depuis dehors.
                let b = dot(vers, a);
                let c = b * b + 1.04 * rayon * rayon - d * d;
                if c > 0.0 && net > 0.0 {
                    let t = select(-b - sqrt(c), -b + sqrt(c), q < 1.02);
                    if t > 0.10 * rayon {
                        let h = avant + net * (0.20 * net * creux - ici) / t;
                        if h > o.horizon {
                            o.horizon = h;
                            // Ce que change un point d'image le long du trajet.
                            o.flou = largeur * max(0.20 * net * creux - ici, 0.0) / (t * t);
                        }
                    }
                }
            }
            let pente = mix(doux * q * 2.1, select(0.0, 2.0 * q, q < 1.0 && q > 0.28), net) - 28.0 * (q - 1.02) * bord * fin;
            o.pente += vers * (creux * pente / (max(d, 1e-3 * rayon) * rayon));
            frais = max(frais, vu * smoothstep(0.55, 1.0, age) * fin);
        }
    }
    // Blocs, par champs plus ou moins denses. L'ombre du plus haut traverse d'autant plus de mailles que la source est basse.
    var roche = vec2f(0.0);
    let pas_utiles = clamp(i32(ceil((0.25 / max(rasant - versant, 0.03) + 0.4) / 0.6)) + 1, 1, 6);
    for (var i = 0; i < TAILLES_BLOCS; i++) {
        let k = BLOCS + 2 * i;
        let echelle = exp2(-f32(k));
        let cote = serre * echelle;
        let vu = 1.0 - smoothstep(0.02, 0.06, largeur / cote);
        if vu <= 0.0 {
            break;
        }
        let large = select(select(large_2, large_1, i == 1), large_0, i == 0);
        let m = maille_de(l, k);
        let s = semer(m.cellule, l.face, 40u + u32(i));
        let r = mix(0.06, 0.26, s.z * s.z);
        let g = (m.dans - 0.5 - (s.xy - 0.5) * (1.0 - 2.62 * r)) * echelle;
        let vers = x * g.x + y * g.y;
        let rayon = r * cote;
        var sur = false;
        if dot(vers, vers) <= 1.7 * rayon * rayon && s.w <= densite(m.cellule, i, s.w) {
            let b = bloc(vers / rayon, sx, sy, semer(m.cellule, l.face, 50u + u32(i)));
            let pose = vu * (1.0 - smoothstep(0.95, 1.3, length(vers) / rayon));
            let pierre = vu * select(vec4f(0.0), vec4f(b.xyz, b.w * rayon), b.w > 0.0);
            let dessus = mix(vec4f(o.pente, o.hauteur), large, pose) + pierre;
            o.pente = dessus.xyz;
            o.hauteur = dessus.w;
            sur = b.w > 0.0;
            if sur {
                roche = vec2f(vu, vu * mix(-0.10, 0.35, s.x));
            }
            // Un bloc plus petit se pose sur celui-ci, pas au travers.
            large_1 = mix(large_1, large, pose) + pierre;
            large_2 = mix(large_2, large, pose) + pierre;
        }
        if ombre {
            let b = horizon_des_blocs(l, i, echelle, cote, x, y, a, pas_utiles, sur);
            let h = versant + dot(large.xyz, a) + b.x * vu;
            if b.x > 0.0 && h > o.horizon {
                o.horizon = h;
                o.flou = largeur * b.x / b.y;
            }
        }
    }
    if !ombre {
        o.hauteur += ondulations(l, largeur);
        return o;
    }
    // Éclairé, le sol n'a besoin que de sa pente.
    let w = penchant(l, f, largeur);
    // La roche est plus rugueuse que la poudre, et un peu plus claire, chaque bloc à sa façon.
    o.pente += w.xyz * (1.0 + 2.5 * roche.x);
    o.clarte = w.w * (1.0 + 0.3 * frais) * (1.0 + roche.y);
    return o;
}

// Les blocs d'une taille entre ici et la source, de maille en maille. Chacun compte pour un dôme de sa hauteur. Rend aussi la distance du plus
// haut. `sur` : on est sur un bloc de cette taille, que ses facettes éclairent déjà.
fn horizon_des_blocs(l: Lieu, i: i32, echelle: f32, cote: f32, x: vec3f, y: vec3f, a: vec3f, pas_utiles: i32, sur: bool) -> vec2f {
    // La même direction, comptée en mailles.
    let xx = dot(x, x);
    let yy = dot(y, y);
    let xy = dot(x, y);
    let ax = dot(a, x);
    let ay = dot(a, y);
    let g = vec2f(ax * yy - ay * xy, ay * xx - ax * xy) / (xx * yy - xy * xy) / echelle;
    let pas = 0.6 / max(abs(g.x), abs(g.y));
    var haut = vec2f(-9.0, 1.0);
    var derniere = vec2i(-1);
    for (var j = 0; j < pas_utiles; j++) {
        let t = f32(j) * pas;
        var ici = l;
        ici.reste += g * (t * echelle);
        let m = maille_de(ici, BLOCS + 2 * i);
        if all(m.cellule == derniere) {
            continue;
        }
        derniere = m.cellule;
        if sur && j == 0 {
            continue;
        }
        let s = semer(m.cellule, l.face, 40u + u32(i));
        if s.w > densite(m.cellule, i, s.w) {
            continue;
        }
        let r = mix(0.06, 0.26, s.z * s.z);
        let c = (m.dans - 0.5 - (s.xy - 0.5) * (1.0 - 2.62 * r)) * echelle;
        // Du point de départ au centre du bloc.
        let vers = a * t - (x * c.x + y * c.y);
        let rayon = r * cote;
        let long = dot(vers, a);
        // Ses flancs s'arrêtent vers les huit dixièmes de son rayon. Au pied du bloc, l'ombre est déjà pleine.
        let travers = 1.0 - (dot(vers, vers) - long * long) / (0.7 * rayon * rayon);
        if long > 0.0 && travers > 0.0 {
            let s2 = semer(m.cellule, l.face, 50u + u32(i));
            let h = mix(0.40, 0.95, s2.x) * rayon * sqrt(travers) / max(long, 0.3 * rayon);
            if h > haut.x {
                haut = vec2f(h, max(long, 0.3 * rayon));
            }
        }
    }
    return haut;
}

// Part des mailles qui portent un bloc. Elle ne dépend que de la maille : le bloc y est tout entier, ou pas du tout. `tire` : le nombre
// auquel elle se compare ; au-delà du maximum, inutile de chercher.
fn densite(cellule: vec2i, i: i32, tire: f32) -> f32 {
    if tire > 0.55 {
        return 0.0;
    }
    let k = u32(BLOCS + 2 * i);
    let p = (vec2f(cellule & vec2i((64 << k) - 1)) + 0.5) / f32(64 << k);
    let champ = textureSampleLevel(bruit, repete, vec3f(p * 3.0, 0.71), 0.0).r;
    return mix(0.05 + 0.06 * f32(i), 0.55, smoothstep(0.15, 0.7, champ));
}

struct Facette {
    pente: vec3f,
    h: f32,
};
// La plus basse des deux, l'arête arrondie.
fn tailler(a: Facette, pente: vec3f, h: f32) -> Facette {
    let e = clamp(0.5 + (a.h - h) / 0.24, 0.0, 1.0);
    return Facette(mix(a.pente, pente, e), mix(a.h, h, e) - 0.12 * e * (1.0 - e));
}
// Un bloc à facettes : deux pans pour le dessus, six flancs, cinq épaules entre les deux, les arêtes usées. Pente, puis hauteur en rayons.
fn bloc(p: vec3f, x: vec3f, y: vec3f, s: vec4f) -> vec4f {
    let haut = mix(0.40, 0.95, s.x);
    let g1 = (x * (s.y - 0.5) + y * (s.z - 0.5)) * 0.9;
    let g2 = (x * (s.w - 0.5) - y * (s.y - 0.5)) * 1.3;
    var f = tailler(Facette(g1, haut + dot(p, g1)), g2, haut * 1.05 + dot(p, g2));
    for (var i = 0; i < 6; i++) {
        let a = (f32(i) + 0.8 * fract(s.w * f32(7 + 5 * i))) * 1.0472;
        let u = x * cos(a) + y * sin(a);
        let raide = mix(1.1, 3.0, fract(s.x * f32(11 + 3 * i)));
        f = tailler(f, -raide * u, raide * (mix(0.66, 0.95, fract(s.y * f32(13 + 7 * i))) - dot(p, u)));
    }
    for (var i = 0; i < 5; i++) {
        let a = (f32(i) + 0.7 * fract(s.z * f32(5 + 8 * i))) * 1.2566;
        let u = x * cos(a) + y * sin(a);
        let doux = mix(0.45, 0.95, fract(s.w * f32(9 + 4 * i)));
        f = tailler(f, -doux * u, haut * mix(0.78, 1.10, fract(s.x * f32(17 + 5 * i))) + doux * (0.32 - dot(p, u)));
    }
    // Un cône ferme tout : aucun flanc ne sort de la maille.
    let loin = length(p);
    f = tailler(f, p * (-2.5 / max(loin, 1e-3)), 2.5 * (1.15 - loin));
    return vec4f(f.pente, f.h);
}

// Agrandi, le bruit se lit sur neuf points, par une courbe dont la pente est continue. Entre deux points d'une lecture ordinaire, le sol serait plat et
// la lumière casserait à chaque raccord.
fn bruit_lisse(p: vec2f, tranche: i32) -> f32 {
    let q = p * 64.0;
    let c = floor(q);
    let u = q - c;
    let x = array<f32, 3>(0.5 * (1.0 - u.x) * (1.0 - u.x), 0.75 - (u.x - 0.5) * (u.x - 0.5), 0.5 * u.x * u.x);
    let y = array<f32, 3>(0.5 * (1.0 - u.y) * (1.0 - u.y), 0.75 - (u.y - 0.5) * (u.y - 0.5), 0.5 * u.y * u.y);
    var o = 0.0;
    for (var j = 0; j < 3; j++) {
        var ligne = 0.0;
        for (var i = 0; i < 3; i++) {
            ligne += x[i] * textureLoad(bruit, vec3i((vec2i(c) + vec2i(i, j) - 1) & vec2i(63), tranche & 63), 0).r;
        }
        o += ligne * y[j];
    }
    return o;
}

// Place dans le bruit pour la taille `i`, en périodes, et l'inverse pour une pente. Une taille sur deux est tournée : alignées, leurs trames se
// verraient. La rotation garde un nombre entier de périodes.
fn tourner(p: vec2f, i: i32) -> vec2f {
    return select(vec2f(p.x + 0.5 * p.y, p.y - 0.5 * p.x), p, (i & 1) == 0);
}
fn detourner(p: vec2f, i: i32) -> vec2f {
    return select(vec2f(p.x - 0.5 * p.y, p.y + 0.5 * p.x), p, (i & 1) == 0);
}
// Sous le mètre, la poudre garde des mottes plus marquées.
fn force_de(i: i32) -> f32 {
    return select(0.0065, 0.011, i > 3);
}
// Entre les cratères, un sol remué de longue date. Pente typique : quelques degrés. Un nombre entier de périodes par soixante-quatre
// tuiles : le compte entier de la caméra peut sauter.
fn ondulations(l: Lieu, largeur: f32) -> f32 {
    let place = vec2f(l.base & vec2i(63)) + l.reste;
    var o = 0.0;
    var tours = 1.0 / 64.0;
    for (var i = 0; i < 6; i++) {
        let periode = 0.5 * PI / LIEUX / tours;
        let niveau = log2(largeur / periode * 64.0) + 0.5;
        if niveau > 4.0 {
            break;
        }
        var h = 0.0;
        if niveau < 0.0 {
            h = bruit_lisse(tourner(place * tours, i), 11 * i);
        } else {
            h = textureSampleLevel(bruit, repete, vec3f(tourner(place * tours, i), (f32(11 * i) + 0.5) / 64.0), niveau).r;
        }
        o += h * force_de(i) * (1.0 - smoothstep(2.5, 4.0, niveau)) * periode;
        tours *= 8.0;
    }
    return o;
}
// La pente des mêmes ondulations, préparée d'avance (`regolithe.rs`), puis un facteur de couleur.
fn penchant(l: Lieu, f: Face, largeur: f32) -> vec4f {
    let place = vec2f(l.base & vec2i(63)) + l.reste;
    var o = vec4f(0.0, 0.0, 0.0, 1.0);
    var tours = 1.0 / 64.0;
    for (var i = 0; i < 6; i++) {
        let niveau = log2(largeur * tours * (128.0 * LIEUX / PI)) + 0.5;
        if niveau > 4.0 {
            break;
        }
        let w = textureSampleLevel(pentes, repete, tourner(place * tours, i), i, max(niveau, 0.0)).xyz;
        let v = vec3f(detourner(w.xy, i), w.z);
        let vu = 1.0 - smoothstep(2.5, 4.0, niveau);
        o += vec4f((f.s * v.x + f.t * v.y) * (PENTE_MAX * force_de(i) * vu), 0.0);
        o.w *= 1.0 + 0.09 * v.z * vu;
        tours *= 8.0;
    }
    return o;
}
