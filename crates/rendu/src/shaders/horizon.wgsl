// Horizon du relief vers le Soleil, et part de ciel que voit le sol, cuits une fois par tuile et relus par chaque image.
//
// Un point est à l'ombre quand le Soleil est plus bas que le relief dans sa direction. Cette hauteur ne dépend que du lieu et
// de l'azimut du Soleil, qui change d'un degré en quatre minutes : la recalculer à chaque point de chaque image serait du
// travail refait. Lié avec `terrain.wgsl`, dont il reprend les liaisons.
//
// Trois temps. Ce qui est loin d'un point varie lentement autour de lui : la crête lointaine et la part de ciel se cherchent sur
// une grille quatre fois plus large (`chercher_loin`). La part de ciel se finit à demi-finesse (`cuire_ciel`). Puis chaque
// point cherche ce qui lui cache le Soleil de près, dans sa propre tuile, et garde le plus haut des deux (`cuire`). Les niveaux de
// réduction en sont la moyenne (`reduire`).

struct Cuisson {
    // Face, coin de la tuile en abscisse et ordonnée, côté [−1, 1].
    place: vec4f,
    // Coin en tuiles du niveau 16, côté dans cette unité, couche.
    coin: vec4f,
};
@group(0) @binding(0) var<storage, read> cuissons: array<Cuisson>;
// Tangente de l'horizon lointain vers le Soleil, un point sur sa distance, et le même en moyenne pour le ciel.
@group(0) @binding(1) var loin: texture_2d<f32>;
// Tangente de l'horizon lointain dans huit directions.
@group(0) @binding(2) var ciel_a: texture_2d<f32>;
@group(0) @binding(3) var ciel_b: texture_2d<f32>;
// Part de ciel finie. Lue seulement par `cuire_tout`, qui ne lit pas les deux d'avant.
@group(0) @binding(2) var ciel: texture_2d<f32>;

struct Coin {
    @builtin(position) place: vec4f,
    // Place dans la tuile, de 0 à 1, marge comprise.
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) rang: u32,
};
@vertex
fn couvrir_tuile(@builtin(vertex_index) i: u32, @builtin(instance_index) k: u32) -> Coin {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Coin(vec4f(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0), p, k);
}

// Hauteur de la meilleure tuile [rayons], même si elle commence tout juste à paraître : son horizon doit être le sien.
fn hauteur_neuve(l: Lieu, n: vec3f, largeur: f32) -> f32 {
    let p = placer(2u, l, n, largeur, corps.fines[2]);
    if !p.presente {
        return hauteur_de_base(n, largeur);
    }
    return hauteur_de_tuile(p.a, p.couche.x, p.echelle.x, largeur);
}

// Part de ciel : autant de directions, autant de pas dans chacune, et le bout du trajet [rad], 25 km sur Terre.
const DIRECTIONS = 8;
const PAS_CIEL = 10;
const PORTEE_CIEL = 0.004;

struct Endroit {
    n: vec3f,
    l: Lieu,
    // Un point de la tuile, à ce niveau de réduction [rad].
    point: f32,
    // Le même à pleine finesse.
    fin: f32,
    couche: i32,
    hauteur: f32,
};
fn hauteur_ici(e: Endroit, uv: vec2f, largeur: f32) -> f32 {
    return hauteur_de_tuile(uv, e.couche, 0.5 * PI / TUILE_GRANDE / e.fin, largeur);
}
fn endroit(uv: vec2f, rang: u32, pas: f32) -> Endroit {
    let t = cuissons[rang].place;
    let c = cuissons[rang].coin;
    let dans = (uv * TUILE_GRANDE - TUILE_MARGE) / TUILE;
    var e: Endroit;
    e.n = direction_de_face(u32(t.x), t.y + dans.x * t.w, t.z + dans.y * t.w);
    e.point = pas * 0.7071 * TUILE_GRANDE / TUILE * t.w * 0.25 * PI;
    e.fin = t.w * 0.25 * PI / TUILE;
    e.l = Lieu(u32(t.x), vec2i(c.xy), dans * c.z);
    e.couche = i32(c.w);
    // Dans sa propre tuile : la tuile plus large qui a cette finesse n'a pas tout à fait les mêmes hauteurs.
    e.hauteur = hauteur_ici(e, uv, e.point);
    return e;
}
// Hauteur à `s` radians dans la direction `a`, vue avec cette finesse.
fn hauteur_vers(e: Endroit, a: vec3f, s: f32, largeur: f32) -> f32 {
    // Hors de la face de départ, le lieu se reprend depuis la direction : à cette distance, sa précision suffit.
    let q = normalize(e.n + a * s);
    var m = decaler(e.l, e.n, a * s);
    let uv = (vec2f(m.base) + m.reste) / LIEUX;
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        m = lieu_de(q);
    }
    return hauteur_neuve(m, q, largeur);
}

