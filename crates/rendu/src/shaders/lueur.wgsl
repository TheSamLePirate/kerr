// Cache de lumière des nuages : calculé par tranches d'altitude, relu par tous les points de l'image.
@group(3) @binding(0) var sortie: texture_storage_3d<rgba8unorm, write>;

fn matiere_ici(p: vec3f, largeur: f32) -> f32 {
    let h = altitude(p);
    if h < 0.0 || h > PLAFOND {
        return 0.0;
    }
    let k = champ_a(normale(p), niveau_champ(largeur), h);
    return select(0.0, profil((h - k.base) / max(k.sommet - k.base, 1.0), k) * k.c, k.c > 0.008);
}

@compute @workgroup_size(8, 8, 1)
fn cuire(@builtin(global_invocation_id) id: vec3u) {
    let t = textureDimensions(sortie);
    let z = id.z + u32(boite.source.w);
    if id.x >= t.x || id.y >= t.y || z >= t.z {
        return;
    }
    let s = (vec2f(id.xy) + 0.5) / vec2f(t.xy) * 2.0 - 1.0;
    let a = boite.nord.w;
    let x = boite.est.w * s * (abs(s) + 2.0 * a) / (1.0 + 2.0 * a);
    let r2 = dot(x, x);
    let place = vec3u(id.xy, z);
    if r2 >= 0.9999 {
        textureStore(sortie, place, vec4f(1.0, 1.0, 0.0, 1.0));
        return;
    }
    let m = corps.a.x;
    let n = boite.est.xyz * x.x + boite.nord.xyz * x.y + boite.haut.xyz * sqrt(1.0 - r2);
    let p = n * (1.0 + (f32(z) + 0.5) / f32(t.z) * PLAFOND * m);
    let u = corps.lumieres[astre(n)].direction.xyz;
    // Largeur d'une case : lire plus fin ferait fourmiller.
    let case_ici = boite.est.w * (2.0 * max(abs(s.x), abs(s.y)) + 2.0 * a) / (1.0 + 2.0 * a) * 2.0 / f32(t.x);
    // Vers le Soleil, des pas de plus en plus longs : soixante-dix kilomètres en douze.
    var tau = 0.0;
    var long = 500.0 * m;
    var s0 = 0.0;
    if dot(n, u) > -0.12 {
        for (var i = 0; i < 12; i++) {
            let q = p + u * s0;
            if altitude(q) > PLAFOND || altitude(q) < -100.0 || tau > 85.0 {
                break;
            }
            tau += tau_segment(q, u, long, max(case_ici, 0.5 * long));
            s0 += long;
            long *= 1.42;
        }
    }
    let l = max(case_ici, 5.0e-4);
    let couvert = 0.31 * matiere_ici(p + n * (800.0 * m), l) + 0.30 * matiere_ici(p + n * (2300.0 * m), 1.5 * l)
        + 0.23 * matiere_ici(p + n * (5300.0 * m), 2.0 * l) + 0.16 * matiere_ici(p + n * (10000.0 * m), 3.0 * l);
    let masse = matiere_ici(p, l);
    let cote = normalize(u - n * dot(u, n) + vec3f(1e-6));
    let dessous = 0.26 * matiere_ici(p - n * (900.0 * m), l) + 0.28 * matiere_ici(p - n * (2200.0 * m), 1.5 * l)
        + 0.24 * matiere_ici(p + (cote * 2900.0 - n * 1200.0) * m, 1.5 * l) + 0.22 * matiere_ici(p + (cote * 6700.0 - n * 2300.0) * m, 2.0 * l);
    textureStore(sortie, place, vec4f(1.0 / (1.0 + 0.24 * tau), exp(-3.8 * couvert),
        masse * (0.67 * exp(-0.21 * tau) + 0.33 * exp(-0.047 * tau)), exp(-4.15 * dessous)));
}
