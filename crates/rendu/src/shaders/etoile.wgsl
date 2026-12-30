// Disque d'une étoile : assombrissement centre-bord par couleur, bord adouci.
// corps.a.rgb : luminance au centre [cd/m²]. corps.b.rgb : exposants.

@fragment
fn dessiner(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    if r.camera > 0.0 {
        discard;
    }
    let b = sqrt(r.b2);
    let point_image = max(point_a(r, 0.0), 1e-9);
    // Plus petite qu'un point, l'étoile garde son flux : sa part s'éteint avec son aire.
    let part = clamp(0.5 + (1.0 - b) / point_image, 0.0, 1.0);
    if part <= 0.0 {
        discard;
    }
    let mu = sqrt(max(1.0 - r.b2, 0.0));
    let l = corps.a.rgb * pow(vec3f(max(mu, 0.02)), corps.b.rgb);
    return vec4f(exposer(l * part), part);
}
