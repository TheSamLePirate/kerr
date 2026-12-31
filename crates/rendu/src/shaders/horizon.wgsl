// Horizon du relief vers le Soleil, et part de ciel que voit le sol, cuits une fois par tuile et relus par chaque image.
//
// Un point est à l'ombre quand le Soleil est plus bas que le relief dans sa direction. Cette hauteur ne dépend que du lieu et
// de l'azimut du Soleil, qui change d'un degré en quatre minutes : la recalculer à chaque point de chaque image serait du
// travail refait. Lié avec `terrain.wgsl`, dont il reprend les liaisons.

struct Cuisson {
    // Face, coin de la tuile en abscisse et ordonnée, côté [−1, 1].
    place: vec4f,
    // Coin en tuiles du niveau 16, côté dans cette unité.
    coin: vec4f,
};
@group(0) @binding(0) var<storage, read> cuissons: array<Cuisson>;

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
    hauteur: f32,
};
fn endroit(uv: vec2f, rang: u32, pas: f32) -> Endroit {
    let t = cuissons[rang].place;
    let c = cuissons[rang].coin;
    let dans = (uv * TUILE_GRANDE - TUILE_MARGE) / TUILE;
    var e: Endroit;
    e.n = direction_de_face(u32(t.x), t.y + dans.x * t.w, t.z + dans.y * t.w);
    e.point = pas * 0.7071 * TUILE_GRANDE / TUILE * t.w * 0.25 * PI;
    e.l = Lieu(u32(t.x), vec2i(c.xy), dans * c.z);
    e.hauteur = hauteur_neuve(e.l, e.n, e.point);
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

// Part de la lumière d'un ciel uni que reçoit le sol : la moyenne des cos² de l'horizon sur tous les azimuts. Sur un versant
// uni, elle vaut (1 + cos pente) / 2, comme il se doit : la pente y est déjà.
fn part_de_ciel(e: Endroit) -> f32 {
    let b = base_locale(e.n);
    let croissance = pow(PORTEE_CIEL / e.point, 1.0 / f32(PAS_CIEL));
    var somme = 0.0;
    for (var k = 0; k < DIRECTIONS; k++) {
        let angle = 2.0 * PI * (f32(k) + 0.5) / f32(DIRECTIONS);
        let a = b.est * cos(angle) + b.nord * sin(angle);
        var tangente = 0.0;
        var s = e.point;
        for (var i = 0; i < PAS_CIEL; i++) {
            let h = hauteur_vers(e, a, s, max(e.point, min(croissance - 1.0, 1.0) * 0.5 * s));
            tangente = max(tangente, (h - e.hauteur - 0.5 * s * s) / s);
            s *= croissance;
        }
        somme += 1.0 / (1.0 + tangente * tangente);
    }
    return somme / f32(DIRECTIONS);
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

fn horizon_du_soleil(e: Endroit) -> f32 {
    let u = corps.lumieres[0].direction.xyz;
    let vers = u - e.n * dot(u, e.n);
    if dot(vers, vers) < 1e-6 {
        return 0.0;
    }
    let a = normalize(vers);
    let croissance = pow(portee_horizon() / e.point, 1.0 / f32(PAS_HORIZON));
    var tangente = 0.0;
    var crete = 0.0;
    var s = e.point;
    for (var i = 0; i < PAS_HORIZON; i++) {
        // Au-delà, la courbure cache tout ce que la Terre porte.
        let baisse = 0.5 * s * s;
        if baisse > 9000.0 * corps.a.x {
            break;
        }
        let h = hauteur_vers(e, a, s, max(e.point, (croissance - 1.0) * 0.5 * s));
        let ici = (h - e.hauteur - baisse) / s;
        if ici > tangente {
            tangente = ici;
            crete = s;
        }
        s *= croissance;
    }
    if crete > 0.0 {
        let fine = pow(croissance, 2.0 / f32(PAS_CRETE));
        s = max(crete / croissance, e.point);
        for (var i = 0; i <= PAS_CRETE; i++) {
            let h = hauteur_vers(e, a, s, max(e.point, (fine - 1.0) * 0.5 * s));
            tangente = max(tangente, (h - e.hauteur - 0.5 * s * s) / s);
            s *= fine;
        }
    }
    return sqrt(atan(tangente) / HORIZON_MAX);
}

// Une tuile qui arrive : les deux.
@fragment
fn cuire_tout(c: Coin) -> @location(0) vec4f {
    let e = endroit(c.uv, c.rang, length(fwidth(c.uv)));
    return vec4f(horizon_du_soleil(e), part_de_ciel(e), 0.0, 0.0);
}
// Le Soleil a tourné : la part de ciel reste.
@fragment
fn cuire_horizon(c: Coin) -> @location(0) vec4f {
    return vec4f(horizon_du_soleil(endroit(c.uv, c.rang, length(fwidth(c.uv)))), 0.0, 0.0, 0.0);
}
