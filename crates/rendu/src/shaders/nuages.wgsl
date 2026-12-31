// Nuages mesurés : une carte dit où ils sont, jusqu'où ils montent, d'où ils partent et combien ils arrêtent la lumière.
// Un bruit en trois dimensions leur donne une forme sous la finesse de la carte. Lumière et bourgeons d'après
// sat-clouds-lab (Sam, 2026) et cloud-lab (Lovis Odin, licence MIT).

struct Boite {
    // Repère du morceau de ciel couvert par le cache, au centre. est.w : demi-largeur, sinus de l'angle au centre.
    est: vec4f,
    // w : resserrement au centre.
    nord: vec4f,
    // w : 1 si le cache est prêt.
    haut: vec4f,
    // Direction du Soleil pour laquelle il est calculé. w : première tranche à calculer.
    source: vec4f,
};
// Lumière dans le volume des nuages, grossière : Soleil visible, ciel ouvert, masse éclairée, lumière d'en bas.
@group(2) @binding(3) var lueur: texture_3d<f32>;
@group(2) @binding(4) var<uniform> boite: Boite;

// Hauteur couverte par la carte et par le cache [m].
const PLAFOND = 18000.0;
// Tours du bruit par rayon terrestre : périodes de 66 km, 11 km, 3 km et 600 m.
const TOURS_REGIONS = 97.0;
const TOURS_FORME = 560.0;
const TOURS_LOBES = 2100.0;
const TOURS_FINS = 10600.0;

fn altitude(p: vec3f) -> f32 {
    return (length(p) - 1.0) / corps.a.x;
}

// Plus grande épaisseur prêtée à un nuage bas dont la mesure est trop mince. `bornes.rs` relève les sommets d'autant.
const EPAISSEUR_BASSE = 700.0;

struct Champ {
    // Part du ciel couverte.
    c: f32,
    // Altitudes [m].
    sommet: f32,
    base: f32,
    // Épaisseur optique à travers le nuage.
    tau: f32,
    // Cristaux de glace : nappes et filaments, pas de bourgeons.
    glace: f32,
};
// La carte range la part de lumière renvoyée, pas l'épaisseur : une moyenne de points garde alors leur éclat moyen.
fn epaisseur_de(renvoyee: f32) -> f32 {
    let r = min(renvoyee, 0.975);
    return 9.0 * r / (1.0 - r);
}
fn interpreter(forme: vec2f, matiere_lue: vec2f) -> Champ {
    let tau = epaisseur_de(matiere_lue.y);
    // Un nuage d'eau épais pour la lumière l'est aussi en mètres. Un sommet lu au ras du sol, ou absent, remonte d'autant.
    let corps_min = clamp(100.0 * sqrt(tau), 250.0, EPAISSEUR_BASSE);
    let sommet = max(forme.y * PLAFOND, corps_min + 150.0);
    let base = max(min(matiere_lue.x * PLAFOND, sommet - corps_min), 0.0);
    let glace = smoothstep(5500.0, 8500.0, sommet) * (1.0 - smoothstep(3500.0, 7000.0, sommet - base));
    // Presque couvert vaut couvert : sinon un trou rond perce la nappe à chaque creux du bruit.
    return Champ(min(forme.x * 1.07, 1.0), sommet, base, tau, glace);
}
fn niveau_champ(largeur: f32) -> f32 {
    return max(log2(largeur * f32(textureDimensions(nuages).x) * 0.6), 0.0);
}
fn champ(n: vec3f, niveau: f32) -> Champ {
    let f = textureSampleLevel(nuages, carte, n, niveau).rg;
    if f.x < 0.008 {
        return Champ(0.0, 0.0, 0.0, 0.0, 0.0);
    }
    return interpreter(f, textureSampleLevel(matiere, carte, n, max(niveau - 1.0, 0.0)).rg);
}

