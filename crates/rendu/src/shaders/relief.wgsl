// Relief d'un astre : carte de base, tuiles fines par-dessus, pentes et ombres portées. Commun à la Lune et à la Terre.

// Les tuiles rangent des mètres entiers dans des nombres de −1 à 1.
const METRES = 32767.0;

fn maille() -> f32 {
    return 2.0 * PI / f32(textureDimensions(relief).x);
}

fn hauteur_de_base(n: vec3f, largeur: f32) -> f32 {
    return textureSampleLevel(relief, carte, place_equirect(n), max(log2(largeur / maille()), 0.0)).r * corps.a.x;
}

// Hauteur [rayons] vue avec cette finesse [rad]. La carte de base n'est lue que si une tuile ne la remplace pas toute.
fn hauteur(n: vec3f, largeur: f32) -> f32 {
    let part = corps.fines[2].z * (1.0 - smoothstep(0.6, 1.0, largeur / maille()));
    if part <= 0.0 {
        return hauteur_de_base(n, largeur);
    }
    let p = placer(grille_relief, n, corps.fines[2]);
    if !p.presente {
        return hauteur_de_base(n, largeur);
    }
    let m = 0.5 * PI / TUILE_GRANDE / p.echelle;
    let f = textureSampleLevel(pile_relief, carte, p.a, p.couche.x, max(log2(largeur / m.x), 0.0)).r * (METRES * corps.a.x);
    if part >= 1.0 && p.part >= 1.0 {
        return f;
    }
    let base = hauteur_de_base(n, largeur);
    var avant = base;
    if p.part < 1.0 && p.couche.y >= 0 {
        avant = textureSampleLevel(pile_relief, carte, p.b, p.couche.y, max(log2(largeur / m.y), 0.0)).r * (METRES * corps.a.x);
    }
    return mix(base, mix(avant, f, p.part), part);
}

// Plus petit écart qui ait un sens entre deux hauteurs, à cet endroit.
fn maille_ici(n: vec3f, largeur: f32) -> f32 {
    if corps.fines[2].z <= 0.0 || largeur >= maille() {
        return maille();
    }
    let p = placer(grille_relief, n, corps.fines[2]);
    if !p.presente {
        return maille();
    }
    let fine = 0.5 * PI / TUILE_GRANDE / p.echelle.x;
    return mix(maille(), fine, p.part * (1.0 - smoothstep(0.6, 1.0, largeur / maille())));
}

// Pente du sol vers l'est et vers le nord, mesurée sur ce pas [rad].
fn pente_mesuree(n: vec3f, b: Base, pas: f32) -> vec2f {
    let x = hauteur(normalize(n + b.est * pas), pas) - hauteur(normalize(n - b.est * pas), pas);
    let y = hauteur(normalize(n + b.nord * pas), pas) - hauteur(normalize(n - b.nord * pas), pas);
    return vec2f(x, y) / (2.0 * pas);
}

// Part de la source laissée libre par le relief, d'après l'angle le plus serré au-dessus du sol.
// `plafond` : rien ne dépasse cette hauteur [rayons].
fn ombre_relief(p: vec3f, u: vec3f, taille: f32, largeur: f32, maille_locale: f32, plafond: f32) -> f32 {
    let depart = max(largeur, maille_locale * 0.5);
    var s = depart;
    var angle = 1.0;
    for (var i = 0; i < 48; i++) {
        let q = p + u * s;
        let l = length(q);
        let au_dessus = l - 1.0;
        if au_dessus > plafond {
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
