// Sol de la Terre : couleur, eau, relief et ombres, éclairé par le Soleil, le ciel et les villes. Lu avec `terre.wgsl`.

// Le plus haut sommet de la Terre, en mètres.
const EVEREST = 8900.0;

// Matière sous la mesure : grain, mottes, éboulis. Inventée, et tenue à sa place : le même caillou au même endroit au retour.
// Elle ne commence que sous la finesse de la photo, qui garde seule tout ce qu'elle montre.
struct Matiere {
    // Ce qui s'ajoute à la pente, dans les axes du corps.
    pente: vec3f,
    // Facteur de la couleur, autour d'un.
    clarte: f32,
};
fn matiere_du_sol(l: Lieu, hauteur: f32, point: f32, mesure: f32) -> Matiere {
    var o = Matiere(vec3f(0.0), 1.0);
    let f = axes_de_face(l.face);
    // Une unité de lieu [m]. Un nombre entier de périodes par huit unités : le compte entier de la caméra peut sauter.
    let unite = 0.5 * PI * corps.rayons.x / LIEUX;
    let place = (vec2f(l.base & vec2i(7)) + l.reste);
    // Le même compte, huit fois plus loin : de quoi changer lentement, et repasser juste là où le compte entier saute.
    let loin = 0.125 * (vec2f(l.base & vec2i(63)) + l.reste);
    var tours = 0.125;
    for (var i = 0; i < 5; i++) {
        let periode = unite / tours;
        // Formes du quart au trente-deuxième d'une période : plus larges que la mesure, elles y sont déjà ; plus fines qu'un point,
        // elles ne se voient pas.
        let neuf = smoothstep(0.02, 0.30, mesure / periode);
        let niveau = log2(point / periode * 64.0) + 0.5;
        if neuf > 0.0 && niveau < 4.0 {
            let e = exp2(max(niveau, 0.0)) / 64.0;
            // Sur un sol plat, la même tranche de bruit revenait à chaque période : un damier, de loin. Elle glisse d'une période à l'autre, et
            // huit de suite sont différentes.
            let a = loin * tours;
            let onde = fract(vec2f(a.x + 2.0 * a.y, 2.0 * a.x - a.y + 0.3));
            let bosse = onde * (1.0 - onde);
            let tranche = 10.0 * dot(bosse, bosse);
            let p = vec3f(place * tours, hauteur / periode + tranche) + f32(i) * vec3f(0.37, 0.61, 0.17);
            let n = max(niveau, 0.0);
            // Le bruit, et ce dont il change au point suivant dans chaque sens : quatre lectures en une.
            let lu = textureSampleLevel(bruit_du_sol, repete, p, n);
            let h = lu.x;
            let d = lu.yzw;
            let part = neuf * (1.0 - smoothstep(2.5, 4.0, niveau));
            let g = d / e * (0.022 * part);
            o.pente += f.s * g.x + f.t * g.y + normalize(f.m) * g.z;
            o.clarte += 0.22 * h * part;
        }
        tours *= 8.0;
    }
    return o;
}

// Part de la lumière restée droite sous un nuage, d'après toute celle qui le traverse (`lumiere_sous`) : exp(-tau), à deux centièmes
// près. Le reste arrive de partout.
fn droite(ombre: f32) -> f32 {
    let x = clamp((ombre - 0.68) / 0.32, 0.0, 1.0);
    return x * x;
}