// Densité selon la hauteur, de la base (0) au sommet (1). Base nette pour l'eau, voile en fuseau pour la glace.
fn profil(x: f32, k: Champ) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return 0.0;
    }
    let profond = smoothstep(4000.0, 8000.0, k.sommet - k.base);
    let eau = smoothstep(0.0, 0.10, x) * (1.0 - smoothstep(0.78, 1.0, x)) * mix(1.0, 0.55 + 0.9 * x, profond);
    let glace = smoothstep(0.0, 0.35, x) * (1.0 - smoothstep(0.55, 1.0, x));
    return mix(eau, glace, k.glace);
}
// Extinction [1/m] qui rend l'épaisseur optique mesurée, le profil compté.
fn extinction_moyenne(k: Champ) -> f32 {
    return k.tau / ((k.sommet - k.base) * mix(0.8, 0.6, k.glace));
}

struct Goutte {
    // Extinction [par rayon].
    extinction: f32,
    // Place dans la colonne, de la base au sommet.
    x: f32,
    h: f32,
    // Colonne à cet endroit, bourgeons compris.
    sommet: f32,
    base: f32,
    c: f32,
    // Creux (−1) ou bosse (1) : un creux voit moins de ciel.
    bosse: f32,
    // Épaisseur optique de toute la colonne.
    tau: f32,
};
fn axes_forme(n: vec3f) -> vec3f {
    return vec3f(dot(n, vec3f(0.36, 0.48, -0.8)), dot(n, vec3f(-0.8, 0.6, 0.0)), dot(n, vec3f(0.48, 0.64, 0.6)));
}
fn axes_lobes(n: vec3f) -> vec3f {
    return vec3f(dot(n, vec3f(0.6, 0.0, 0.8)), dot(n, vec3f(0.64, 0.6, -0.48)), dot(n, vec3f(-0.48, 0.8, 0.36)));
}
// Réunit deux rangs également répartis en un seul qui l'est aussi.
fn melange_egal(fin: f32, large: f32) -> f32 {
    let a = 0.58;
    let b = 1.0 - a;
    let s = a * fin + b * large;
    if s < b {
        return s * s / (2.0 * a * b);
    }
    return select((s - 0.5 * b) / a, 1.0 - (1.0 - s) * (1.0 - s) / (2.0 * a * b), s > a);
}
// `largeur` : celle d'un point d'image à cet endroit, en rayons. Le détail plus petit se fond dans sa moyenne.
fn goutte(p: vec3f, largeur: f32) -> Goutte {
    let h = altitude(p);
    if h > PLAFOND || h < 0.0 {
        return Goutte(0.0, 0.0, h, PLAFOND, 0.0, 0.0, 0.0, 0.0);
    }
    var n = normale(p);
    let l_forme = max(log2(largeur * TOURS_FORME * 64.0) + 0.4, 0.0);
    // Part du détail que l'image peut montrer.
    let formes = 1.0 - smoothstep(2.6, 4.2, l_forme);
    var g = vec4f(0.0);
    if formes > 0.0 {
        // Le même à toute hauteur : une colonne reste d'un seul tenant. Sinon chaque étage ajouterait ses nuages à la
        // couverture mesurée, et un rayon passerait à côté d'une nappe basse au pied d'une haute.
        g = textureSampleLevel(bruit, repete, axes_forme(n) * TOURS_FORME, l_forme);
        // La carte se lit un peu à côté : ses points carrés ne se voient plus au bord des nuages.
        n = normalize(n + vec3f(g.b, g.a, g.r) * (2.5e-4 * formes));
    }
    let k = champ(n, niveau_champ(largeur));
    let haut = k.sommet - k.base;
    // Sommets en bourgeons : la colonne monte et descend avec des cellules arrondies.
    // Une région bourgeonne, la voisine reste lisse : sans cela, toute la nappe ressemble à du coton.
    var agite = 0.7;
    var large_ici = 0.5;
    if formes > 0.0 && k.c >= 0.008 {
        let region = textureSampleLevel(bruit, repete, axes_lobes(n) * TOURS_REGIONS, max(log2(largeur * TOURS_REGIONS * 64.0), 0.0));
        agite = mix(0.25, 1.2, smoothstep(-0.35, 0.45, region.r + 0.35 * (region.b - g.r)));
        large_ici = 0.5 + 0.5 * region.g;
    }
    // Rang du bruit entre 0 et 1, chaque valeur aussi fréquente : la part qui dépasse 1 − c vaut c.
    // Deux tailles mêlées : des bancs et des trous de dix kilomètres, faits de nuages d'un ou deux.
    let rang = melange_egal(0.5 + 0.5 * g.g, large_ici);
    // Une nappe pleine n'a pas de trou : le bruit n'y creuse plus que le dessus.
    let pleine = smoothstep(0.72, 0.98, k.c);
    // Un nuage isolé est bombé : haut au cœur, mince au bord.
    let coeur = sqrt(clamp((rang - 1.0 + k.c) / max(k.c, 0.06), 0.0, 1.0));
    let bombe = mix(1.0, 0.22 + 0.78 * coeur, (1.0 - pleine) * formes * (1.0 - k.glace));
    let sommet_ici = k.base + haut * bombe;
    let ampleur = min(0.40 * haut, 1200.0) * (1.0 - smoothstep(0.2, 0.7, k.glace)) * formes * agite;
    if k.c < 0.008 || h > sommet_ici + 0.8 * ampleur || h < k.base {
        return Goutte(0.0, 0.0, h, sommet_ici + 0.8 * ampleur, k.base, k.c, 0.0, k.tau);
    }
    var bosses = 0.55 * g.b + 0.35 * g.a;
    var bord = 0.10 * g.a;
    let l_lobes = max(log2(largeur * TOURS_LOBES * 64.0) + 0.4, 0.0);
    let lobes = 1.0 - smoothstep(2.6, 4.2, l_lobes);
    if lobes > 0.0 {
        let g1 = textureSampleLevel(bruit, repete, axes_lobes(p) * TOURS_LOBES + g.bar * 0.06, l_lobes);
        bosses += (0.34 * g1.b + 0.20 * g1.a) * lobes;
        bord += (0.20 * g1.b + 0.12 * g1.a + 0.05 * g1.r) * lobes;
        let l_fins = max(log2(largeur * TOURS_FINS * 64.0) + 0.4, 0.0);
        let fins = 1.0 - smoothstep(2.6, 4.2, l_fins);
        if fins > 0.0 {
            let g2 = textureSampleLevel(bruit, repete, p * TOURS_FINS + g1.gba * 0.1, l_fins);
            bosses += (0.09 * g2.b + 0.05 * g2.a) * fins;
            bord += (0.07 * g2.b + 0.05 * g2.a) * fins;
        }
    }
    let x = (h - bosses * ampleur - k.base) / (haut * bombe);
    let s = profil(x, k);
    let plate = mix(0.35, 1.0, smoothstep(0.0, 0.25, x));
    let bord_ici = mix(bord * plate, 0.25 * g.r + 0.12 * bord, k.glace) * min(2.0 * k.c, 1.0);
    let d = mix(rang, 0.75, pleine) * mix(1.0, s, 0.85) - (1.0 - k.c) + bord_ici * (1.0 - 0.75 * pleine);
    let net = mix(1.4, 1.0, pleine) * clamp(d / max(0.45 * k.c, 0.06), 0.0, 1.0) * smoothstep(0.0, 0.25, s);
    // Trop petits pour l'image, les nuages épars laissent passer la même part de lumière qu'un voile de cette épaisseur-ci.
    let voile = -log(max(1.0 - k.c * (1.0 - exp(-k.tau)), 1e-4)) / max(k.tau, 0.05);
    let dense = mix(s * min(voile, 1.0), net, formes);
    return Goutte(dense * extinction_moyenne(k) / corps.a.x, clamp(x, 0.0, 1.0), h, sommet_ici + 0.8 * ampleur, k.base, k.c, clamp(1.6 * bosses, -1.0, 1.0), k.tau);
}

