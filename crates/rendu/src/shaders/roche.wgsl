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

@group(1) @binding(6) var<storage, read> index_tuiles: array<Index, 3>;
@group(1) @binding(7) var pile_couleur: texture_2d_array<f32>;
@group(1) @binding(8) var pile_relief: texture_2d_array<f32>;
@group(1) @binding(9) var bruit: texture_3d<f32>;
@group(1) @binding(10) var repete: sampler;
// Plus haut sol par région, voisines comprises.
@group(1) @binding(11) var sommets: texture_cube<f32>;
@group(1) @binding(12) var net: sampler;
// Horizon vers le Soleil, dans les mêmes couches que `pile_relief`. `horizon.wgsl`.
@group(1) @binding(13) var horizons: texture_2d_array<f32>;
@group(1) @binding(14) var pentes: texture_2d_array<f32>;
const PROCHES = true;

struct Contact {
    // Part du point d'image couverte.
    part: f32,
    s: f32,
    // Distance à la caméra, avec toute sa précision.
    t: f32,
};

// Avance tant que le relief est sous le rayon. Le pas suit la hauteur libre, la descente du rayon et une pente de 31°,
// rare à l'échelle d'une maille.
fn parcourir(r: Rayon) -> Contact {
    let dehors = 1.0 + corps.a.z;
    if r.b2 >= dehors * dehors {
        return Contact(0.0, 0.0, 0.0);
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
            let ici = mix(avant, s, t);
            return Contact(1.0, ici, ici - r.camera);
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
        return Contact(1.0, fond, fond - r.camera);
    }
    // Raté de moins d'un point : bord adouci.
    return Contact(clamp(1.0 - libre, 0.0, 1.0), 0.0, -r.camera);
}

// Sol en triangles : la plus proche des surfaces vues par ce point d'image. Les prises qui tombent dans une fente prennent la sphère.
fn lire_maillage(r: Rayon, place: vec2f) -> Contact {
    var proche = 1e9;
    var t: vec4f;
    for (var k = 0; k < 4; k++) {
        t[k] = textureLoad(sol_vu, vec2i(place), k).r;
        proche = min(proche, select(1e9, t[k], t[k] > 0.0));
    }
    let dedans = 1.0 + corps.a.y;
    if proche > 1e8 {
        return Contact(0.0, 0.0, 0.0);
    }
    let vus = select(vec4f(0.0), vec4f(1.0), t > vec4f(0.0));
    let siens = vus * select(vec4f(0.0), vec4f(1.0), t < vec4f(1.03 * proche));
    let plein = r.camera < 0.0 && r.b2 < dedans * dedans;
    let loin = dot(t, siens) / dot(siens, vec4f(1.0));
    return Contact(select(0.25 * dot(vus, vec4f(1.0)), 1.0, plein), r.camera + loin, loin);
}

fn table_phase(g: f32) -> f32 {
    let x = clamp(g / PI, 0.0, 1.0) * 180.0;
    let i = min(u32(x), 179u);
    let a = phases[i / 4u][i % 4u];
    let b = phases[(i + 1u) / 4u][(i + 1u) % 4u];
    return mix(a, b, x - f32(i));
}

// Tout sol lunaire renvoie plus de rouge que de vert, et plus de vert que de bleu. Dans les pentes à l'ombre, la carte dit parfois le
// contraire : un versant turquoise.
fn teinte_possible(c: vec3f) -> vec3f {
    return vec3f(clamp(c.r, c.g, 1.25 * c.g), c.g, clamp(c.b, 0.75 * c.g, c.g));
}

