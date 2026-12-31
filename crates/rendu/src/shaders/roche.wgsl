// Corps sans air : relief parcouru par le rayon, ombres portées par ce même relief, sol poudreux.
//
// corps.a : inverse du rayon [1/m], hauteurs minimale et maximale (espace unité), facteur d'albédo.
// corps.b : 1 si le relief est assez grand à l'image pour être parcouru, puis loi de phase, éclairement réfracté.

@group(1) @binding(1) var carte: sampler;
@group(1) @binding(2) var couleur: texture_2d<f32>;
@group(1) @binding(3) var relief: texture_2d<f32>;
// Pour un angle de phase de 0 à 180° : éclat du sol relativement à la pleine phase.
@group(1) @binding(4) var<uniform> phases: array<vec4f, 46>;
// Lumière réfractée par l'air du corps écran, selon la distance au centre de l'ombre en rayons apparents, de 0 à 1,5.
@group(1) @binding(5) var<uniform> penombre: array<vec4f, 64>;

@group(1) @binding(6) var grille_couleur: texture_2d_array<u32>;
@group(1) @binding(7) var pile_couleur: texture_2d_array<f32>;
@group(1) @binding(8) var grille_relief: texture_2d_array<u32>;
@group(1) @binding(9) var pile_relief: texture_2d_array<f32>;

fn maille() -> f32 {
    return 2.0 * PI / f32(textureDimensions(relief).x);
}

fn hauteur_de_base(n: vec3f, largeur: f32) -> f32 {
    return textureSampleLevel(relief, carte, place_equirect(n), max(log2(largeur / maille()), 0.0)).r * corps.a.x;
}

// Hauteur [rayons] vue avec cette finesse [rad]. La carte de base n'est lue que si une tuile ne la remplace pas toute.
fn hauteur(n: vec3f, largeur: f32) -> f32 {
    let part = corps.fines[1].z * (1.0 - smoothstep(0.6, 1.0, largeur / maille()));
    if part <= 0.0 {
        return hauteur_de_base(n, largeur);
    }
    let p = placer(grille_relief, n, corps.fines[1]);
    if !p.presente {
        return hauteur_de_base(n, largeur);
    }
    let m = 0.5 * PI / TUILE_GRANDE / p.echelle;
    let f = textureSampleLevel(pile_relief, carte, p.a, p.couche.x, max(log2(largeur / m.x), 0.0)).r * corps.a.x;
    if part >= 1.0 && p.part >= 1.0 {
        return f;
    }
    let base = hauteur_de_base(n, largeur);
    var avant = base;
    if p.part < 1.0 && p.couche.y >= 0 {
        avant = textureSampleLevel(pile_relief, carte, p.b, p.couche.y, max(log2(largeur / m.y), 0.0)).r * corps.a.x;
    }
    return mix(base, mix(avant, f, p.part), part);
}

// Plus petit écart qui ait un sens entre deux hauteurs, à cet endroit.
fn maille_ici(n: vec3f, largeur: f32) -> f32 {
    if corps.fines[1].z <= 0.0 || largeur >= maille() {
        return maille();
    }
    let p = placer(grille_relief, n, corps.fines[1]);
    if !p.presente {
        return maille();
    }
    let fine = 0.5 * PI / TUILE_GRANDE / p.echelle.x;
    return mix(maille(), fine, p.part * (1.0 - smoothstep(0.6, 1.0, largeur / maille())));
}

struct Contact {
    // Part du point d'image couverte.
    part: f32,
    s: f32,
};

// Avance tant que le relief est sous le rayon. Le pas suit la hauteur libre, la descente du rayon et une pente de 31°,
// rare à l'échelle d'une maille.
fn parcourir(r: Rayon) -> Contact {
    let dehors = 1.0 + corps.a.z;
    if r.b2 >= dehors * dehors {
        return Contact(0.0, 0.0);
    }
    let bord = sqrt(dehors * dehors - r.b2);
    var s = max(-bord, r.camera);
    var libre = 1e9;
    var avant = s;
    var ecart_avant = 1.0;
    let dedans = 1.0 + corps.a.y;
    let fond = select(bord, -sqrt(max(dedans * dedans - r.b2, 0.0)), r.b2 < dedans * dedans);
    for (var i = 0; i < 160; i++) {
        let p = r.q + r.d * s;
        let l = length(p);
        let largeur = point_a(r, s);
        let h = hauteur(p / l, largeur);
        let ecart = (r.b2 - 1.0 + s * s) / (l + 1.0) - h;
        if ecart <= 0.0 {
            // Sécante entre les deux derniers points.
            let t = clamp(ecart_avant / max(ecart_avant - ecart, 1e-12), 0.0, 1.0);
            return Contact(1.0, mix(avant, s, t));
        }
        libre = min(libre, ecart / max(largeur, 1e-9));
        if s >= fond {
            break;
        }
        avant = s;
        ecart_avant = ecart;
        s = min(s + max(ecart / (abs(s) / l + 0.6), largeur * 0.5), fond);
    }
    if fond < bord {
        return Contact(1.0, fond);
    }
    // Raté de moins d'un point : bord adouci.
    return Contact(clamp(1.0 - libre, 0.0, 1.0), 0.0);
}