// Place d'un point dans le cache de lumière. w : 1 s'il y est.
fn place_lueur(p: vec3f) -> vec4f {
    let l = length(p);
    let w = p / l;
    let x = vec2f(dot(w, boite.est.xyz), dot(w, boite.nord.xyz)) / boite.est.w;
    let a = boite.nord.w;
    let s = sign(x) * (sqrt(a * a + (1.0 + 2.0 * a) * abs(x)) - a);
    let z = (l - 1.0) / corps.a.x / PLAFOND;
    let dedans = boite.haut.w > 0.5 && dot(w, boite.haut.xyz) > 0.0 && max(abs(x.x), abs(x.y)) < 1.0 && z < 1.0;
    return vec4f(s * 0.5 + 0.5, clamp(z, 0.0, 1.0), select(0.0, 1.0, dedans));
}
fn tau_lueur(visible: f32) -> f32 {
    return (1.0 / max(visible, 0.022) - 1.0) / 0.24;
}
// Traversée moyenne d'un segment par la colonne qu'il coupe en son milieu. Aucune nappe mince ne passe entre deux pas.
fn tau_segment(p: vec3f, u: vec3f, long: f32, largeur: f32) -> f32 {
    let milieu_ici = p + u * (0.5 * long);
    let k = champ(normale(milieu_ici), niveau_champ(largeur));
    if k.c < 0.008 {
        return 0.0;
    }
    let h0 = altitude(p);
    let h1 = altitude(p + u * long);
    let bas = min(h0, h1);
    let monte = max(abs(h1 - h0), 1.0);
    let part = clamp((min(bas + monte, k.sommet) - max(bas, k.base)) / monte, 0.0, 1.0);
    return k.tau / (k.sommet - k.base) * k.c * part * long / corps.a.x;
}
// Épaisseur optique vers la source au-delà du premier kilomètre, sans le cache.
fn tau_loin(p: vec3f, u: vec3f) -> f32 {
    var somme = 0.0;
    var s = 1000.0 * corps.a.x;
    var long = 1500.0 * corps.a.x;
    for (var i = 0; i < 5; i++) {
        somme += tau_segment(p + u * s, u, long, max(0.4 * long, 5.0e-4));
        s += long;
        long *= 2.0;
    }
    return somme;
}