// Pas du trajet, chacun plus long que le précédent.
const PAS_HORIZON = 30;
// Puis autour de la crête trouvée, d'un pas avant à un pas après : à un kilomètre, un pas large en fait quatre cents mètres et
// moyennerait une crête étroite avec le vide qui l'entoure.
const PAS_CRETE = 12;
// Bout du trajet [rad] : 190 km sur Terre, d'où un sommet de 9 km dépasse encore d'un degré et demi. Un astre plus petit se courbe plus
// vite, mais une même hauteur y porte plus loin en angle.
fn portee_horizon() -> f32 {
    return 0.03 * sqrt(6.378e6 * corps.a.x);
}

// Ce qui est près : autant de points de la tuile. Au-delà, un pas couvre quatre points, comme ceux de la grille large.
const PRES = 32.0;
// La grille large commence plus tôt, de deux de ses points : une crête à la limite y manquerait à un point sur deux, et
// l'interpolation raccourcirait son ombre.
const RECOUVRE = 8.0;
const LARGE = 132.0;

// Vers le Soleil, sur le sol. Nul quand il est à la verticale.
fn cap_du_soleil(n: vec3f) -> vec3f {
    let u = corps.lumieres[0].direction.xyz;
    let vers = u - n * dot(u, n);
    return select(vec3f(0.0), normalize(vers), dot(vers, vers) >= 1e-6);
}

// Tangentes entre lesquelles affiner une crête : plus basse, elle ne cachera pas le Soleil même affinée ; plus haute, elle le cache
// déjà. Le Soleil peut tourner de deux centièmes (`TOURNE`, `tuiles.rs`) avant que l'horizon se refasse : la marge en compte la moitié de plus.
const TOURNE = 0.03;
fn autour_du_soleil(n: vec3f) -> vec2f {
    let haut = dot(corps.lumieres[0].direction.xyz, n);
    let plat = sqrt(max(1.0 - haut * haut, 0.0));
    return vec2f(0.5 * (haut - TOURNE * plat) / (plat + TOURNE * abs(haut)), (haut + TOURNE * plat) / max(plat - TOURNE * abs(haut), 1e-3));
}

// Pire tangente au-delà de `PRES`, sous zéro comprise : la hauteur exacte de chaque point la relèvera peut-être. Et un point sur
// sa distance, pour cette correction.
fn horizon_lointain(e: Endroit) -> vec2f {
    let a = cap_du_soleil(e.n);
    var o = vec2f(-1.0, 0.0);
    if dot(a, a) == 0.0 {
        return o;
    }
    let croissance = pow(portee_horizon() / e.fin, 1.0 / f32(PAS_HORIZON));
    var s = (PRES - RECOUVRE) * e.fin;
    for (var i = 0; i < PAS_HORIZON; i++) {
        // Au-delà, la courbure cache tout ce que la Terre porte.
        let baisse = 0.5 * s * s;
        if s >= portee_horizon() || baisse > 9000.0 * corps.a.x {
            break;
        }
        let ici = (hauteur_vers(e, a, s, (croissance - 1.0) * 0.5 * s) - e.hauteur - baisse) / s;
        if ici > o.x {
            o = vec2f(ici, e.fin / s);
        }
        s *= croissance;
    }
    // Chaque point reprendra cette tangente depuis sa propre hauteur : la marge est plus large ici.
    let utile = autour_du_soleil(e.n) + vec2f(-0.05, 0.05);
    if o.y > 0.0 && o.x > utile.x && o.x < utile.y {
        let fine = pow(croissance, 2.0 / f32(PAS_CRETE));
        s = e.fin / (o.y * croissance);
        // Une crête lue à la largeur de la grille serait aplatie, et l'ombre trop courte.
        for (var i = 0; i <= PAS_CRETE; i++) {
            let ici = (hauteur_vers(e, a, s, max(e.fin, (fine - 1.0) * 0.5 * s)) - e.hauteur - 0.5 * s * s) / s;
            if ici > o.x {
                o = vec2f(ici, e.fin / s);
            }
            s *= fine;
        }
    }
    return o;
}

