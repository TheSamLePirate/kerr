// Relief d'un astre : carte de base, tuiles fines par-dessus, pentes et ombres portées. Commun à la Lune et à la Terre.

// Plus haut horizon gardé dans une tuile [rad], le pied d’une falaise sous un Soleil d’été. Sa racine y est rangée : moins de deux
// dixièmes de degré près de l’horizon, sous le rayon du Soleil.
const HORIZON_MAX = 1.5;

fn direction_de_face(face: u32, s: f32, t: f32) -> vec3f {
    switch face {
        case 0u: { return normalize(vec3f(1.0, -t, -s)); }
        case 1u: { return normalize(vec3f(-1.0, -t, s)); }
        case 2u: { return normalize(vec3f(s, 1.0, t)); }
        case 3u: { return normalize(vec3f(s, -1.0, -t)); }
        case 4u: { return normalize(vec3f(s, -t, 1.0)); }
        default: { return normalize(vec3f(-s, -t, -1.0)); }
    }
}

fn maille() -> f32 {
    return 2.0 * PI / f32(textureDimensions(relief).x);
}

fn hauteur_de_base(n: vec3f, largeur: f32) -> f32 {
    return textureSampleLevel(relief, carte, place_equirect(n), max(log2(largeur / maille()), 0.0)).r * corps.a.x;
}

// Une couche de tuile, en rayons.
fn hauteur_de_tuile(uv: vec2f, couche: i32, echelle: f32, largeur: f32) -> f32 {
    let maille = 0.5 * PI / TUILE_GRANDE / echelle;
    let k = index_tuiles[2].couches[couche];
    let rapport = largeur / maille;
    var v = 0.0;
    if rapport > 0.25 {
        v = textureSampleLevel(pile_relief, carte, uv, couche, max(log2(rapport), 0.0)).r;
    }
    if rapport < 0.5 {
        v = mix(hauteur_lisse(uv, couche), v, smoothstep(0.25, 0.5, rapport));
    }
    return (k.y + k.z * v) * corps.a.x;
}
// De tout près. La carte graphique n'a que 256 crans entre deux points d'une image : sur un relevé à 167 mètres, le sol monterait
// par marches de 65 centimètres. Neuf points et une courbe à pente continue, comme `Altitudes::exacte` au processeur.
fn hauteur_lisse(uv: vec2f, couche: i32) -> f32 {
    let q = uv * TUILE_GRANDE;
    let c = floor(q);
    let u = q - c;
    let g = 0.5 * (1.0 - u) * (1.0 - u);
    let m = 0.75 - (u - 0.5) * (u - 0.5);
    let d = 0.5 * u * u;
    var o = 0.0;
    for (var j = -1; j < 2; j++) {
        let l = vec2i(c) + vec2i(0, j);
        let bord = vec2i(i32(TUILE_GRANDE) - 1);
        let ligne = vec3f(
            textureLoad(pile_relief, clamp(l - vec2i(1, 0), vec2i(0), bord), couche, 0).r,
            textureLoad(pile_relief, clamp(l, vec2i(0), bord), couche, 0).r,
            textureLoad(pile_relief, clamp(l + vec2i(1, 0), vec2i(0), bord), couche, 0).r,
        );
        o += dot(ligne, vec3f(g.x, m.x, d.x)) * select(select(m.y, d.y, j > 0), g.y, j < 0);
    }
    return o;
}
// Hauteur [rayons] vue avec cette finesse [rad]. La carte de base n'est lue que si une tuile ne la remplace pas toute.
fn hauteur_au(l: Lieu, n: vec3f, largeur: f32) -> f32 {
    let part = corps.fines[2].z * (1.0 - smoothstep(0.6, 1.0, largeur / maille()));
    if part <= 0.0 {
        return hauteur_de_base(n, largeur);
    }
    let p = placer(2u, l, n, largeur, corps.fines[2]);
    if !p.presente {
        return hauteur_de_base(n, largeur);
    }
    let f = hauteur_de_tuile(p.a, p.couche.x, p.echelle.x, largeur);
    if part >= 1.0 && p.part >= 1.0 {
        return f;
    }
    let base = hauteur_de_base(n, largeur);
    var avant = base;
    if p.part < 1.0 && p.couche.y >= 0 {
        avant = hauteur_de_tuile(p.b, p.couche.y, p.echelle.y, largeur);
    }
    return mix(base, mix(avant, f, p.part), part);
}
fn hauteur(n: vec3f, largeur: f32) -> f32 {
    return hauteur_au(lieu_de(n), n, largeur);
}

// Plus petit écart qui ait un sens entre deux hauteurs, à cet endroit.
fn maille_ici(n: vec3f, largeur: f32) -> f32 {
    if corps.fines[2].z <= 0.0 || largeur >= maille() {
        return maille();
    }
    let p = placer(2u, lieu_de(n), n, largeur, corps.fines[2]);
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

// La même sur la carte de base seule : à sa finesse ou plus large, aucune tuile n'y ajoute rien.
fn pente_de_base(n: vec3f, b: Base, pas: f32) -> vec2f {
    let x = hauteur_de_base(normalize(n + b.est * pas), pas) - hauteur_de_base(normalize(n - b.est * pas), pas);
    let y = hauteur_de_base(normalize(n + b.nord * pas), pas) - hauteur_de_base(normalize(n - b.nord * pas), pas);
    return vec2f(x, y) / (2.0 * pas);
}

// Hauteur [rayons] au-delà de laquelle le rayon n'a plus rien à rencontrer. `bornes` : plus bas et plus haut sol du corps.
// Au Soleil bas, un point de mer n'a pas à chercher l'Everest : seul compte ce qui se dresse assez près pour le gêner.
fn plafond_local(p: vec3f, u: vec3f, bornes: vec2f) -> f32 {
    let n = normalize(p);
    let dernier = i32(textureNumLevels(sommets)) - 1;
    var plafond = mix(bornes.x, bornes.y, textureSampleLevel(sommets, net, n, f32(dernier)).r);
    for (var i = dernier - 1; i >= 0; i--) {
        // Une case couvre ses voisines : autour d'un point, sa largeur est sûre, mesurée au coin d'une face.
        let sur = 0.66 / f32(textureDimensions(sommets, i).x);
        if length(p + u * sur) - 1.0 < plafond {
            break;
        }
        // Plus loin que cette case, le rayon passe au-dessus de tout.
        plafond = mix(bornes.x, bornes.y, textureSampleLevel(sommets, net, n, f32(i)).r);
    }
    return plafond;
}

// Part de la source laissée libre par le relief, d'après l'angle le plus serré au-dessus du sol.
fn ombre_relief(p: vec3f, u: vec3f, taille: f32, largeur: f32, maille_locale: f32, bornes: vec2f) -> f32 {
    let plafond = plafond_local(p, u, bornes);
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