fn henyey4(g: f32, c: f32) -> f32 {
    let d = 1.0 + g * g - 2.0 * g * c;
    return (1.0 - g * g) / (d * sqrt(d));
}

// Lumière renvoyée vers l'œil par un point du nuage. `recu` : Soleil au-dessus de l'air. `c` : cosinus entre rayon et Soleil.
const UNITE_LUEUR = 9.148;
const TOURMENTE = 2.2;
// La lumière qui rebondit beaucoup se répand dans tout le nuage : elle ne connaît plus ses bourgeons, et se perd par la base
// s'il est mince. Rend à une colonne, vue d'en haut, l'éclat que demande son épaisseur mesurée : celui de la nappe, réglée
// sur la Terre relevée par EPIC. x : gain de la lumière qui a un trajet. y : lumière répandue. Voir l'essai du raccord.
fn accord_colonne(epaisseur: f32, mu: f32) -> vec2f {
    let tau = max(epaisseur, 0.02);
    // Un flanc reçoit un Soleil bas de face : la colonne ne sert de modèle qu'au-dessus de vingt degrés.
    let m = max(mu, 0.35);
    // Bourgeons et tours voisines cachent le Soleil plus qu'une nappe plate ne le fait.
    let relief = TOURMENTE * renvoi(tau) / m;
    // Moyenne, sur l'épaisseur vue, de ce qui reste de chaque lumière après son trajet dans le nuage.
    let freins = vec4f(1.0, 0.32, 0.094, 0.034);
    let longs = 1.0 + freins / m;
    let restes = (1.0 - exp(-tau * longs)) / (longs * couvre(tau));
    let trajet = dot(vec4f(0.48, 0.336, 0.207, 0.068) * exp(-relief * freins), restes);
    let voulu = UNITE_LUEUR / PI * m * renvoi(tau / (0.35 + m)) / couvre(tau);
    let gain = clamp(voulu / trajet, 0.1, 0.5);
    return vec2f(gain, max(voulu - gain * trajet, 0.0));
}
// Part du fond qu'une colonne cache aux rayons droits.
fn couvre(tau: f32) -> f32 {
    return 1.0 - exp(-max(tau, 0.02));
}
// Part encore visible au-dessus de laquelle la lumière proche se calcule finement.
const SEUIL_LUMIERE = 0.5;
fn eclairer(p: vec3f, k: Goutte, u: vec3f, mu: f32, c: f32, direct: vec3f, ciel_ici: vec3f, largeur: f32, visible: f32) -> vec3f {
    var tau = 0.0;
    var avant = 0.0;
    // Premier kilomètre exact : c'est lui qui creuse les bourgeons.
    var bout = max(70.0 * corps.a.x, min(0.6 * largeur, 1.0 / k.extinction));
    // Derrière un nuage déjà presque opaque, deux prises suffisent.
    let prises_ici = select(2, 4, visible > SEUIL_LUMIERE);
    let allonge = select(6.0, 2.6, visible > SEUIL_LUMIERE);
    for (var i = 0; i < prises_ici && avant < 1.0e3 * corps.a.x; i++) {
        let s = mix(avant, bout, 0.6);
        tau += goutte(p + u * s, max(largeur, 0.3 * bout)).extinction * (bout - avant);
        avant = bout;
        bout *= allonge;
    }
    let ici = place_lueur(p);
    let loin = place_lueur(p + u * avant);
    var ouvert = mix(0.35, 1.0, k.x);
    var bas_libre = 0.5;
    if loin.w > 0.5 {
        tau += tau_lueur(textureSampleLevel(lueur, lisse, loin.xyz, 0.0).r);
    } else if mu > -0.1 {
        tau += tau_loin(p, u);
    }
    if ici.w > 0.5 {
        let a = textureSampleLevel(lueur, lisse, ici.xyz, 0.0);
        ouvert = a.g;
        bas_libre = a.a;
    }
    let phase = 0.22 + 0.335 * henyey4(0.64, c) + 0.043 * henyey4(0.89, c) + 0.13 * henyey4(-0.28, c);
    // Lumière rebondie plusieurs fois : plus elle rebondit, moins l'épaisseur l'arrête et moins elle a de direction.
    let rebonds = (0.406 + 0.103 * c) * exp(-0.32 * tau) + (0.221 + 0.02 * c) * exp(-0.094 * tau) + 0.068 * exp(-0.034 * tau);
    let ciel_u = ciel_ici * (UNITE_LUEUR / 0.633);
    let sol_u = direct * (0.12 * max(mu, 0.0) * ouvert);
    var fond = ciel_u * (0.038 + 0.095 * k.x + (0.16 + 0.34 * k.x) * ouvert) + sol_u * (0.245 + 0.19 * (1.0 - k.x));
    fond += bas_libre * 0.24 * (sol_u * 0.76 + direct * 0.041 + ciel_u * 0.092);
    // Un creux voit moins de ciel qu'une bosse. En moyenne, rien ne change.
    let abri = 1.0 + 0.30 * k.bosse * smoothstep(0.1, 0.5, k.x);
    // Un nuage mince renvoie aussi peu la lumière du ciel que celle du Soleil.
    fond *= abri * 1.25 * renvoi(k.tau / 1.35) / couvre(k.tau);
    let accord = accord_colonne(k.tau, mu);
    // Le bas d'un nuage épais ne reçoit que ce qui a traversé.
    let repandue = accord.y * mix(1.0 - renvoi(k.tau), 1.0, smoothstep(0.0, 0.6, k.x)) * smoothstep(-0.12, 0.35, mu);
    return (direct * ((phase * exp(-tau) + rebonds) * accord.x + repandue * abri) + fond) / UNITE_LUEUR;
}

