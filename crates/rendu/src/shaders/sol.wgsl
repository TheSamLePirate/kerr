// Sol de la Terre : couleur, eau, relief et ombres, éclairé par le Soleil, le ciel et les villes. Lu avec `terre.wgsl`.

// Le plus haut sommet de la Terre, en mètres.
const EVEREST = 8900.0;

struct ReliefIci {
    // Pente vers l'est et vers le nord.
    pente: vec2f,
    // Hauteur du relief dans la direction du Soleil [rad]. Négative : à chercher.
    horizon: f32,
    // Part de ciel vue. Négative : à déduire de la pente.
    ciel: f32,
    // Plus petit écart qui ait un sens entre deux hauteurs [rad].
    maille: f32,
};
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
    let e = textureSampleLevel(horizons, carte, uv, couche, niveau).rg;
    return vec4f(vec2f(dx, dy) * k, e.x * e.x * HORIZON_MAX, e.y);
}
fn relief_ici(l: Lieu, n: vec3f, b: Base, largeur: f32) -> ReliefIci {
    let part = corps.fines[2].z * (1.0 - smoothstep(0.6, 1.0, largeur / maille()));
    if part > 0.0 {
        let p = placer(2u, l, n, largeur, corps.fines[2]);
        if p.presente {
            var f = lire_tuile_relief(p, p.a, p.couche.x, p.echelle.x, b, largeur);
            if p.part < 1.0 && p.couche.y >= 0 {
                f = mix(lire_tuile_relief(p, p.b, p.couche.y, p.echelle.y, b, largeur), f, p.part);
            }
            if part < 1.0 {
                f = vec4f(mix(pente_mesuree(n, b, max(largeur, maille())), f.xy, part), f.zw);
            }
            return ReliefIci(f.xy, f.z, f.w, 0.5 * PI / TUILE_GRANDE / p.echelle.x);
        }
    }
    return ReliefIci(pente_mesuree(n, b, max(largeur, maille())), -1.0, -1.0, maille());
}

// `s` : abscisse du sol, `t` : sa distance à la caméra. `ombre_lue` : ombre des nuages
// déjà calculée, pour l'astre qui éclaire ce lieu. Négative : à calculer ici.
fn sol(p: vec3f, n: vec3f, r: Rayon, s: f32, t: f32, ombre_lue: f32) -> vec3f {
    let e = empreinte(r, s, n);
    let q = prises(n, e);
    let lieu = lieu_vu(r.d * t * corps.rayons.xyz, n);
    let fine = lire_fine(0u, pile_jour, carte, lieu, n, e.x, e.y, corps.fines[0]);
    var couleur = fine.rgb;
    if fine.a < 1.0 {
        couleur = mix(lire_cube(jour, n, q).rgb, fine.rgb, fine.a);
    }
    let rivage = lire_fine(1u, pile_eau, carte, lieu, n, e.x, e.y, corps.fines[1]);
    var mer = rivage.r;
    if rivage.a < 1.0 {
        mer = mix(lire_cube(eau, n, q).r, rivage.r, rivage.a);
    }
    let largeur = sqrt(length(e.x) * length(e.y));
    var bosse = n;
    var ici = ReliefIci(vec2f(0.0), -1.0, -1.0, 1.0);
    if effet(RELIEF) {
        let b = base_locale(n);
        ici = relief_ici(lieu, n, b, largeur);
        let pente = ici.pente * (1.0 - mer);
        bosse = normalize(n - b.est * pente.x - b.nord * pente.y);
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
        var ombre = ombre_lue;
        if TRAJETS && (ombre < 0.0 || (j > 0 && hauteur_soleil > -0.12)) {
            ombre = ombre_nuages(p, u, mu, largeur);
        }
        let cache = select(1.0, eclipse(p), j == 0);
        let direct = l.eclairement.rgb * vers_source(rayon_ici, mu, l.direction.w) * (ombre * cache);
        let diffus = l.eclairement.rgb * eclairement_ciel(rayon_ici, mu) * (mix(0.22, 1.0, ombre) * cache);
        var frappe = max(dot(bosse, u), 0.0) * smoothstep(-0.01, 0.02, mu);
        // Au-delà de deux kilomètres par point, une vallée dans l'ombre ne se voit plus.
        if j == 0 && frappe > 0.0 && mu < 0.6 && largeur < 3.0e-4 && effet(OMBRES_RELIEF) && effet(RELIEF) {
            if ici.horizon >= 0.0 {
                frappe *= smoothstep(-l.direction.w, l.direction.w, asin(clamp(mu, -1.0, 1.0)) - ici.horizon);
            } else {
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