// Hauteur près du point : dans sa tuile, une seule lecture. Hors d'elle, la recherche entière.
fn hauteur_pres(e: Endroit, a: vec3f, s: f32, largeur: f32, uv: vec2f) -> f32 {
    // Une lecture large déborde de la tuile avant son centre, et lirait le bord opposé.
    let bord = 0.5 * max(largeur / e.fin, 1.0) / TUILE_GRANDE;
    if any(uv < vec2f(bord)) || any(uv > vec2f(1.0 - bord)) {
        return hauteur_vers(e, a, s, largeur);
    }
    return hauteur_ici(e, uv, largeur);
}

// Déplacement dans la tuile, par radian, vers `a`. De près, il est droit.
fn pas_dans_la_tuile(e: Endroit, a: vec3f) -> vec2f {
    let bout = 32.0 * e.fin;
    let cote = e.fin * TUILE / (0.5 * PI) * LIEUX;
    return (decaler(e.l, e.n, a * bout).reste - e.l.reste) / cote * (TUILE / TUILE_GRANDE) / bout;
}

fn horizon_du_soleil(e: Endroit, uv: vec2f, lointain: vec2f) -> f32 {
    // La grille large part de sa propre hauteur, moyenne de quatre points : la tangente se reprend depuis celle d'ici.
    let large = hauteur_ici(e, uv, 4.0 * e.fin);
    var tangente = max(lointain.x + (large - e.hauteur) * lointain.y / e.fin, 0.0);
    let a = cap_du_soleil(e.n);
    let bout = PRES * e.fin;
    let pas = pas_dans_la_tuile(e, a);
    let croissance = pow(portee_horizon() / e.fin, 1.0 / f32(PAS_HORIZON));
    var pres = 0.0;
    var crete = 0.0;
    var s = e.point;
    for (var i = 0; i < PAS_HORIZON; i++) {
        if s >= bout || s >= portee_horizon() {
            break;
        }
        let h = hauteur_pres(e, a, s, max(e.point, (croissance - 1.0) * 0.5 * s), uv + pas * s);
        let ici = (h - e.hauteur - 0.5 * s * s) / s;
        if ici > pres {
            pres = ici;
            crete = s;
        }
        s *= croissance;
    }
    // Affinée, une crête proche monte encore : elle peut dépasser la lointaine, qui l'est déjà.
    let utile = autour_du_soleil(e.n);
    let affiner = pres > 0.5 * tangente && pres > utile.x && max(pres, tangente) < utile.y;
    tangente = max(tangente, pres);
    if affiner {
        let fine = pow(croissance, 2.0 / f32(PAS_CRETE));
        s = max(crete / croissance, e.point);
        for (var i = 0; i <= PAS_CRETE; i++) {
            let h = hauteur_pres(e, a, s, max(e.point, (fine - 1.0) * 0.5 * s), uv + pas * s);
            tangente = max(tangente, (h - e.hauteur - 0.5 * s * s) / s);
            s *= fine;
        }
    }
    return sqrt(atan(tangente) / HORIZON_MAX);
}