// Distance que le rayon peut franchir sans rencontrer de nuage, à coup sûr [rayons]. Zéro : il est dans la tranche où il
// peut y en avoir.
fn vide_sur(p: vec3f, n: vec3f, vertical: f32) -> f32 {
    let h = altitude(p);
    // Une case couvre ses voisines : autour d'un point, sa largeur est sûre. Mesurée au coin d'une face, où elle est la plus
    // étroite, et diminuée de ce dont la carte se lit à côté.
    var large = 0.66 / f32(textureDimensions(bornes).x) - 2.6e-4;
    var sur = 0.0;
    for (var i = 0; i < 4; i++) {
        let b = textureSampleLevel(bornes, net, n, f32(i)).rg;
        var ici = 0.0;
        if b.r <= 0.0 {
            ici = large;
        } else {
            let base = b.g * PLAFOND - EPAISSEUR_BASSE;
            let sommet = b.r * PLAFOND + 80.0;
            // Les bourgeons dépassent le sommet mesuré.
            let haut = sommet + min(0.39 * (sommet - base), 1160.0);
            if h > haut {
                ici = min(large, select(large, (h - haut) * corps.a.x / -vertical, vertical < 0.0));
            } else if h < base {
                ici = min(large, select(large, (base - h) * corps.a.x / vertical, vertical > 0.0));
            }
        }
        if ici <= sur {
            break;
        }
        sur = ici;
        large = 2.0 * large + 2.6e-4;
    }
    return sur;
}

