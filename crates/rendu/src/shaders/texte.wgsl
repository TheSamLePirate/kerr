// Texte et aplats de l'interface, posés sur l'image finale déjà codée en sRGB.

struct Signe {
    // Place et taille [points].
    @location(0) place: vec4f,
    // Place dans l'atlas, en points de l'atlas. Taille nulle : aplat.
    @location(1) source: vec4f,
    @location(2) couleur: vec4f,
};
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var<uniform> taille: vec4f;

struct Sommet {
    @builtin(position) place: vec4f,
    @location(0) source: vec2f,
    @location(1) @interpolate(flat) plein: f32,
    @location(2) @interpolate(flat) couleur: vec4f,
};

@vertex
fn poser(@builtin(vertex_index) i: u32, s: Signe) -> Sommet {
    let coin = vec2f(f32(i & 1u), f32((i >> 1u) & 1u));
    let p = s.place.xy + coin * s.place.zw;
    var r: Sommet;
    r.place = vec4f(p.x / taille.x * 2.0 - 1.0, 1.0 - p.y / taille.y * 2.0, 0.0, 1.0);
    r.source = s.source.xy + coin * s.source.zw;
    r.plein = select(0.0, 1.0, s.source.z == 0.0);
    r.couleur = s.couleur;
    return r;
}

@fragment
fn remplir(s: Sommet) -> @location(0) vec4f {
    // Signes dessinés à leur taille exacte, sur des points entiers : la lecture directe est la plus nette.
    let part = max(textureLoad(atlas, vec2u(s.source), 0).r, s.plein);
    return vec4f(s.couleur.rgb, s.couleur.a * part);
}
