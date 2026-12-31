// Hauteurs des sommets d'une parcelle. Le sol ne bouge pas : elles se calculent quand la parcelle paraît, ou quand une de ses tuiles
// change, puis `terrain.wgsl` les relit à chaque image.

struct Travail {
    // Face, place dans `hauteurs`, maille [rad], côté en tuiles du niveau 16.
    a: vec4f,
    // Coin en tuiles du niveau 16 : compte, puis reste.
    b: vec4f,
    // Coin sur la face, de -1 à 1, et côté dans cette unité.
    c: vec4f,
};
@group(0) @binding(0) var<storage, read> travaux: array<Travail>;
@group(0) @binding(1) var<storage, read_write> hauteurs: array<f32>;

// Les mêmes que dans `terrain.wgsl`.
const MAILLES = 32u;
const FINES = (MAILLES + 1u) * (MAILLES + 1u);
const LARGES = (MAILLES / 2u + 1u) * (MAILLES / 2u + 1u);

@compute @workgroup_size(64)
fn calculer(@builtin(workgroup_id) lot: vec3u, @builtin(local_invocation_index) i: u32) {
    let rang = lot.x * 64u + i;
    if rang >= FINES + LARGES {
        return;
    }
    let t = travaux[lot.y];
    // D'abord chaque sommet à sa finesse, puis un sur deux comme le voit le niveau plus large.
    let large = rang >= FINES;
    let r = select(rang, rang - FINES, large);
    let cotes = select(MAILLES, MAILLES / 2u, large) + 1u;
    let uv = vec2f(f32(r % cotes), f32(r / cotes)) / f32(cotes - 1u);
    let st = t.c.xy + uv * t.c.z;
    let face = u32(t.a.x);
    let n = direction_de_face(face, st.x, st.y);
    let lieu = Lieu(face, vec2i(t.b.xy), t.b.zw + uv * t.a.w);
    // Un rien plus large que la maille : l'arrondi ne doit pas choisir une tuile plus fine que celle que `terrain.rs` suit.
    let largeur = t.a.z * select(1.0005, 2.001, large);
    var h = hauteur_au(lieu, n, largeur);
    if corps.aplati.w > 1.0 {
        h += regolithe(lieu, n, largeur, vec3f(0.0), 0.0, 1.0).hauteur;
    }
    hauteurs[u32(t.a.y) * (FINES + LARGES) + rang] = h / corps.a.x;
}