// Le rayon s'arrête quand il ne reste que cette part à voir.
const RESTE = 0.03;
struct Volume {
    lumiere: vec3f,
    passe: f32,
    // Abscisse moyenne de ce qu'on voit.
    s: f32,
};
// Le rayon saute l'air vide à coup sûr, cherche le bord d'un nuage par moitiés, puis avance à petits pas.
fn traverser_nuages(r: Rayon, a: f32, b: f32, pas_max: i32, graine: f32) -> Volume {
    var v = Volume(vec3f(0.0), 1.0, a);
    let m = corps.a.x;
    let soleil = corps.lumieres[0];
    let u = soleil.direction.xyz;
    let c = dot(r.d, u);
    var s = a;
    var saut = 0.0;
    var dedans = 0.0;
    var poids = 0.0;
    var place = 0.0;
    // Ce que les colonnes vues laissent passer en désordre.
    var trouble = 0.0;
    var reste = pas_max;
    // Un saut ne coûte presque rien : il ne compte pas dans le budget des pas.
    for (var i = 0; i < 2 * pas_max + 24; i++) {
        if s > b || v.passe < RESTE || reste <= 0 {
            break;
        }
        var p = r.q + r.d * s;
        // Un point s'élargit avec la distance : fin près de la caméra, il suit l'image au loin.
        let largeur = point_a(r, s);
        let fin = max(0.55 * largeur, 60.0 * m);
        let vertical = dot(r.d, normalize(p));
        if dedans <= 0.0 {
            let sur = vide_sur(p, normale(p), vertical);
            if sur > 0.25 * fin {
                // Arrivée à une place tirée au sort dans le premier pas : sinon toutes s'alignent en marches.
                s += sur + graine * 0.5 * fin;
                saut = 0.0;
                continue;
            }
        }
        reste--;
        // Le dernier quart du budget s'étire jusqu'au bout. Plus tôt, des pas longs passeraient à côté des nuages minces.
        let hate = 1.0 + 3.0 * max(1.0 - 4.0 * f32(reste) / f32(pas_max), 0.0);
        var k = goutte(p, largeur);
        // Un point large ne doit pas enjamber une nappe mince : le pas suit aussi l'épaisseur de la colonne.
        let raide = max(abs(vertical), 0.12);
        let mince = max((k.sommet - k.base) * m / raide, 100.0 * m);
        let fin_ici = select(fin, min(fin, 0.25 * mince), k.c >= 0.008);
        if k.extinction <= 0.0 {
            // À côté d'un nuage, au plus la maille de la carte à l'horizontale. Au-dessus ou au-dessous, droit au bord.
            // Près de la caméra, un nuage tient dans moins que cela : la recherche se resserre avec la distance.
            let borne = min(40000.0 * m / f32(pas_max) / sqrt(max(1.0 - vertical * vertical, 0.04)), 250.0 * m + 0.08 * (s - r.camera));
            let hasard = (0.7 + 0.6 * graine) * hate;
            var vers_bord = hasard;
            saut = borne;
            if k.c >= 0.008 {
                if k.h >= k.sommet {
                    saut = select(borne, min(borne, (k.h - k.sommet) * m / -vertical + (0.1 + 0.4 * graine) * fin_ici), vertical < 0.0);
                    vers_bord = select(hasard, 1.0, saut < borne);
                } else if k.h <= k.base {
                    saut = select(borne, min(borne, (k.base - k.h) * m / vertical + (0.1 + 0.4 * graine) * fin_ici), vertical > 0.0);
                    vers_bord = select(hasard, 1.0, saut < borne);
                } else {
                    saut = min(borne, max(1.2 * fin_ici, 0.3 * mince));
                }
            }
            // Tirage au sort et hâte ne raccourcissent que la recherche : un saut calculé jusqu'à un bord reste exact.
            saut *= vers_bord;
            s += saut;
            dedans = 0.0;
            continue;
        }
        if saut > 1.3 * fin_ici {
            var libre = s - saut;
            for (var j = 0; j < 6 && s - libre > 0.2 * fin_ici; j++) {
                let moitie = 0.5 * (libre + s);
                let essai = goutte(r.q + r.d * moitie, largeur);
                if essai.extinction > 0.0 {
                    s = moitie;
                    k = essai;
                } else {
                    libre = moitie;
                }
            }
            p = r.q + r.d * s;
        }
        saut = 0.0;
        dedans += 1.0;
        let pas = fin_ici * (0.7 + 0.5 * dedans) * hate;
        // Dans un nuage dense, ce qu'on voit vient du premier libre parcours, pas du milieu du pas.
        p += r.d * min(0.5 * pas, 0.7 / k.extinction);
        let n = normalize(p);
        let haut = length(p);
        let mu = dot(n, u);
        var source = vec3f(0.0);
        let recu = soleil.eclairement.rgb * eclipse(p);
        let j = sources(mu, mu);
        if j.x == 0 {
            let direct = recu * vers_source(haut, mu, soleil.direction.w);
            source += eclairer(p, k, u, mu, c, direct, recu * eclairement_ciel(haut, mu) / PI, largeur, v.passe);
        }
        if j.y == 1 {
            let lune = corps.lumieres[1];
            source += lune.eclairement.rgb * vers_source(haut, dot(n, lune.direction.xyz), lune.direction.w) * 0.10;
        }
        let etape = exp(-k.extinction * pas);
        let vu = v.passe * (1.0 - etape);
        v.lumiere += vu * source;
        place += vu * s;
        trouble += vu * (1.0 - min(renvoi(k.tau / (0.35 + max(-vertical, 0.12))) / couvre(k.tau), 1.0));
        poids += vu;
        v.passe *= etape;
        s += pas;
    }
    v.passe = max((v.passe - RESTE) / (1.0 - RESTE), 0.0);
    if touche_le_sol(r) {
        v.passe = min(v.passe + trouble, 1.0);
    }
    v.s = select(0.5 * (a + b), place / max(poids, 1e-6), poids > 1e-4);
    return v;
}