// Part de la source laissée libre par le relief, d'après l'angle le plus serré au-dessus du sol.
fn ombre(p: vec3f, u: vec3f, taille: f32, largeur: f32, maille_locale: f32) -> f32 {
    let depart = max(largeur, maille_locale * 0.5);
    var s = depart;
    var angle = 1.0;
    for (var i = 0; i < 48; i++) {
        let q = p + u * s;
        let l = length(q);
        let au_dessus = l - 1.0;
        if au_dessus > corps.a.z {
            break;
        }
        let h = hauteur(q / l, largeur + 0.1 * s);
        let libre = au_dessus - h;
        angle = min(angle, libre / s);
        if angle < -taille {
            return 0.0;
        }
        s += max(libre * 0.8, max(depart, s * 0.06));
    }
    return smoothstep(-taille, taille, angle);
}

fn table_phase(g: f32) -> f32 {
    let x = clamp(g / PI, 0.0, 1.0) * 180.0;
    let i = min(u32(x), 179u);
    let a = phases[i / 4u][i % 4u];
    let b = phases[(i + 1u) / 4u][(i + 1u) % 4u];
    return mix(a, b, x - f32(i));
}

// Lumière de l'étoile après le corps écran : part directe, puis lueur rouge courbée par son air.
fn eclairee(p: vec3f) -> vec3f {
    let e = vers_ecran(p * corps.rayons.xyz);
    if e.x < 0.0 {
        return vec3f(1.0);
    }
    let direct = part_visible(corps.lumieres[0].direction.w, e.y, e.x);
    if corps.b.z <= 0.0 {
        return vec3f(direct);
    }
    let x = clamp(e.x / e.y / 1.5, 0.0, 1.0) * 63.0;
    let i = min(u32(x), 62u);
    return vec3f(direct) + mix(penombre[i].rgb, penombre[i + 1u].rgb, x - f32(i));
}

@fragment
fn dessiner(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    if r.camera > 0.0 && r.b2 > 1.0 {
        discard;
    }
    var c: Contact;
    if corps.b.x > 0.0 {
        c = parcourir(r);
    } else {
        let b = sqrt(r.b2);
        c = Contact(clamp(0.5 + (1.0 - b) / max(point_a(r, 0.0), 1e-9), 0.0, 1.0), -sqrt(max(1.0 - r.b2, 0.0)));
    }
    c.part *= corps.d0.w;
    if c.part <= 0.0 {
        discard;
    }
    let p = r.q + r.d * c.s;
    let n = normale(normalize(p));
    let e = empreinte(r, c.s, n);
    let largeur = sqrt(length(e.x) * length(e.y));
    let uv = place_equirect(n);
    let large = textureSampleGrad(couleur, carte, uv, variation_equirect(n, e.x), variation_equirect(n, e.y)).rgb;
    let detail = lire_fine(grille_couleur, pile_couleur, carte, n, e.x, e.y, corps.fines[0]);
    let albedo = mix(large, detail.rgb, detail.a) * corps.a.w;

    let fine = maille_ici(n, largeur);
    let pas = max(largeur, fine);
    let b = base_locale(n);
    let gx = (hauteur(normalize(n + b.est * pas), pas) - hauteur(normalize(n - b.est * pas), pas)) / (2.0 * pas);
    let gy = (hauteur(normalize(n + b.nord * pas), pas) - hauteur(normalize(n - b.nord * pas), pas)) / (2.0 * pas);
    let m = normalize(n - b.est * gx - b.nord * gy);

    let vue = -r.d;
    var total = vec3f(0.0);
    for (var j = 0; j < 2; j++) {
        let source = corps.lumieres[j];
        if source.eclairement.w <= 0.0 || (j == 1 && total.g > 4.0 * source.eclairement.g) {
            continue;
        }
        let u = source.direction.xyz;
        let mu0 = dot(m, u);
        if mu0 <= 0.0 || dot(n, u) < -0.2 {
            continue;
        }
        let mu = max(dot(m, vue), 0.02);
        let g = acos(clamp(dot(u, vue), -1.0, 1.0));
        // McEwen : Lommel-Seeliger près de l'opposition, vers Lambert aux grands angles.
        let d = g * 180.0 / PI;
        let part = clamp(1.0 + d * (-0.019 + d * (2.42e-4 - 1.46e-6 * d)), 0.0, 1.0);
        let loi = part * 2.0 * mu0 / (mu0 + mu) + (1.0 - part) * mu0;
        var lumiere = source.eclairement.rgb * (loi * table_phase(g) / PI);
        // Le clair de Terre est dix mille fois plus faible que le Soleil : ses ombres ne se voient que la nuit.
        if effet(OMBRES_RELIEF) && corps.b.x > 0.0 && dot(n, u) < 0.85 && (j == 0 || dot(n, corps.lumieres[0].direction.xyz) < 0.0) {
            lumiere *= ombre(p + n * (largeur * 0.5), u, source.direction.w, largeur, fine);
        }
        if j == 0 {
            lumiere *= eclairee(p);
        }
        total += albedo * lumiere;
    }
    return vec4f(exposer(total) * c.part, c.part);
}