// `s` : abscisse du sol, `t` : sa distance à la caméra. `ombre` : ombre des nuages
// pour l'astre qui éclaire ce lieu.
fn sol(p: vec3f, n: vec3f, r: Rayon, s: f32, t: f32, ombre: f32) -> vec3f {
    let e = empreinte(r, s, n);
    let q = prises(n, e);
    let lieu = lieu_vu(r.d * t * corps.rayons.xyz, n);
    POINT_LU = 0.0;
    let fine = lire_fine(0u, pile_jour, carte, lieu, n, e.x, e.y, corps.fines[0]);
    // Ce que la photo couvre en un point [m].
    let mesure = select(0.5 * PI / f32(textureDimensions(jour).x), POINT_LU, POINT_LU > 0.0) * corps.rayons.x;
    var couleur = fine.rgb;
    if BASE && fine.a < 1.0 {
        couleur = mix(lire_cube(jour, n, q).rgb, fine.rgb, fine.a);
    }
    let largeur = sqrt(length(e.x) * length(e.y));
    let large = lire_large(1u, pile_eau, carte, lieu, max(length(e.x), length(e.y)), corps.fines[1]);
    var mer = large.x;
    if large.y < 1.0 {
        let rivage = lire_fine(1u, pile_eau, carte, lieu, n, e.x, e.y, corps.fines[1]);
        mer = rivage.r;
        if BASE && rivage.a < 1.0 {
            mer = mix(lire_cube(eau, n, q).r, rivage.r, rivage.a);
        }
    }
    var bosse = n;
    var ici = ReliefIci(vec2f(0.0), -1.0, -1.0, 1.0, 0.0);
    // De si près que la photo s'étale : un grain inventé prend la suite.
    let grenu = PROCHES && effet(DETAIL_SOL) && effet(RELIEF) && largeur * corps.rayons.x < 0.7 * mesure && mer < 0.5;
    if effet(RELIEF) {
        let b = base_locale(n);
        ici = relief_ici(lieu, n, b, largeur, grenu);
        let pente = ici.pente * (1.0 - mer);
        bosse = normalize(n - b.est * pente.x - b.nord * pente.y);
    }
    if grenu {
        let g = matiere_du_sol(lieu, ici.hauteur / corps.a.x, largeur * corps.rayons.x, mesure);
        // La neige est lisse. Un versant raide montre sa roche.
        let neige = smoothstep(0.30, 0.55, min(couleur.r, min(couleur.g, couleur.b)));
        let raide = smoothstep(0.95, 0.75, dot(bosse, n));
        let force = (1.0 - mer) * mix(1.5 + 2.0 * raide, 0.25, neige);
        let pente = g.pente - bosse * dot(g.pente, bosse);
        bosse = normalize(bosse - pente * force);
        couleur *= clamp(mix(1.0, g.clarte, min(force, 1.0)), 0.4, 1.6);
    }
    let vue = -r.d;
    var total = vec3f(0.0);
    // Un sommet reçoit une lumière moins filtrée que la mer.
    let rayon_ici = max(length(p), 1.0);
    let hauteur_soleil = dot(n, corps.lumieres[0].direction.xyz);
    let j_utiles = sources(hauteur_soleil, hauteur_soleil);
    for (var j = j_utiles.x; j <= j_utiles.y; j++) {
        let l = corps.lumieres[j];
        if l.eclairement.w <= 0.0 {
            continue;
        }
        let u = l.direction.xyz;
        let mu = dot(n, u);
        if mu < -0.12 {
            continue;
        }
        let cache = select(1.0, eclipse(p), j == 0);
        let franche = l.eclairement.rgb * vers_source(rayon_ici, mu, l.direction.w) * cache;
        let direct = franche * droite(ombre);
        let diffus = l.eclairement.rgb * eclairement_ciel(rayon_ici, mu) * (mix(0.22, 1.0, ombre) * cache)
            + franche * ((ombre - droite(ombre)) * max(mu, 0.0));
        var frappe = max(dot(bosse, u), 0.0) * smoothstep(-0.01, 0.02, mu);
        // Au-delà de deux kilomètres par point, une vallée dans l'ombre ne se voit plus.
        if j == 0 && frappe > 0.0 && largeur < 3.0e-4 && effet(OMBRES_RELIEF) && effet(RELIEF) {
            if ici.horizon >= 0.0 {
                frappe *= smoothstep(-l.direction.w, l.direction.w, asin(clamp(mu, -1.0, 1.0)) - ici.horizon);
            } else if SANS_TUILE && mu < 0.6 {
                // Sans tuile, le trajet entier : au Soleil haut, il ne trouverait presque rien.
                let h = hauteur_au(lieu, n, largeur);
                frappe *= ombre_relief(n * (1.0 + h + 0.3 * largeur), u, l.direction.w, largeur, ici.maille, vec2f(0.0, EVEREST * corps.a.x));
            }
        }
        // Un versant ou un fond de vallée voit moins de ciel. Le sol d'en face, de même couleur, lui renvoie le reste.
        let ouvert = select(0.5 + 0.5 * dot(bosse, n), ici.ciel, ici.ciel >= 0.0);
        let renvoi = couleur * ((1.0 - ouvert) * (direct * max(mu, 0.0) + diffus));
        total += couleur / PI * (direct * frappe + diffus * ouvert + renvoi);
        if mer > 0.0 && effet(REFLETS) {
            // Reflet sur les pentes de vagues de Cox et Munk, Fresnel de l'eau.
            let m = normalize(vue + u);
            let cn = max(dot(n, m), 1e-3);
            let tan2 = (1.0 - cn * cn) / (cn * cn);
            let pentes = exp(-tan2 / corps.a.w) / (PI * corps.a.w);
            let f = 0.02 + 0.98 * pow(1.0 - max(dot(vue, m), 0.0), 5.0);
            let muv = max(dot(n, vue), 0.05);
            let eclat = f * pentes / (4.0 * cn * cn * cn * cn * muv);
            let fv = 0.02 + 0.98 * pow(1.0 - muv, 5.0);
            total += mer * (direct * smoothstep(0.0, 0.02, mu) * eclat + diffus / PI * fv);
        }
    }
    let soir = 1.0 - smoothstep(-0.10, 0.05, hauteur_soleil);
    if !effet(VILLES) || soir <= 0.0 {
        return total;
    }
    // Sodium en périphérie, diodes plus blanches dans les centres denses. Éteintes le jour.
    let code = lire_cube(nuit, n, q).r;
    let villes = select(pow((code + 0.055) / 1.055, 2.4), code / 12.92, code <= 0.04045);
    total += mix(vec3f(1.55, 0.88, 0.32), vec3f(1.2, 0.97, 0.72), sqrt(villes)) * (villes * soir * corps.a.z);
    return total;
}