// Part de la lumière qui atteint le sol à travers les nuages, vers la source u.
fn ombre_nuages(p: vec3f, u: vec3f, mu: f32, largeur: f32) -> f32 {
    if !effet(NUAGES) || !effet(OMBRES_NUAGES) {
        return 1.0;
    }
    // De loin, le cache de lumière. De près, un court trajet plus fin que lui. Entre les deux, un fondu.
    let ici = place_lueur(p * (1.0 + 60.0 * corps.a.x));
    let loin = select(0.0, smoothstep(1.5e-4, 3.0e-4, largeur), ici.w > 0.5);
    var part = 0.0;
    if loin > 0.0 {
        part = loin * lumiere_sous(tau_lueur(textureSampleLevel(lueur, lisse, ici.xyz, 0.0).r));
    }
    if loin < 1.0 {
        // Chaque tranche d'altitude cherche la colonne qu'elle traverse, et ne lit la forme que dans le nuage.
        let penche = max(mu, 0.10);
        var tau = 0.0;
        for (var i = 0; i < 7; i++) {
            let h0 = 15000.0 * f32(i * i) / 49.0;
            let h1 = 15000.0 * f32((i + 1) * (i + 1)) / 49.0;
            let h = 0.5 * (h0 + h1);
            let k = champ(normale(p + u * (h * corps.a.x / penche)), niveau_champ(max(largeur, 3.0e-4)));
            let bas = max(h0, k.base);
            let haut = min(h1, k.sommet);
            if k.c < 0.008 || haut <= bas {
                continue;
            }
            let q = p + u * (0.5 * (bas + haut) * corps.a.x / penche);
            tau += goutte(q, max(largeur, 1.0e-4)).extinction * (haut - bas) * corps.a.x / penche;
        }
        part += (1.0 - loin) * lumiere_sous(tau);
    }
    return part;
}
// Un nuage épais laisse encore passer une lumière diffuse.
fn lumiere_sous(tau: f32) -> f32 {
    return mix(0.9 * (1.0 - renvoi(tau)), 1.0, exp(-tau));
}