fn cap_du_ciel(k: i32) -> vec2f {
    let angle = 2.0 * PI * (f32(k) + 0.5) / f32(DIRECTIONS);
    return vec2f(cos(angle), sin(angle));
}
fn croissance_du_ciel(e: Endroit) -> f32 {
    return pow(PORTEE_CIEL / e.fin, 1.0 / f32(PAS_CIEL));
}
struct Lointain {
    @location(0) soleil: vec4f,
    @location(1) ciel_a: vec4f,
    @location(2) ciel_b: vec4f,
};
// Premier temps, sur la grille large. Une tuile qui arrive cherche les deux.
@fragment
fn chercher_loin_tout(c: Coin) -> Lointain {
    let e = endroit(c.uv, c.rang, length(fwidth(c.uv)));
    let b = base_locale(e.n);
    let croissance = croissance_du_ciel(e);
    var t: array<f32, 8>;
    var inverse = 0.0;
    for (var k = 0; k < DIRECTIONS; k++) {
        let cap = cap_du_ciel(k);
        let a = b.est * cap.x + b.nord * cap.y;
        var pire = vec2f(-1.0, 0.0);
        var s = e.fin;
        for (var i = 0; i < PAS_CIEL; i++) {
            if s >= (PRES - RECOUVRE) * e.fin {
                let ici = (hauteur_vers(e, a, s, min(croissance - 1.0, 1.0) * 0.5 * s) - e.hauteur - 0.5 * s * s) / s;
                if ici > pire.x {
                    pire = vec2f(ici, e.fin / s);
                }
            }
            s *= croissance;
        }
        t[k] = pire.x;
        inverse += pire.y / f32(DIRECTIONS);
    }
    return Lointain(vec4f(horizon_lointain(e), inverse, 0.0), vec4f(t[0], t[1], t[2], t[3]), vec4f(t[4], t[5], t[6], t[7]));
}
// Le Soleil a tourné : la part de ciel reste.
@fragment
fn chercher_loin(c: Coin) -> @location(0) vec4f {
    return vec4f(horizon_lointain(endroit(c.uv, c.rang, length(fwidth(c.uv)))), 0.0, 0.0);
}
// Part de la lumière d'un ciel uni que reçoit le sol : la moyenne des cos² de l'horizon sur tous les azimuts. Sur un versant
// uni, elle vaut (1 + cos pente) / 2, comme il se doit : la pente y est déjà.
fn part_de_ciel(e: Endroit, uv: vec2f, a: vec4f, b: vec4f, inverse: f32) -> f32 {
    let base = base_locale(e.n);
    let bout = PRES * e.fin;
    let est = pas_dans_la_tuile(e, base.est);
    let nord = pas_dans_la_tuile(e, base.nord);
    let croissance = croissance_du_ciel(e);
    let releve = (hauteur_ici(e, uv, 4.0 * e.fin) - e.hauteur) * inverse / e.fin;
    let t = array<f32, 8>(a.x, a.y, a.z, a.w, b.x, b.y, b.z, b.w);
    var somme = 0.0;
    for (var k = 0; k < DIRECTIONS; k++) {
        let cap = cap_du_ciel(k);
        let vers = base.est * cap.x + base.nord * cap.y;
        let pas = est * cap.x + nord * cap.y;
        var tangente = max(t[k] + releve, 0.0);
        var s = e.fin;
        for (var i = 0; i < PAS_CIEL; i++) {
            if s >= bout {
                break;
            }
            // À demi-finesse, le tout premier pas compte encore : le pied d'un mur s'y joue.
            if s >= 0.4 * e.point {
                let h = hauteur_pres(e, vers, s, max(e.fin, min(croissance - 1.0, 1.0) * 0.5 * s), uv + pas * s);
                tangente = max(tangente, (h - e.hauteur - 0.5 * s * s) / s);
            }
            s *= croissance;
        }
        somme += 1.0 / (1.0 + tangente * tangente);
    }
    return somme / f32(DIRECTIONS);
}

fn lointain(t: texture_2d<f32>, uv: vec2f) -> vec4f {
    return textureSampleLevel(t, carte, clamp(uv, vec2f(0.5 / LARGE), vec2f(1.0 - 0.5 / LARGE)), 0.0);
}
// Deuxième temps, à demi-finesse : la part de ciel varie doucement, même au pied d'un mur.
@fragment
fn cuire_ciel(c: Coin) -> @location(0) vec4f {
    let e = endroit(c.uv, c.rang, length(fwidth(c.uv)));
    let part = part_de_ciel(e, c.uv, lointain(ciel_a, c.uv), lointain(ciel_b, c.uv), lointain(loin, c.uv).z);
    return vec4f(part, 0.0, 0.0, 0.0);
}
// Troisième temps, à pleine finesse.
@fragment
fn cuire_tout(c: Coin) -> @location(0) vec4f {
    let e = endroit(c.uv, c.rang, length(fwidth(c.uv)));
    return vec4f(horizon_du_soleil(e, c.uv, lointain(loin, c.uv).xy), lointain(ciel, c.uv).x, 0.0, 0.0);
}
@fragment
fn cuire(c: Coin) -> @location(0) vec4f {
    let e = endroit(c.uv, c.rang, length(fwidth(c.uv)));
    return vec4f(horizon_du_soleil(e, c.uv, lointain(loin, c.uv).xy), 0.0, 0.0, 0.0);
}

@group(0) @binding(0) var plus_fin: texture_2d<f32>;
// Un niveau de réduction, d'après le précédent : la moyenne des quatre angles, pas de leurs racines.
@fragment
fn reduire(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let coin = 2 * vec2i(place.xy);
    var somme = vec2f(0.0);
    for (var i = 0; i < 4; i++) {
        let v = textureLoad(plus_fin, coin + vec2i(i & 1, i >> 1u), 0).rg;
        somme += 0.25 * vec2f(v.x * v.x, v.y);
    }
    return vec4f(sqrt(somme.x), somme.y, 0.0, 0.0);
}
