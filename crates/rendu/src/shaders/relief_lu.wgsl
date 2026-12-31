// Pente, horizon vers le Soleil et part de ciel d'un lieu, lus ensemble dans sa tuile. Commun à la Lune et à la Terre.

// Des points plus larges que ceux des tuiles, ou un lieu qui n'en a pas : les cartes de base servent encore.
override BASE: bool = true;
// Une tuile prend peu à peu la place d'une autre.
override FONDUS: bool = true;

struct ReliefIci {
    // Pente vers l'est et vers le nord.
    pente: vec2f,
    // Hauteur du relief dans la direction du Soleil [rad]. Négative : à chercher.
    horizon: f32,
    // Part de ciel vue. Négative : à déduire de la pente.
    ciel: f32,
    // Plus petit écart qui ait un sens entre deux hauteurs [rad].
    maille: f32,
    // Hauteur [rayons], si on l'a demandée.
    hauteur: f32,
};
// Lecture adoucie (B-spline cubique, quatre lectures bilinéaires) : agrandie, l'ombre d'une crête garde un bord souple au lieu d'un
// escalier de cases.
fn lire_horizon_doux(uv: vec2f, couche: i32) -> vec2f {
    let c = vec2f(textureDimensions(horizons).xy);
    let x = uv * c - 0.5;
    let i = floor(x);
    let f = x - i;
    let g = 1.0 - f;
    let w0 = g * g * g / 6.0;
    let w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let w3 = f * f * f / 6.0;
    let bas = w0 + w1;
    let haut = 1.0 - bas;
    let a = (i - 0.5 + w1 / bas) / c;
    let b = (i + 1.5 + w3 / haut) / c;
    return (textureSampleLevel(horizons, carte, a, couche, 0.0).rg * bas.x + textureSampleLevel(horizons, carte, vec2f(b.x, a.y), couche, 0.0).rg * haut.x) * bas.y
        + (textureSampleLevel(horizons, carte, vec2f(a.x, b.y), couche, 0.0).rg * bas.x + textureSampleLevel(horizons, carte, b, couche, 0.0).rg * haut.x) * haut.y;
}
// Pente et horizon lus dans une même tuile, en une seule recherche de place.
fn lire_tuile_relief(p: PlaceTuile, uv: vec2f, couche: i32, echelle: f32, b: Base, largeur: f32) -> vec4f {
    let maille = 0.5 * PI / TUILE_GRANDE / echelle;
    let pas = max(largeur, maille);
    let niveau = max(log2(largeur / maille), 0.0);
    let x = glisser(p, b.est * pas) * echelle;
    let y = glisser(p, b.nord * pas) * echelle;
    let k = index_tuiles[2].couches[couche].z * corps.a.x / (2.0 * pas);
    let dx = textureSampleLevel(pile_relief, carte, uv + x, couche, niveau).r - textureSampleLevel(pile_relief, carte, uv - x, couche, niveau).r;
    let dy = textureSampleLevel(pile_relief, carte, uv + y, couche, niveau).r - textureSampleLevel(pile_relief, carte, uv - y, couche, niveau).r;
    var e = vec2f(0.0);
    if PROCHES && largeur < 0.7 * maille {
        e = lire_horizon_doux(uv, couche);
    } else {
        e = textureSampleLevel(horizons, carte, uv, couche, niveau).rg;
    }
    return vec4f(vec2f(dx, dy) * k, e.x * e.x * HORIZON_MAX, e.y);
}
// Une seule sortie, et la carte de base mesurée à un seul endroit : Direct3D traduisait mal la version à trois sorties, et le sol
// proche était noir.
// `hauteur` : la lire aussi. Le lieu de la tuile est déjà trouvé : la chercher à part coûtait 1,6 ms au sol sur Mac mini.
fn relief_ici(l: Lieu, n: vec3f, b: Base, largeur: f32, hauteur: bool) -> ReliefIci {
    var o = ReliefIci(vec2f(0.0), -1.0, -1.0, maille(), 0.0);
    var part = corps.fines[2].z * (1.0 - smoothstep(0.6, 1.0, largeur / maille()));
    if !BASE {
        part = 1.0;
    }
    if part > 0.0 {
        let p = placer(2u, l, n, largeur, corps.fines[2]);
        if p.presente {
            var f = lire_tuile_relief(p, p.a, p.couche.x, p.echelle.x, b, largeur);
            var h = 0.0;
            if hauteur {
                h = hauteur_de_tuile(p.a, p.couche.x, p.echelle.x, largeur);
            }
            if FONDUS && p.part < 1.0 && p.couche.y >= 0 {
                f = mix(lire_tuile_relief(p, p.b, p.couche.y, p.echelle.y, b, largeur), f, p.part);
                if hauteur {
                    h = mix(hauteur_de_tuile(p.b, p.couche.y, p.echelle.y, largeur), h, p.part);
                }
            }
            o = ReliefIci(f.xy, f.z, f.w, 0.5 * PI / TUILE_GRANDE / p.echelle.x, h);
        } else {
            part = 0.0;
        }
    }
    if BASE && part < 1.0 {
        o.pente = mix(pente_de_base(n, b, max(largeur, maille())), o.pente, part);
        if hauteur {
            o.hauteur = mix(hauteur_de_base(n, largeur), o.hauteur, part);
        }
    }
    return o;
}