// Part de lumière qu'une nappe sans absorption renvoie, pour cette épaisseur optique.
fn renvoi(tau: f32) -> f32 {
    return tau / (9.0 + tau);
}

struct Nappe {
    // Lumière renvoyée, déjà pondérée par la couverture.
    lumiere: vec3f,
    // Part du fond qui passe.
    passe: f32,
};
// Nuages vus de si loin que leur épaisseur ne se voit plus : une nappe, à l'éclat que demande l'épaisseur mesurée.
fn nappe(n: vec3f, r: Rayon, q: Prises, largeur: f32) -> Nappe {
    let f = lire_cube(nuages, n, q).rg;
    if f.x < 0.004 {
        return Nappe(vec3f(0.0), 1.0);
    }
    let k = interpreter(f, lire_cube(matiere, n, q).rg);
    let vue = max(-dot(r.d, n), 0.12);
    let part_renvoyee = renvoi(k.tau / (0.35 + max(dot(n, corps.lumieres[0].direction.xyz), 0.0)));
    let haut = 1.0 + k.sommet * corps.a.x;
    let p = n * haut;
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
        // Relief des sommets, exagéré de peu : une tour voisine, du côté de la source, fait de l'ombre.
        let plat = u - n * mu;
        let ecart = max(2.0 * largeur, 9.0e-4);
        let voisin = textureSampleLevel(nuages, carte, n + normalize(plat + vec3f(1e-6)) * ecart, niveau_champ(largeur)).rg;
        let pente = (voisin.y * smoothstep(0.1, 0.6, voisin.x) * PLAFOND - k.sommet) * corps.a.x / ecart;
        let creux = clamp(1.0 - 2.2 * pente * length(plat) / max(mu + 0.25, 0.25), 0.45, 1.3);
        let cache = select(1.0, eclipse(p), j == 0);
        let direct = vers_source(haut, mu, l.direction.w) * (max(mu, 0.0) + 0.04 * smoothstep(-0.05, 0.1, mu)) * creux;
        // Un voile mince s'éclaire vers l'avant.
        let avant = 1.0 + 1.5 * exp(-k.tau) * pow(max(dot(r.d, u), 0.0), 8.0);
        total += l.eclairement.rgb * cache * (direct * avant + 0.8 * eclairement_ciel(haut, mu)) / PI;
    }
    // Ce que le nuage ne renvoie pas le traverse, en désordre : le sol clair se devine à travers un nuage mince.
    return Nappe(total * (part_renvoyee * k.c), 1.0 - k.c * renvoi(k.tau / (0.35 + vue)));
}
