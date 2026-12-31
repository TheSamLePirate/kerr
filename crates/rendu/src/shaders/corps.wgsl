// Géométrie d'un corps. L'espace « unité » étire l'ellipsoïde en sphère de rayon 1. Les produits o × d sont calculés en
// double précision au point de référence de l'image : le bord reste net même à la loupe, très loin du corps.

struct Lumiere {
    // Direction depuis le centre du corps, dans ses axes. w : rayon apparent [rad].
    direction: vec4f,
    // Éclairement [lux] à la distance du corps.
    eclairement: vec4f,
};

struct Corps {
    // d0.w : part du disque, le reste de l'éclat étant un point posé avec les étoiles.
    // Rayon du point de référence, puis sa variation par point vers la droite et vers le bas. Espace unité.
    d0: vec4f,
    dx: vec4f,
    dy: vec4f,
    // Mêmes variations de o × d.
    n0: vec4f,
    nx: vec4f,
    ny: vec4f,
    // Caméra en espace unité. w : point de référence, abscisse.
    o: vec4f,
    // Demi-axes [m]. w : point de référence, ordonnée.
    rayons: vec4f,
    lumieres: array<Lumiere, 2>,
    // Corps qui peut cacher l'étoile : centre [m] dans les axes du corps, w rayon [m]. Rayon nul : aucun.
    ecran: vec4f,
    // Réglages propres à l'apparence.
    a: vec4f,
    b: vec4f,
    // Réglages de lecture des archives de tuiles, voir `tuiles.wgsl` : couleur, eau, relief.
    fines: array<vec4f, 3>,
    // Lieu sous la caméra sur chaque face : compte de tuiles du niveau 16, puis reste. w négatif : face trop loin.
    lieux: array<vec4f, 6>,
    // Verticale sous la caméra. w : passage des mètres à cette direction.
    sous_camera: vec4f,
    // Écrasement de la verticale, sa variation avec la hauteur, inverse du diamètre [1/m]. w : zéro si le sol en triangles de cette image n'est
    // pas le sien, deux s'il porte aussi le détail inventé.
    aplati: vec4f,
};

@group(1) @binding(0) var<uniform> corps: Corps;

struct Rayon {
    // Direction unitaire en espace unité.
    d: vec3f,
    // Point du rayon le plus proche du centre, et le carré de sa distance.
    q: vec3f,
    b2: f32,
    // Abscisse de la caméra le long du rayon, comptée depuis q. Négative si le corps est devant.
    camera: f32,
    // Longueur parcourue par unité du paramètre d'origine.
    norme: f32,
    // Variation de la direction par point.
    ddx: vec3f,
    ddy: vec3f,
};

fn rayon(place: vec2f) -> Rayon {
    let e = place - vec2f(corps.o.w, corps.rayons.w);
    let d = corps.d0.xyz + corps.dx.xyz * e.x + corps.dy.xyz * e.y;
    let n = corps.n0.xyz + corps.nx.xyz * e.x + corps.ny.xyz * e.y;
    let dd = dot(d, d);
    var r: Rayon;
    r.norme = sqrt(dd);
    r.d = d / r.norme;
    r.q = cross(d, n) / dd;
    r.b2 = dot(n, n) / dd;
    r.camera = dot(corps.o.xyz, r.d);
    r.ddx = corps.dx.xyz / r.norme;
    r.ddy = corps.dy.xyz / r.norme;
    return r;
}

// Taille d'un point de l'image à l'abscisse s, en espace unité.
fn point_a(r: Rayon, s: f32) -> f32 {
    return max(s - r.camera, 0.0) * length(r.ddx);
}

// Déplacements sur la surface de normale n pour un point de l'image.
struct Empreinte {
    x: vec3f,
    y: vec3f,
};
fn empreinte(r: Rayon, s: f32, n: vec3f) -> Empreinte {
    let t = s - r.camera;
    // Rasant, l'empreinte s'allonge sans fin : on la borne, le filtrage anisotrope aussi.
    let c = min(dot(r.d, n), -0.02);
    return Empreinte(t * (r.ddx - r.d * (dot(r.ddx, n) / c)), t * (r.ddy - r.d * (dot(r.ddy, n) / c)));
}

// Normale géodésique dans les axes du corps, pour un point de l'espace unité.
fn normale(p: vec3f) -> vec3f {
    return normalize(p / corps.rayons.xyz);
}

// La même pour un point au-dessus de l'ellipsoïde : sa verticale ne passe pas par le même lieu qu'au niveau de la mer.
fn normale_haute(p: vec3f) -> vec3f {
    let n = normale(p);
    let w = length(n * corps.rayons.xyz);
    let h = (length(p) - 1.0) * corps.rayons.x;
    return normalize(p * corps.rayons.xyz / (corps.rayons.xyz * corps.rayons.xyz + h * w));
}

// Part visible d'une étoile de rayon apparent rs derrière un disque de rayon ra, centres séparés de s [rad].
fn part_visible(rs: f32, ra: f32, s: f32) -> f32 {
    if s >= rs + ra {
        return 1.0;
    }
    if s <= abs(ra - rs) {
        return select(1.0 - (ra * ra) / (rs * rs), 0.0, ra >= rs);
    }
    // Aire de l'intersection de deux disques, en unités du rayon de l'étoile.
    let r = ra / rs;
    let d = s / rs;
    let c1 = clamp((d * d + 1.0 - r * r) / (2.0 * d), -1.0, 1.0);
    let c2 = clamp((d * d + r * r - 1.0) / (2.0 * d * r), -1.0, 1.0);
    let t = max((-d + 1.0 + r) * (d + 1.0 - r) * (d - 1.0 + r) * (d + 1.0 + r), 0.0);
    let aire = acos(c1) + r * r * acos(c2) - 0.5 * sqrt(t);
    return clamp(1.0 - aire / PI, 0.0, 1.0);
}

// Séparation angulaire et rayon apparent du corps écran, vu d'un point [m, axes du corps]. x négatif : aucun écran.
fn vers_ecran(p: vec3f) -> vec2f {
    if corps.ecran.w <= 0.0 {
        return vec2f(-1.0, 0.0);
    }
    let v = corps.ecran.xyz - p;
    let l = length(v);
    let u = v / l;
    // L'étoile n'est pas à l'infini : d'un bord de la Terre à l'autre, le Soleil bouge de 17 secondes d'arc, et l'ombre
    // de la Lune de 90 km. corps.b.w : inverse de sa distance [1/m].
    let c = corps.lumieres[0].direction.xyz;
    let etoile = normalize(c - (p - c * dot(p, c)) * corps.b.w);
    if dot(u, etoile) <= 0.0 {
        return vec2f(-1.0, 0.0);
    }
    return vec2f(asin(min(length(cross(u, etoile)), 1.0)), asin(min(corps.ecran.w / l, 1.0)));
}
