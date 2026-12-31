// Sol de la Terre : couleur, eau, relief et ombres, éclairé par le Soleil, le ciel et les villes. Lu avec `terre.wgsl`.

// Le plus haut sommet de la Terre, en mètres.
const EVEREST = 8900.0;

// `ombre_lue` : ombre des nuages déjà calculée pour la première source. Négative : à calculer ici.
fn sol(p: vec3f, n: vec3f, r: Rayon, s: f32, ombre_lue: f32) -> vec3f {
    let e = empreinte(r, s, n);
    let q = prises(n, e);
    let fine = lire_fine(grille_jour, pile_jour, carte, n, e.x, e.y, corps.fines[0]);
    var couleur = fine.rgb;
    if fine.a < 1.0 {
        couleur = mix(lire_cube(jour, n, q).rgb, fine.rgb, fine.a);
    }
    let rivage = lire_fine(grille_eau, pile_eau, carte, n, e.x, e.y, corps.fines[1]);
    var mer = rivage.r;
    if rivage.a < 1.0 {
        mer = mix(lire_cube(eau, n, q).r, rivage.r, rivage.a);
    }
    let largeur = sqrt(length(e.x) * length(e.y));
    var bosse = n;
    let fine_ici = maille_ici(n, largeur);
    if effet(RELIEF) {
        let b = base_locale(n);
        let pente = pente_mesuree(n, b, max(largeur, fine_ici)) * (1.0 - mer);
        bosse = normalize(n - b.est * pente.x - b.nord * pente.y);
    }
    let vue = -r.d;
    var total = vec3f(0.0);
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
        if ombre < 0.0 || j > 0 {
            ombre = ombre_nuages(p, u, mu, largeur);
        }
        let cache = select(1.0, eclipse(p), j == 0);
        let direct = l.eclairement.rgb * vers_source(1.0, mu, l.direction.w) * (ombre * cache);
        let diffus = l.eclairement.rgb * eclairement_ciel(1.0, mu) * (mix(0.22, 1.0, ombre) * cache);
        var frappe = max(dot(bosse, u), 0.0) * smoothstep(-0.01, 0.02, mu);
        // Au-delà de deux kilomètres par point, une vallée dans l'ombre ne se voit plus.
        if j == 0 && frappe > 0.0 && mu < 0.6 && largeur < 3.0e-4 && effet(OMBRES_RELIEF) && effet(RELIEF) {
            let h = hauteur(n, largeur);
            frappe *= ombre_relief(n * (1.0 + h + 0.3 * largeur), u, l.direction.w, largeur, fine_ici, vec2f(0.0, EVEREST * corps.a.x));
        }
        // Un versant voit moins de ciel, et un peu du sol d'en face.
        let ouvert = 0.5 + 0.5 * dot(bosse, n);
        total += couleur / PI * (direct * frappe + diffus * ouvert);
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