// Éclat d'un sol poudreux. McEwen : Lommel-Seeliger près de l'opposition, vers Lambert aux grands angles.
fn renvoi_du_sol(mu0: f32, mu: f32, g: f32) -> f32 {
    let d = g * 180.0 / PI;
    let part = clamp(1.0 + d * (-0.019 + d * (2.42e-4 - 1.46e-6 * d)), 0.0, 1.0);
    return (part * 2.0 * mu0 / (mu0 + mu) + (1.0 - part) * mu0) * table_phase(g);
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

// Le sol que montre ce point : en triangles de près, parcouru à distance, une sphère de très loin.
fn surface_vue(r: Rayon, place: vec2f) -> Contact {
    if corps.aplati.w > 0.0 {
        return lire_maillage(r, place);
    }
    if corps.b.x > 0.0 {
        return parcourir(r);
    }
    let s = -sqrt(max(1.0 - r.b2, 0.0));
    return Contact(clamp(0.5 + (1.0 - sqrt(r.b2)) / max(point_a(r, 0.0), 1e-9), 0.0, 1.0), s, s - r.camera);
}

@fragment
fn dessiner(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let r = rayon(place.xy);
    if r.camera > 0.0 && r.b2 > 1.0 {
        discard;
    }
    var c = surface_vue(r, place.xy);
    c.part *= corps.d0.w;
    if c.part <= 0.0 {
        discard;
    }
    return vec4f(exposer(eclairer(r, c)) * c.part, c.part);
}

// Luminance du sol en ce point [cd/m²].
fn eclairer(r: Rayon, c: Contact) -> vec3f {
    let maille = corps.aplati.w > 0.0;
    let p = r.q + r.d * c.s;
    let n = normale(normalize(p));
    // Comptée depuis la caméra : tout près, passer par le centre de l'astre perdrait dix centimètres.
    var depuis = r;
    depuis.camera = 0.0;
    let e = empreinte(depuis, c.t, n);
    let largeur = sqrt(length(e.x) * length(e.y));
    var lieu = lieu_de(n);
    if maille {
        lieu = lieu_vu(r.d * c.t * corps.rayons.xyz, n);
    }
    let uv = place_equirect(n);
    let large = textureSampleGrad(couleur, carte, uv, variation_equirect(n, e.x), variation_equirect(n, e.y)).rgb;
    let detail = lire_fine(0u, pile_couleur, carte, lieu, n, e.x, e.y, corps.fines[0]);
    var albedo = teinte_possible(mix(large, detail.rgb, detail.a)) * corps.a.w;

    let b = base_locale(n);
    let ici = relief_ici(lieu, n, b, largeur, false);
    var pente = ici.pente;
    var ajoute = Sol(vec3f(0.0), 0.0, 1.0, -9.0, 0.0);
    if effet(DETAIL_LUNE) {
        // La pente des relevés se mesure à leur finesse, celle du reste se calcule.
        let u = corps.lumieres[0].direction.xyz;
        let a_plat = normalize(u - n * dot(n, u) + b.est * 1e-6);
        // Rasant, un point d'image couvre une longue bande : le détail s'y efface plus tôt.
        let bande = sqrt(largeur * max(length(e.x), length(e.y)));
        ajoute = regolithe(lieu, n, bande, a_plat, dot(pente, vec2f(dot(a_plat, b.est), dot(a_plat, b.nord))), dot(n, u) / max(length(u - n * dot(n, u)), 0.05));
        pente += vec2f(dot(ajoute.pente, b.est), dot(ajoute.pente, b.nord));
        albedo *= ajoute.clarte;
    }
    let m = normalize(n - b.est * pente.x - b.nord * pente.y);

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
        var lumiere = source.eclairement.rgb * (renvoi_du_sol(mu0, mu, g) / PI);
        // Le clair de Terre est dix mille fois plus faible que le Soleil : ses ombres ne se voient que la nuit.
        if effet(OMBRES_RELIEF) && corps.b.x > 0.0 && dot(n, u) < 0.85 && (j == 0 || dot(n, corps.lumieres[0].direction.xyz) < 0.0) {
            if j == 0 && ici.horizon >= 0.0 {
                lumiere *= smoothstep(-source.direction.w, source.direction.w, asin(clamp(dot(n, u), -1.0, 1.0)) - ici.horizon);
            } else {
                // Le sol relevé seul : les ombres du reste se cherchent à part.
                let pied = n * (1.0 + hauteur_au(lieu, n, largeur) + 0.3 * largeur);
                lumiere *= ombre_relief(pied, u, source.direction.w, largeur, ici.maille, corps.a.yz);
            }
            if j == 0 && lumiere.g > 0.0 && effet(DETAIL_LUNE) {
                // Le Soleil a une largeur, et un point d'image aussi : l'ombre a un bord doux.
                let libre = dot(n, u) - ajoute.horizon * sqrt(max(1.0 - dot(n, u) * dot(n, u), 0.0));
                lumiere *= smoothstep(-0.005 - min(ajoute.flou, 0.3), 0.005 + min(ajoute.flou, 0.3), libre);
            }
        }
        var recue = vec3f(1.0);
        if j == 0 {
            recue = eclairee(p);
            lumiere *= recue;
        }
        total += albedo * lumiere;
        if maille && j == 0 {
            // Le sol éclairé d'en face et d'alentour : un sur dix de ce qu'il reçoit, d'autant plus que l'on voit moins de ciel.
            let ciel = min(select(1.0, ici.ciel, ici.ciel >= 0.0), 0.5 + 0.5 * dot(m, n));
            let alentour = source.eclairement.rgb * recue * (max(dot(n, u), 0.0) * albedo / PI);
            total += albedo * alentour * (1.0 - ciel + 0.03);
        }
    }
    return total;
}
