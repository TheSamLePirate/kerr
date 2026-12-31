// Horizon du relief vers le Soleil, cuit une fois par tuile et relu par chaque image.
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

// Pas du trajet, chacun plus long que le précédent.
const PAS_HORIZON = 30;
// Bout du trajet [rad] : 190 km, d'où un sommet de 9 km dépasse encore d'un degré et demi.
const PORTEE_HORIZON = 0.03;

@fragment
fn cuire_horizon(c: Coin) -> @location(0) vec4f {
    let t = cuissons[c.rang].place;
    let st = t.yz + (c.uv * TUILE_GRANDE - TUILE_MARGE) / TUILE * t.w;
    let n = direction_de_face(u32(t.x), st.x, st.y);
    let u = corps.lumieres[0].direction.xyz;
    let vers = u - n * dot(u, n);
    // Un point de la tuile, à ce niveau de réduction [rad].
    let point = length(fwidth(c.uv)) * 0.7071 * TUILE_GRANDE / TUILE * t.w * 0.25 * PI;
    if dot(vers, vers) < 1e-6 {
        return vec4f(0.0);
    }
    let a = normalize(vers);
    let c0 = cuissons[c.rang].coin;
    let l = Lieu(u32(t.x), vec2i(c0.xy), (c.uv * TUILE_GRANDE - TUILE_MARGE) / TUILE * c0.z);
    let ici = hauteur_neuve(l, n, point);
    let croissance = pow(PORTEE_HORIZON / point, 1.0 / f32(PAS_HORIZON));
    var tangente = 0.0;
    var s = point;
    for (var i = 0; i < PAS_HORIZON; i++) {
        // Au-delà, la courbure cache tout ce que la Terre porte.
        let baisse = 0.5 * s * s;
        if baisse > 9000.0 * corps.a.x {
            break;
        }
        let q = normalize(n + a * s);
        // Hors de la face de départ, le lieu se reprend depuis la direction : à cette distance, sa précision suffit.
        var m = decaler(l, n, a * s);
        let uv = (vec2f(m.base) + m.reste) / LIEUX;
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
            m = lieu_de(q);
        }
        let h = hauteur_neuve(m, q, max(point, (croissance - 1.0) * 0.5 * s));
        tangente = max(tangente, (h - ici - baisse) / s);
        s *= croissance;
    }
    return vec4f(sqrt(atan(tangente) / HORIZON_MAX), 0.0, 0.0, 0.0);
}
