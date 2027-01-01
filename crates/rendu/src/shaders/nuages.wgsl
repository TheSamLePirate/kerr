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
fn altitude(p: vec3f) -> f32 {
    return (length(p) - 1.0) / corps.a.x;
}

// Plus grande épaisseur prêtée à un nuage bas dont la mesure est trop mince. `bornes.rs` relève les sommets d'autant.
const EPAISSEUR_BASSE = 700.0;

const PAVE = 24.0;
// Distance qu'un point du pavé range au plus [km].
const PORTEE_PAVE = 2.0;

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
    // Hauteur [m] qui sépare le point d'une autre nappe au même endroit.
    autre: f32,
};
const SEULE = 1.0e6;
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
    return Champ(min(forme.x * 1.07, 1.0), sommet, base, tau, glace, SEULE);
}
fn niveau_champ(largeur: f32) -> f32 {
    return max(log2(largeur * f32(textureDimensions(nuages).x) * 0.6), 0.0);
}
fn champ(n: vec3f, niveau: f32) -> Champ {
    let f = textureSampleLevel(nuages, carte, n, niveau).rg;
    if f.x < 0.008 {
        return Champ(0.0, 0.0, 0.0, 0.0, 0.0, SEULE);
    }
    return interpreter(f, textureSampleLevel(matiere, carte, n, max(niveau - 1.0, 0.0)).rg);
}

// Entre une nappe basse et une nappe haute, la carte passe de l'une à l'autre en pente : la lecture y tendrait un rideau
// qui n'existe pas. Là où le sommet monte plus vite que la couche n'est épaisse, les deux nappes se prolongent l'une
// au-dessus de l'autre et s'effacent chacune de son côté. `h` : altitude du point, qui dit laquelle regarder.
const RAIDE = 1.0;
fn separer(n: vec3f, k: Champ, niveau: f32, h: f32) -> Champ {
    let s = PLAFOND * textureSampleLevel(nappes, carte, n, max(niveau - 1.0, 0.0)).rg;
    // Jamais plus bas ni plus mince que ce qu'`interpreter` admet : une nappe d'épaisseur nulle diviserait par zéro.
    let bas = min(max(s.x, 400.0), k.sommet);
    let monte = max(s.y, k.sommet) - bas;
    let e = k.sommet - k.base;
    let part = smoothstep(RAIDE, 1.8 * RAIDE, monte / e) * smoothstep(800.0, 1800.0, monte);
    if part <= 0.0 {
        return k;
    }
    let t = (k.sommet - bas) / monte;
    // Là où l'une manque, regarder l'autre : sinon la colonne entière paraîtrait vide, et un saut l'enjamberait.
    let haute = t > 0.02 && (t > 0.98 || h > bas + 0.5 * (monte - e));
    var o = k;
    o.sommet = mix(k.sommet, select(bas, bas + monte, haute), part);
    // L'épaisseur de la nappe basse n'est pas mesurée ici : celle d'un cumulus de cette hauteur, sans descendre sous les
    // bornes de la région.
    o.base = max(o.sommet - select(mix(e, clamp(0.45 * bas, 250.0, min(e, EPAISSEUR_BASSE)), part), e, haute), 0.0);
    o.c *= mix(1.0, smoothstep(0.0, 0.5, select(1.0 - t, t, haute)), part);
    if t > 0.02 && t < 0.98 {
        o.autre = max(select(bas + monte - e - h, h - bas, haute), 0.0);
    }
    return o;
}

fn champ_a(n: vec3f, niveau: f32, h: f32) -> Champ {
    let k = champ(n, niveau);
    if k.c < 0.008 {
        return k;
    }
    return separer(n, k, niveau, h);
}

// Densité moyenne selon la hauteur, de la base (0) au sommet (1). Base nette pour l'eau, voile en fuseau pour la glace.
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
    // Chemin [rayons] sans doute vide autour de ce point.
    libre: f32,
    // Distance au bord du nuage [rayons], négative dehors. Zéro : inconnue.
    bord: f32,
    // Largeur du bord [rayons] et extinction une fois passé.
    lisiere: f32,
    coeur: f32,
    // Distance à une autre nappe [rayons].
    autre: f32,
};

// Bourgeons des trois tailles d'une lecture du grain, de moyenne à peu près nulle. Forme, érosion et creux d'air sec
// d'après `structure` et `boundary` de cloud-lab (Lovis Odin, MIT).
fn cellule(g: vec4f) -> f32 {
    return dot(g.gba, vec3f(0.64, 0.265, 0.095)) - 0.485;
}
// `periode` : longueur d'une répétition [km]. `large` : largeur d'un point d'image [km]. Le grain trop fin rend sa moyenne.
fn grain_a(q: vec3f, periode: f32, large: f32) -> vec4f {
    return textureSampleLevel(grain, repete, q / periode, max(log2(large / periode * 96.0) + 0.3, 0.0));
}
fn visible(periode: f32, large: f32) -> bool {
    return large < 0.12 * periode;
}

// Pavé des formes sous une direction. Deux faces du cube se fondent à leur arête.
struct Dalle {
    // Place dans le pavé [tours], sur la face dominante puis sur sa voisine.
    a: vec2f,
    b: vec2f,
    // Part de la voisine.
    part: f32,
};
fn dalle(n: vec3f) -> Dalle {
    let tours = 1.0 / (corps.a.x * 1000.0 * PAVE);
    let m = abs(n);
    // Rangs des axes, du plus grand au plus petit.
    var axes = vec3u(0u, 1u, 2u);
    if m.y > m[axes.x] { axes = vec3u(1u, 0u, 2u); }
    if m.z > m[axes.x] { axes = vec3u(2u, axes.x, axes.y); }
    if m[axes.z] > m[axes.y] { axes = axes.xzy; }
    var d: Dalle;
    d.a = place_dalle(n, axes.x) * tours;
    d.part = 0.5 * (1.0 - smoothstep(0.0, 0.02, m[axes.x] - m[axes.y]));
    d.b = d.a;
    if d.part > 0.0 {
        d.b = place_dalle(n, axes.y) * tours;
    }
    return d;
}
// Angles depuis le centre d'une face : l'échelle n'y varie que d'un quart, au lieu du double pour un cube simple.
fn place_dalle(n: vec3f, axe: u32) -> vec2f {
    if axe == 0u { return arctangente(n.yz / n.x); }
    if axe == 1u { return arctangente(n.zx / n.y); }
    return arctangente(n.xy / n.z);
}
fn lire_dalle(d: Dalle, x: f32, niveau: f32) -> vec4f {
    let z = clamp(x, 0.5 / 48.0, 1.0 - 0.5 / 48.0);
    let a = textureSampleLevel(pave, repete, vec3f(d.a, z), niveau);
    if d.part <= 0.0 {
        return a * PORTEE_PAVE;
    }
    return mix(a, textureSampleLevel(pave, repete, vec3f(d.b, z), niveau), d.part) * PORTEE_PAVE;
}

// Part de chaque famille à cet endroit, d'après la mesure : cumulus, stratocumulus, cumulonimbus, altocumulus.
fn familles_de(k: Champ) -> vec4f {
    let e = k.sommet - k.base;
    let orage = smoothstep(4500.0, 7500.0, e);
    let moutons = (1.0 - orage) * smoothstep(2200.0, 3600.0, k.base) * (1.0 - smoothstep(1500.0, 3000.0, e));
    let nappe_ici = (1.0 - orage - moutons) * smoothstep(0.55, 0.92, k.c) * (1.0 - smoothstep(1400.0, 2800.0, e));
    return vec4f(max(1.0 - orage - moutons - nappe_ici, 0.0), nappe_ici, orage, moutons);
}
// Où couper le pavé pour que la part de ciel voulue soit couverte, famille par famille.
fn seuils(c: f32, niveau: f32) -> vec4f {
    let x = clamp(c, 0.0, 1.0) * 16.0;
    let i = min(u32(x), 15u);
    let n = min(niveau, 5.0);
    let a = u32(n) * 17u + i;
    let b = min(u32(n) + 1u, 5u) * 17u + i;
    return mix(mix(formes.seuils[a], formes.seuils[a + 1u], x - f32(i)), mix(formes.seuils[b], formes.seuils[b + 1u], x - f32(i)), fract(n));
}

// Une forme : distance au bord [km, positive dedans], extinction au cœur [1/m], taille des bourgeons, place dans la colonne.
const VIDE = vec4f(-0.5, 0.0, 0.3, 0.5);
// Hauteur des petits bourgeons, et largeur du bord, pour un nuage de taille un [km].
const RIDE = 1.7;
const BORD = 0.13;
// Taille prêtée à un voile de glace : plus petite que celle de tout nuage à bourgeons, elle les en prive.
const TAILLE_GLACE = 0.12;
// Une case garde un bourgeon s'il est au moins aussi large qu'elle.
const GARDE = 0.035;
// Bourgeons moyens dont la période tombe dans l'intervalle voulu de finesses : ceux que la case garde, ou les autres.
fn bourgeons(q: vec3f, large: f32, de: f32, jusque: f32) -> f32 {
    var usure = 0.0;
    if GARDE * 2.79 > de && GARDE * 2.79 <= jusque && visible(2.79, large) {
        let b = grain_a(q, 2.79, large);
        usure += 0.43 * cellule(b) + 0.24 * (b.r - 0.5);
    }
    if GARDE * 1.28 > de && GARDE * 1.28 <= jusque && visible(1.28, large) {
        usure += 0.275 * cellule(grain_a(q, 1.28, large));
    }
    return usure;
}
// Forme d'un nuage à cet endroit, d'après la mesure. `large` : finesse voulue [km]. `garde` : bourgeons plus fins que cela
// laissés à celui qui lira. `coeur` : extinction au moins égale à celle-ci pour l'eau [1/m].
fn sculpter(p: vec3f, large: f32, garde: f32, coeur: f32) -> vec4f {
    let km = 0.001 / corps.a.x;
    let q = p * km;
    let n = normale(p);
    // Le même à toute hauteur : une colonne reste d'un seul tenant. Sinon un rayon passerait à côté d'une nappe basse au
    // pied d'une haute.
    let m = grain_a(n * km, 13.0, large);
    // La carte se lit un peu à côté : ses points carrés ne se voient plus au bord des nuages.
    let ou_lire = normalize(n + (m.gbr - 0.5) * 5.0e-4);
    var k = champ(ou_lire, niveau_champ(large / km));
    if k.c < 0.008 {
        return VIDE;
    }
    let h = altitude(p);
    k = separer(ou_lire, k, niveau_champ(large / km), h);
    let e = k.sommet - k.base;
    // Un petit nuage a de petits bourgeons.
    let taille = clamp(e / 2600.0, 0.22, 1.25);
    let x = (h - k.base) / e;
    var d = 0.0;
    if k.glace < 1.0 {
        // Deux plis successifs : les gros bourgeons déplacent les petits.
        var a = vec4f(0.5, 0.38, 0.38, 0.38);
        if visible(6.8, large) { a = grain_a(q + 0.44 * (m.brg - 0.5), 6.8, large); }
        let pli = taille * (0.49 * (a.rbg - 0.5) + 0.28 * (m.gbr - 0.5));
        // À l'horizontale, le pli suit la largeur des bourgeons, pas l'épaisseur du nuage : sinon un nuage mince garde des bords en billes.
        let v = grain_a(n * km + 5.3, 19.0, large);
        let large_pli = 1.9 * vec3f(m.r - 0.5, v.r - 0.5, m.r - v.r) + 1.1 * vec3f(a.r - 0.5, a.g - 0.38, 0.5 - a.r) + 0.4 * (a.brg - 0.42);
        let nq = normale(p + (pli + large_pli) / km);
        let xq = clamp((h + 1000.0 * dot(pli, n) - k.base) / e, 0.0, 1.0);
        // Bancs et trous de dizaines de kilomètres, sans changer la couverture moyenne.
        let banc = textureSampleLevel(grain, repete, n * km / 71.0, max(log2(large / 71.0 * 96.0), 0.0)).r - 0.5;
        let c = clamp(k.c + (3.2 * banc + 2.4 * (v.r - 0.5)) * k.c * (1.0 - k.c), 0.0, 1.0);
        let w = familles_de(k);
        let niveau = max(log2(large / PAVE * 192.0) + 0.2, 0.0);
        let bords = lire_dalle(dalle(nq), xq, niveau) - seuils(c, niveau);
        // La forme s'étire avec l'épaisseur mesurée.
        let etire = clamp(vec4f(0.001 * e) / formes.epaisseurs, vec4f(0.35), vec4f(1.6));
        d = dot(w, bords * etire);
        // Une nappe pleine n'a pas de trou : ses galets ne creusent plus que le dessus.
        let creuse = dot(w, bords);
        let pleine = smoothstep(0.80, 0.995, c);
        // Entre deux galets, à peine plus bas : des creux profonds se répétaient avec le pavé en rangées de taches. Le relief vient de deux
        // grains de périodes différentes, treize et dix-neuf kilomètres, qui ne se répètent ensemble que tous les deux cent quarante-sept.
        let gros = 0.42 * (m.r + v.r - 1.0);
        let dessus = 1.0 - min(4500.0 / e, 1.0) * (0.02 - 0.10 * clamp(creuse, -0.4, 0.55) - gros);
        d = mix(d, max(d, 0.001 * e * min(dessus - x, 0.6)), pleine);
        // Les bourgeons dessinent le dessus : sans cette borne, la forme débordait du sommet mesuré et s'arrêtait net, en plaque.
        d = min(d, 0.001 * (k.sommet - h) + 0.16 * taille);
        d += taille * (gros + 0.52 * cellule(a) + 0.23 * (a.r - 0.5) + bourgeons(q, large, garde, 1.0e9));
        // La condensation commence à une altitude : le dessous est plat, à peine rongé. Au-dessus du sommet, l'air sec.
        d = min(d, 0.001 * (h - k.base) + taille * (0.10 + 0.16 * (m.g - 0.38) + 0.10 * cellule(a)));
    }
    if k.glace > 0.0 {
        // Filaments tirés par le vent, dans le plan de la nappe.
        let ou = dalle(n);
        let plan = vec3f(ou.a * PAVE, 0.001 * h).xzy;
        let penche = plan + vec3f(1.4 * plan.y, 0.24 * sin(0.75 * plan.x + 0.48 * plan.z), 0.0);
        let l = textureSampleLevel(grain, repete, penche * vec3f(0.026, 0.30, 0.119) + 0.069 * (m.rga - 0.5), max(log2(large * 0.119 * 96.0), 0.0));
        let f = textureSampleLevel(grain, repete, penche * vec3f(0.049, 0.72, 0.33) + 0.041 * (l.rgb - 0.5), max(log2(large * 0.33 * 96.0), 0.0));
        let fins = textureSampleLevel(grain, repete, penche * vec3f(0.11, 1.4, 1.02) + 0.05 * (f.rgb - 0.5), max(log2(large * 1.02 * 96.0), 0.0));
        let lignes = 0.48 * (l.r - 0.5) + 0.24 * cellule(l) + 0.22 * cellule(f) + 0.18 * (f.r - 0.5) + 0.16 * cellule(fins) + 0.10 * (fins.r - 0.5);
        // Même pente que celle du bord d'un nuage de cette taille.
        let voile = 2.5 * (1.15 * lignes + 0.62 * (k.c - 0.55) + 0.16) - 1.2 * (1.0 - profil(clamp(x, 0.0, 1.0), k));
        let loin = 0.001 * max(h - k.sommet, k.base - h);
        d = mix(d, -0.018 + (BORD * TAILLE_GLACE + 0.038) * voile - max(loin, 0.0), k.glace);
    }
    // Cette forme ne sait rien de l'autre nappe : le vide qu'elle annonce s'arrête à elle.
    d = max(d, min(-0.001 * k.autre, -0.5 * taille));
    // Un voile mesuré mince reste mince : le ciel se voit à travers.
    let coeur_ici = coeur * (1.0 - smoothstep(0.0, 0.4, k.glace)) * smoothstep(0.8, 6.0, k.tau);
    return vec4f(d, max(extinction_moyenne(k), coeur_ici), mix(taille, TAILLE_GLACE, k.glace), clamp(x, -8.0, 8.0));
}
// Part de l'extinction du cœur et distance au bord, une fois ajoutés les bourgeons que la forme n'a pas gardés.
// z : creux (−1) ou crête (1) des petits bourgeons.
fn finir(f: vec4f, q: vec3f, large: f32, garde: f32) -> vec3f {
    let taille = f.z;
    var d = f.x;
    var creux = 0.0;
    if garde > 0.0 && d > -0.5 * taille && d < 0.6 * taille {
        d += taille * bourgeons(q, large, 0.0, garde);
        d = min(d, taille * (2.6 * f.w + 0.16));
    }
    // Les petits bourgeons n'ajoutent jamais plus d'un quart de la taille.
    if visible(0.68, large) && d > -0.25 * taille && d < 0.32 * taille {
        let f1 = grain_a(q, 0.68, large);
        var ride = 0.207 * cellule(f1) + 0.101 * (f1.r - 0.5);
        if visible(0.26, large) {
            let f2 = grain_a(q + 0.012 * (f1.brg - 0.5), 0.26, large);
            ride += 0.115 * cellule(f2);
            if visible(0.105, large) {
                ride += 0.075 * cellule(grain_a(q + 0.005 * (f2.rab - 0.5), 0.105, large));
            }
        }
        d += min(taille, 0.7) * RIDE * ride * smoothstep(TAILLE_GLACE, 0.22, taille);
        creux = clamp(5.0 * ride, -1.0, 1.0);
    }
    return vec3f(smoothstep(-0.018, BORD * taille + 0.02, d) * 1.25, d, creux);
}
// Chemin franchi d'un pas [km] à cette distance d'un bord, sans doute vide.
// Au loin, on accepte de déborder un peu : la recherche par moitiés revient au bord. `large` : finesse de l'image [km].
fn franchir(d: f32, taille: f32, large: f32) -> f32 {
    let hardi = mix(0.45, 0.85, smoothstep(0.003, 0.014, large));
    return max(0.8 * (-d - 0.45 * taille), hardi * max(-d - 0.05, 0.0));
}

// La même chose dans un volume proche : une extinction négative y est un vide sûr [km], calculé par `pres.wgsl`.
fn libre_pres(f: vec4f, large: f32) -> f32 {
    return select(franchir(f.x, f.z, large), -f.y, f.y < 0.0);
}

// Vrai si cette forme, bourgeons compris, ne peut rien contenir ici.
fn vide_ici(f: vec4f, garde: f32) -> bool {
    // Hauteur des bourgeons qui restent à ajouter : les petits, puis ceux que ces cases n'ont pas gardés.
    let reste = 0.20 + select(0.0, 0.12, GARDE * 1.28 <= garde) + select(0.0, 0.26, GARDE * 2.79 <= garde);
    return f.x < -reste * f.z || f.y <= 0.0;
}
// Un point d'un volume proche, à partir de la forme lue.
fn goutte_lue(p: vec3f, lu: Lue, largeur: f32) -> Goutte {
    let km = 0.001 / corps.a.x;
    let f = lu.f;
    var g = Goutte(0.0, clamp(f.w, 0.0, 1.0), 0.0, PLAFOND, 0.0, 1.0, 0.0, f.y * f.z * 2080.0, 0.0, f.x / km, (BORD * f.z + 0.02) / km, 1.25 * f.y / corps.a.x, 1.0);
    if vide_ici(f, lu.garde) {
        g.libre = libre_pres(f, largeur * km) / km;
        return g;
    }
    let v = finir(f, p * km, largeur * km, lu.garde);
    g.extinction = v.x * f.y / corps.a.x;
    g.bosse = v.z;
    g.libre = franchir(v.y, f.z, largeur * km) / km;
    g.bord = v.y / km;
    return g;
}
fn goutte_pres(p: vec3f, largeur: f32) -> Goutte {
    return goutte_lue(p, lire_forme(p), largeur);
}

// `largeur` : celle d'un point d'image à cet endroit, en rayons. Le détail plus petit se fond dans sa moyenne.
fn goutte(p: vec3f, largeur: f32) -> Goutte {
    let h = altitude(p);
    if h > PLAFOND + 600.0 || h < 0.0 {
        return Goutte(0.0, 0.0, h, PLAFOND, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    }
    let km = 0.001 / corps.a.x;
    let large = largeur * km;
    // Part des formes que l'image peut montrer.
    let montre = 1.0 - smoothstep(0.8, 3.4, large);
    var k = champ(normale(p), niveau_champ(largeur));
    if k.c >= 0.008 && montre > 0.0 {
        k = separer(normale(p), k, niveau_champ(largeur), h);
    }
    let e = k.sommet - k.base;
    let marge = 330.0 * clamp(e / 2600.0, 0.22, 1.25) * montre * (1.0 - k.glace);
    var g = Goutte(0.0, 0.0, h, k.sommet + marge, k.base - 0.35 * marge, k.c, 0.0, k.tau, 0.0, 0.0, 0.0, 1.25 * extinction_moyenne(k) / corps.a.x, k.autre * corps.a.x);
    if k.c < 0.008 || h > g.sommet || h < g.base {
        return g;
    }
    let x = (h - k.base) / e;
    g.x = clamp(x, 0.0, 1.0);
    // Trop petits pour l'image, les nuages épars laissent passer la même part de lumière qu'un voile de cette épaisseur-ci.
    let voile = -log(max(1.0 - k.c * (1.0 - exp(-k.tau)), 1e-4)) / max(k.tau, 0.05);
    var part = profil(x, k) * min(voile, 1.0);
    if montre > 0.0 {
        let f = sculpter(p, large, 0.0, 0.0);
        if f.x > -0.4 * f.z || montre < 1.0 {
            let v = finir(f, p * km, large, 0.0);
            part = mix(part, v.x, montre);
            g.libre = franchir(v.y, f.z, large) / km * montre;
            g.bord = v.y / km;
            g.coeur *= montre;
            g.lisiere = (BORD * f.z + 0.02) / km;
        } else {
            part = 0.0;
            g.libre = franchir(f.x, f.z, large) / km;
            g.bord = f.x / km;
        }
    }
    g.extinction = part * extinction_moyenne(k) / corps.a.x;
    return g;
}

// Astre qui éclaire les nuages d'un lieu : le Soleil, ou la Lune quand il est assez bas pour ne plus toucher les plus hauts.
fn astre(n: vec3f) -> i32 {
    return select(0, 1, dot(n, corps.lumieres[0].direction.xyz) < -0.14 && corps.lumieres[1].eclairement.w > 0.0);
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
    let k = champ_a(normale(milieu_ici), niveau_champ(largeur), altitude(milieu_ici));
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
fn phase_nuage(c: f32) -> f32 {
    return 0.22 + 0.335 * henyey4(0.64, c) + 0.043 * henyey4(0.89, c) + 0.13 * henyey4(-0.28, c);
}
// De près, tout vient des volumes proches, comme `scatter` de cloud-lab : deux prises vers le Soleil gardent le relief des
// bourgeons, le reste du trajet et la lumière des voisins se lisent.
// Un nuage épais renvoie les trois quarts de la lumière : ces gains rendent cet éclat à une face tournée vers l'astre.
const FRANC = 1.3;
const ECLAT = 1.45;
const REPANDUE = 0.5;
fn eclairer_pres_de(p: vec3f, k: Goutte, u: vec3f, mu: f32, c: f32, direct: vec3f, ciel_ici: vec3f, largeur: f32, ici: vec4f) -> vec3f {
    let m = corps.a.x;
    let court = max(35.0 * m, 0.5 * largeur);
    let a = goutte_pres(p + u * court, max(largeur, 34.0 * m)).extinction;
    let loin = relire_pres(p + u * (court * 3.2), u, 0.0);
    let tau = 0.4 * court * k.extinction + 2.0 * court * a + tau_lueur(loin.v.r);
    let voisins = 0.31 * relire_pres(p, u, 2.6).v.b + 0.52 * relire_pres(p + normalize(p) * (42.0 * m), u, 4.2).v.b;
    let rebonds = (0.406 + 0.103 * c) * exp(-0.32 * tau) + (0.221 + 0.02 * c) * exp(-0.094 * tau) + 0.068 * exp(-0.034 * tau);
    let ciel_u = ciel_ici * (UNITE_LUEUR / 0.633);
    let sol_u = direct * (0.12 * max(mu, 0.0));
    var fond = ciel_u * (0.038 + 0.095 * k.x + (0.16 + 0.34 * k.x) * ici.g) + sol_u * (0.245 + 0.19 * (1.0 - k.x));
    fond += ici.a * 0.24 * (sol_u * 0.76 + direct * 0.041 + ciel_u * 0.092);
    // Face au Soleil dans le dos, les creux reçoivent moins que les crêtes : le relief reste lisible.
    let dos = smoothstep(0.03, 0.91, -c);
    let epaule = mix(1.0, 0.49 * mix(0.42, 1.0, ici.g) + 0.26, dos);
    // Les creux entre deux bourgeons voient moins de ciel et de voisins éclairés que les crêtes.
    let abri = 1.0 + 0.26 * k.bosse;
    // Ce qui rebondit partout dans le nuage ressort par toutes ses faces, moins par la base. De loin, cette part domine.
    let m_haut = max(mu, 0.0);
    let repandue = REPANDUE * UNITE_LUEUR / PI * m_haut * renvoi(k.tau / (0.35 + m_haut)) * mix(0.30, 1.0, smoothstep(0.0, 0.7, k.x)) * mix(0.32, 1.0, ici.g) * (1.0 + 0.2 * k.bosse);
    // Dans un voile mince, la lumière ne rebondit presque pas : elle le traverse, ou repart au premier choc.
    let epais = 1.0 - 0.9 * exp(-k.tau / 3.5);
    return (direct * (repandue * abri + FRANC * phase_nuage(c) * exp(-tau) + ECLAT * epais * (rebonds + voisins) * abri) + fond * abri * mix(0.6, 1.0, epais)) * (epaule / UNITE_LUEUR);
}
fn eclairer_loin(p: vec3f, k: Goutte, u: vec3f, mu: f32, c: f32, direct: vec3f, ciel_ici: vec3f, largeur: f32) -> vec3f {
    // Une prise toute proche creuse les bourgeons, le cache de lumière fait le reste du trajet.
    let avant = max(70.0 * corps.a.x, min(0.6 * largeur, 1.0 / k.extinction));
    // Le cache ne sait rien sous quelques kilomètres : une seconde prise, plus loin et plus large, donne aux bourgeons et aux tours
    // l'ombre qu'ils se font.
    let km = 0.001 / corps.a.x;
    let q1 = p + u * (0.6 * avant);
    let q2 = p + u * (7.8 * avant);
    let larges = vec2f(max(largeur, avant), max(largeur, 3.0 * avant)) * km;
    let s1 = sculpter(q1, larges.x, 0.0, 0.0);
    let s2 = sculpter(q2, larges.y, 0.0, 0.0);
    let f1 = finir(s1, q1 * km, larges.x, 0.0);
    let f2 = finir(s2, q2 * km, larges.y, 0.0);
    // Densité de chaque prise : celle du point éclairé change trop vite au bord d'un nuage.
    var tau = (f1.x * s1.y + 9.4 * f2.x * s2.y) / corps.a.x * avant;
    let jusque = 13.0 * avant;
    // Pente du dessus vers la source, d'après la distance au bord : la face d'une bosse tournée vers elle reçoit plus que l'autre.
    // Un nuage épais répand la lumière sur cent mètres : le passage de la face claire à la sombre est doux.
    // Hors de la carte, aucune distance n'est connue : pas de pente.
    var face = 1.0;
    if s1.y > 0.0 && s2.y > 0.0 {
        let vers = (f1.y - f2.y) / (7.2 * avant * km);
        face = clamp((0.3 + smoothstep(-0.4, 1.1, vers)) / (0.3 + smoothstep(-0.4, 1.1, mu)), 0.35, 1.45);
        // Au fond du nuage, la distance au bord ne dit plus de quel côté il penche.
        face = mix(face, 1.0, smoothstep(0.15, 0.5, f1.y));
    }
    let ici = place_lueur(p);
    let loin = place_lueur(p + u * jusque);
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
    let phase = phase_nuage(c);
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
    let repandue = accord.y * mix(1.0 - renvoi(k.tau), 1.0, smoothstep(0.0, 0.6, k.x)) * smoothstep(-0.12, 0.35, mu) * face;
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
            let haut = sommet + 420.0;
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

// Chemin depuis la caméra jusqu'où un rayon qui s'éloigne des nuages proches n'en croisera plus : au-dessus d'eux en montant,
// au-dessous en descendant, il file jusqu'au bord du volume. Zéro sinon.
fn sortie_pres(h: f32, vertical: f32) -> f32 {
    for (var i = 2; i >= 0; i--) {
        if proches[i].etat.x > 0.0 && ((h > proches[i].haut.w && vertical > 0.0) || (h < proches[i].nord.w && vertical < 0.0)) {
            // La caméra peut s'être écartée du centre d'un sixième de sa largeur.
            return 0.75 * proches[i].est.w / sqrt(max(1.0 - vertical * vertical, 1e-4));
        }
    }
    return 0.0;
}

// Le rayon s'arrête quand il ne reste que cette part à voir.
const RESTE = 0.06;
struct Volume {
    lumiere: vec3f,
    passe: f32,
    // Abscisse moyenne de ce qu'on voit.
    s: f32,
};
// Ce qu'un rayon a déjà vu, où il en est, et la lumière reçue autour du dernier point éclairé : elle ne change qu'avec les
// kilomètres.
struct Marche {
    lumiere: vec3f,
    passe: f32,
    s: f32,
    place: f32,
    poids: f32,
    // Ce que les colonnes vues laissent passer en désordre, et leur épaisseur optique, multipliée par cette part.
    trouble: f32,
    epaisseur: f32,
    u: vec3f,
    mu: f32,
    direct: vec3f,
    ciel: vec3f,
    eclaire_a: f32,
};
fn recevoir(e: ptr<function, Marche>, r: Rayon, p: vec3f, s: f32) {
    if abs(s - (*e).eclaire_a) <= 800.0 * corps.a.x + 0.02 * (s - r.camera) {
        return;
    }
    (*e).eclaire_a = s;
    let soleil = corps.lumieres[0];
    let haut = length(p);
    let n = p / haut;
    let mu_soleil = dot(n, soleil.direction.xyz);
    let j = astre(n);
    (*e).u = corps.lumieres[j].direction.xyz;
    (*e).mu = dot(n, (*e).u);
    var ciel_ici = vec3f(0.0);
    var recu = corps.lumieres[1].eclairement.rgb;
    if mu_soleil > -0.35 {
        let jour_ici = soleil.eclairement.rgb * eclipse(p);
        ciel_ici = jour_ici * eclairement_ciel(haut, mu_soleil) / PI;
        recu = select(recu, jour_ici, j == 0);
    }
    if j == 1 {
        ciel_ici += recu * eclairement_ciel(haut, (*e).mu) / PI;
    }
    (*e).ciel = ciel_ici;
    (*e).direct = recu * vers_source(haut, (*e).mu, corps.lumieres[j].direction.w);
}
// Points à éclairer, notés pendant la marche. Les rayons d'un paquet n'entrent pas dans un nuage au même tour : éclairés
// sur-le-champ, chacun ferait attendre les autres. Éclairés après la marche, ils le sont ensemble.
const NOTES = 5;
// Au-dessous de cette part de l'image, un point se fond dans le suivant, s'il est tout près.
const PART_NOTE = 0.2;
struct Note {
    // Abscisse, extinction, creux et hauteur dans la colonne, épaisseur de la colonne, chacun multiplié par le poids.
    a: vec4f,
    tau: f32,
    // Part de l'image que ce point occupe.
    poids: f32,
};
struct Carnet {
    notes: array<Note, NOTES>,
    combien: i32,
};
// `ecart` : distance au plus entre deux points dont la moyenne a un sens.
fn noter(o: ptr<function, Carnet>, s: f32, k: Goutte, vu: f32, ecart: f32) {
    var i = (*o).combien - 1;
    var n = Note(vec4f(0.0), 0.0, 0.0);
    var pres = true;
    if i >= 0 {
        n = (*o).notes[i];
        pres = abs(s * n.poids - n.a.x) <= ecart * n.poids;
    }
    if i < 0 || (i < NOTES - 1 && (n.poids > PART_NOTE || !pres)) {
        i++;
        (*o).combien = i + 1;
        n = Note(vec4f(0.0), 0.0, 0.0);
        pres = true;
    }
    let neuve = Note(vu * vec4f(s, k.extinction, k.bosse, k.x), vu * k.tau, vu);
    let poids = n.poids + vu;
    if pres {
        (*o).notes[i] = Note(n.a + neuve.a, n.tau + neuve.tau, poids);
    } else {
        // Entre deux nuages, la moyenne tomberait dans l'air clair : le plus visible des deux points vaut pour l'autre.
        var garde = n;
        if vu > n.poids { garde = neuve; }
        let part = poids / max(garde.poids, 1.0e-9);
        (*o).notes[i] = Note(garde.a * part, garde.tau * part, poids);
    }
}
fn note_lue(n: Note) -> Goutte {
    let v = 1.0 / max(n.poids, 1.0e-9);
    var k = Goutte();
    k.extinction = n.a.y * v;
    k.bosse = n.a.z * v;
    k.x = n.a.w * v;
    k.tau = n.tau * v;
    return k;
}

// Traverse `pas` d'un nuage de cette extinction. Rend la part de l'image qu'il occupe.
fn avancer(e: ptr<function, Marche>, extinction: f32, pas: f32) -> f32 {
    let etape = exp(-extinction * pas);
    let vu = (*e).passe * (1.0 - etape);
    (*e).place += vu * (*e).s;
    (*e).poids += vu;
    (*e).passe *= etape;
    (*e).s += pas;
    return vu;
}
// Ce qu'une colonne ne renvoie pas la traverse, en désordre.
fn troubler(e: ptr<function, Marche>, k: Goutte, vu: f32, vertical: f32) {
    let part = vu * (1.0 - min(renvoi(k.tau / (0.35 + max(-vertical, 0.12))) / couvre(k.tau), 1.0));
    (*e).trouble += part;
    (*e).epaisseur += part * k.tau;
}
// Croissance des pas dans un nuage : près de la caméra, l'intérieur se lit, ils grandissent moins vite.
fn croissance(largeur: f32) -> f32 {
    return mix(0.16, 0.5, smoothstep(40.0 * corps.a.x, 300.0 * corps.a.x, largeur));
}

// Entrée dans un nuage au bout d'un long pas : la distance au bord est connue avant et après, le bord se vise entre les deux.
// Ni boucle ni calcul de plus : le tour suivant regarde à la place visée.
struct Retour {
    // Distance au bord du dernier point vide [rayons], négative. Zéro : inconnue.
    dehors: f32,
    // Abscisse où un nuage est déjà trouvé.
    plein: f32,
    fois: i32,
};
// Faut-il encore chercher le bord ? Une première fois toujours, puis tant que le point trouvé est trop enfoncé.
fn trop_loin(k: Goutte, o: Retour, pas: f32, serre: f32) -> bool {
    return o.fois == 0 || (f32(o.fois) * serre < 4.0 && (k.bord == 0.0 || k.bord > 0.8 * pas));
}
fn jusqu_au_plein(o: Retour, s: f32) -> f32 {
    return select(1.0e9, o.plein - s, o.plein > s + corps.a.x);
}
fn revenir(e: ptr<function, Marche>, o: ptr<function, Retour>, saut: ptr<function, f32>, bord: f32, dans: f32) {
    let connu = (*o).dehors < 0.0 && bord > (*o).dehors;
    let part = select(0.5, clamp((-18.0 * corps.a.x - (*o).dehors) / (bord - (*o).dehors), 0.05, 1.0), connu);
    let arriere = *saut - min(part * *saut + dans, 0.95 * *saut);
    (*o).plein = (*e).s;
    (*o).fois += 1;
    (*e).s -= arriere;
    *saut -= arriere;
}

// Extinction au milieu du premier pas, quand le point trouvé est tout au bord : la distance au bord prolongée de `encore`,
// à la pente relevée depuis le dernier point vide.
fn au_milieu(k: Goutte, o: Retour, saut: f32, encore: f32) -> f32 {
    if k.bord == 0.0 || o.dehors >= 0.0 || encore <= 0.0 {
        return k.extinction;
    }
    let pente = clamp((k.bord - o.dehors) / max(saut, corps.a.x), 0.0, 1.0);
    return max(k.extinction, k.coeur * smoothstep(-18.0 * corps.a.x, k.lisiere, k.bord + pente * encore));
}

// Nuages des volumes proches. Les rayons avancent par paquets sur le GPU, et chaque tour coûte à tous ce que fait le plus
// lent. Une seule boucle plate, où chacun fait un petit pas par tour, coûte moitié moins que des boucles dans des boucles.
// Attendre que des voisins demandent la même chose (Aila et Laine, HPG 2009) n'a rien apporté de plus.
fn marcher_pres(e: ptr<function, Marche>, o: ptr<function, Carnet>, r: Rayon, b: f32, graine: f32, serre: f32) {
    let m = corps.a.x;
    if proches[0].etat.x <= 0.0 {
        return;
    }
    var saut = 0.0;
    var dedans = 0.0;
    var retour = Retour(0.0, 1.0e9, 0);
    // Une image de contrôle ne se fie pas aux distances : elle avance à petits pas, même dans l'air clair.
    let prudence = select(1.0e9, 30.0 * m, serre < 1.0);
    for (var i = 0; i < i32(400.0 / serre); i++) {
        // Un point s'élargit avec la distance : fin près de la caméra, il suit l'image au loin.
        let loin = (*e).s - r.camera;
        let largeur = point_a(r, (*e).s);
        let fin = serre * max(0.55 * largeur, min(45.0 * m, 9.0 * m + 0.03 * loin) + min(0.008 * max(loin - 4.0e3 * m, 0.0), 350.0 * m));
        let pas = fin * (0.7 + croissance(largeur) * (dedans + 1.0));
        // Dans un nuage, la densité se prend au milieu du pas.
        if dedans > 0.0 {
            (*e).s += 0.5 * pas;
        }
        let p = r.q + r.d * (*e).s;
        let lu = lire_forme(p);
        if (*e).s > b || lu.garde <= 0.0 {
            return;
        }
        if vide_ici(lu.f, lu.garde) {
            saut = max(libre_pres(lu.f, largeur * 0.001 / m) * 1000.0 * m, fin);
            if serre >= 1.0 && lu.f.y <= 0.0 {
                saut = max(saut, sortie_pres(altitude(p), dot(r.d, normalize(p))) - loin);
            }
            saut = min(min(saut, prudence), jusqu_au_plein(retour, (*e).s));
            retour.dehors = lu.f.x * 1000.0 * m;
            (*e).s += saut;
            dedans = 0.0;
            continue;
        }
        var k = goutte_lue(p, lu, largeur);
        if k.extinction <= 0.0 {
            // Le bord le plus proche est connu. Tirage au sort sur les petits pas seulement.
            saut = min(min(max(k.libre, 1.2 * fin * (0.7 + 0.6 * graine)), prudence), jusqu_au_plein(retour, (*e).s));
            retour.dehors = k.bord;
            (*e).s += saut;
            dedans = 0.0;
            continue;
        }
        if dedans <= 0.0 && saut > 1.3 * fin && trop_loin(k, retour, pas, serre) {
            revenir(e, &retour, &saut, k.bord, 0.5 * pas);
            continue;
        }
        // Le point trouvé est vers le milieu du premier pas.
        let recul = select(0.5 * min(pas, saut), 0.5 * pas, dedans > 0.0);
        (*e).s -= recul;
        if retour.fois == 0 {
            k.extinction = au_milieu(k, retour, saut, 0.5 * pas - recul);
        }
        saut = 0.0;
        retour = Retour(0.0, 1.0e9, 0);
        dedans += 1.0;
        // Dans un nuage dense, ce qu'on voit vient du premier libre parcours, pas du milieu du pas.
        let vu_a = (*e).s + min(0.5 * pas, 0.7 / k.extinction);
        let vu = avancer(e, k.extinction, pas);
        noter(o, vu_a, k, vu, 4.0 * fin);
        troubler(e, k, vu, dot(r.d, normalize(p)));
        if serre < 1.0 {
            // Une image de contrôle éclaire chaque point, sans carnet.
            eclairer_notes(e, o, r, true);
        }
        if (*e).passe < RESTE {
            return;
        }
    }
}

// Au-delà des volumes proches, la forme se calcule sur place. Le rayon saute l'air vide à coup sûr, cherche le bord d'un
// nuage par moitiés, puis avance à petits pas.
fn marcher_loin(e: ptr<function, Marche>, o: ptr<function, Carnet>, r: Rayon, b: f32, pas_max: i32, graine: f32, serre: f32) {
    let m = corps.a.x;
    // Vrai tant que rien ne dit que ce ciel porte des nuages.
    var clair = true;
    var saut = 0.0;
    var dedans = 0.0;
    var retour = Retour(0.0, 1.0e9, 0);
    // Épaisseur du nuage traversé, vue le long du rayon.
    var mince = 1.0e9;
    // Un saut dans le vide sûr ne compte pas dans le budget des pas.
    var reste = pas_max;
    for (var i = 0; i < 6 * pas_max + 24; i++) {
        if (*e).s > b || (*e).passe < RESTE || reste <= 0 {
            return;
        }
        var p = r.q + r.d * (*e).s;
        let largeur = point_a(r, (*e).s);
        let vertical = dot(r.d, normalize(p));
        // Rasant, un rayon traverse des dizaines de kilomètres de couche : ses pas y suivent la distance plus longtemps.
        let plafond = mix(1200.0, 350.0, smoothstep(0.08, 0.25, abs(vertical))) * m;
        let fin = serre * max(0.55 * largeur, 45.0 * m + min(0.008 * max((*e).s - r.camera - 4.0e3 * m, 0.0), plafond));
        if clair {
            let sur = vide_sur(p, normale(p), vertical);
            if sur > 0.25 * fin {
                // Arrivée à une place tirée au sort dans le premier pas : sinon toutes s'alignent en marches. Pas plus loin : un rayon
                // sur douze enjambait une nappe mince, et le ciel se voyait au travers en une trame de points.
                (*e).s += sur + graine * min(0.5 * fin, 50.0 * m);
                saut = 0.0;
                retour.dehors = 0.0;
                continue;
            }
        }
        reste--;
        // Le dernier quart du budget s'étire jusqu'au bout. Plus tôt, des pas longs passeraient à côté des nuages minces.
        let hate = 1.0 + 3.0 * max(1.0 - 4.0 * f32(reste) / f32(pas_max), 0.0);
        // Un point large ne doit pas enjamber une nappe mince : le pas suit aussi l'épaisseur de la colonne.
        if dedans > 0.0 {
            // Dans un nuage, la densité se prend au milieu du pas.
            (*e).s += 0.5 * min(fin, 0.25 * mince) * (0.7 + croissance(largeur) * (dedans + 1.0)) * hate;
            p = r.q + r.d * (*e).s;
        }
        var k = goutte(p, largeur);
        let raide = max(abs(vertical), 0.12);
        let avant = mince;
        mince = max((k.sommet - k.base) * m / raide, 100.0 * m);
        let fin_ici = select(fin, min(fin, 0.25 * mince), k.c >= 0.008);
        if k.extinction <= 0.0 {
            // À côté d'un nuage, au plus la maille de la carte à l'horizontale. Au-dessus ou au-dessous, droit au bord.
            // Près de la caméra, un nuage tient dans moins que cela : la recherche se resserre avec la distance.
            // Le pavé des formes dit souvent jusqu'où rien ne commence. Le sommet d'une colonne ne monte pas plus vite
            // que la carte : l'écart en hauteur vaut aussi de côté.
            let ecart = 0.7 * m * max(k.h - k.sommet, k.base - k.h);
            var borne = max(max(k.libre, select(300.0 * m, ecart, k.c >= 0.008)), serre * min(2000.0 * m / sqrt(max(1.0 - vertical * vertical, 0.04)), 150.0 * m + 0.05 * ((*e).s - r.camera)));
            // Une autre nappe, au-dessus ou au-dessous : ne pas l'enjamber.
            borne = min(borne, max(0.8 * k.autre / raide, fin_ici));
            let hasard = (0.7 + 0.6 * graine) * hate;
            saut = borne * hasard;
            var dehors = k.c < 0.008;
            if !dehors {
                // Tirage au sort et hâte n'allongent que la recherche : jamais au-delà du bord connu. Un saut tiré un peu long passait
                // par-dessus une nappe mince, et le sol se voyait au travers en une trame de points.
                let entree = (0.1 + 0.4 * graine) * fin_ici;
                if k.h >= k.sommet {
                    saut = select(saut, min(saut, (k.h - k.sommet) * m / -vertical + entree), vertical < 0.0);
                    dehors = true;
                } else if k.h <= k.base {
                    saut = select(saut, min(saut, (k.base - k.h) * m / vertical + entree), vertical > 0.0);
                    dehors = true;
                } else {
                    saut = hasard * max(k.libre, min(borne, max(1.2 * fin_ici, 0.3 * mince * smoothstep(60.0 * m, 400.0 * m, largeur))));
                }
            }
            saut = min(saut, jusqu_au_plein(retour, (*e).s));
            retour.dehors = k.bord;
            (*e).s += saut;
            dedans = 0.0;
            clair = dehors;
            continue;
        }
        clair = false;
        // Dans le nuage, le pas est celui qui a mené au milieu.
        let fin_du_pas = select(fin_ici, min(fin, 0.25 * avant), dedans > 0.0);
        let pas = fin_du_pas * (0.7 + croissance(largeur) * (dedans + 1.0)) * hate;
        if dedans <= 0.0 && saut > 1.3 * fin_ici && trop_loin(k, retour, pas, serre) {
            // Viser un bord ne fait pas avancer : ce tour ne compte pas.
            reste++;
            revenir(e, &retour, &saut, k.bord, 0.5 * pas);
            continue;
        }
        // Le point trouvé est vers le milieu du premier pas.
        let recul = select(0.5 * min(pas, saut), 0.5 * pas, dedans > 0.0);
        (*e).s -= recul;
        if retour.fois == 0 {
            k.extinction = au_milieu(k, retour, saut, 0.5 * pas - recul);
        }
        saut = 0.0;
        retour = Retour(0.0, 1.0e9, 0);
        dedans += 1.0;
        // Dans un nuage dense, ce qu'on voit vient du premier libre parcours, pas du milieu du pas.
        let vu_a = (*e).s + min(0.5 * pas, 0.7 / k.extinction);
        let vu = avancer(e, k.extinction, pas);
        noter(o, vu_a, k, vu, 2.0 * fin);
        if serre < 1.0 {
            eclairer_notes(e, o, r, false);
        }
        troubler(e, k, vu, vertical);
    }
}

fn eclairer_notes(e: ptr<function, Marche>, o: ptr<function, Carnet>, r: Rayon, pres: bool) {
    for (var i = 0; i < (*o).combien; i++) {
        let n = (*o).notes[i];
        let k = note_lue(n);
        let s = n.a.x / max(n.poids, 1.0e-9);
        let q = r.q + r.d * s;
        let largeur = point_a(r, s);
        recevoir(e, r, q, s);
        let c = dot(r.d, (*e).u);
        var source: vec3f;
        if pres {
            source = eclairer_pres_de(q, k, (*e).u, (*e).mu, c, (*e).direct, (*e).ciel, largeur, relire_pres(q, (*e).u, 0.0).v);
        } else {
            source = eclairer_loin(q, k, (*e).u, (*e).mu, c, (*e).direct, (*e).ciel, largeur);
        }
        (*e).lumiere += n.poids * source;
    }
    (*o).combien = 0;
}

// Niveau d'un cube de ce côté où un point couvre cette largeur [rayons].
fn niveau_flou(cote: u32, largeur: f32) -> f32 {
    return max(log2(largeur * f32(cote)), 0.0);
}

fn traverser_nuages(r: Rayon, a: f32, b: f32, pas_max: i32, graine: f32) -> Volume {
    var e = Marche(vec3f(0.0), 1.0, a, 0.0, 0.0, 0.0, 0.0, vec3f(0.0), 0.0, vec3f(0.0), vec3f(0.0), -1.0e9);
    // Au-delà du budget courant, les pas se resserrent d'autant : une image de contrôle va plus fin, pas plus loin.
    let serre = min(20.0 / image.arriere.w, 1.0);
    TIRAGE = 0.9 * graine;
    var o: Carnet;
    if PROCHES {
        marcher_pres(&e, &o, r, b, graine, serre);
        eclairer_notes(&e, &o, r, true);
    }
    TIRAGE = 0.0;
    marcher_loin(&e, &o, r, b, pas_max, graine, serre);
    eclairer_notes(&e, &o, r, false);
    var v: Volume;
    v.lumiere = e.lumiere;
    // De près, un nuage cache le sol. De loin, sa lumière et celle du sol se mêlent dans un même point.
    v.passe = max((e.passe - RESTE) / (1.0 - RESTE), 0.0);
    v.s = select(0.5 * (a + b), e.place / max(e.poids, 1e-6), e.poids > 1e-4);
    // Vu d'en haut seulement : d'en bas, la lumière qui traverse est déjà celle du nuage. Un fondu plutôt que l'horizon, qui dessinait une
    // ligne droite dans les nuages.
    let p = r.q + r.d * v.s;
    let trouble = e.trouble * smoothstep(0.0, 0.02, -dot(r.d, normalize(p)));
    if trouble > 0.0 {
        // Chaque point du nuage reçoit la lumière du sol sur une largeur égale à sa hauteur. Un point d'image aussi large garde le sol
        // tel quel. Plus fin, il n'en voit que la moyenne : les quais d'un port se lisaient à travers une nappe épaisse.
        let flou = max(altitude(p), 500.0) * corps.a.x;
        let net = smoothstep(0.25, 1.0, point_a(r, v.s) / flou);
        v.passe = min(v.passe + net * trouble, 1.0);
        // Ce sol-là n'est éclairé que par ce que la même colonne laisse passer. Ses villes brillent d'elles-mêmes.
        let n = normale(p);
        let recue = (e.direct * max(e.mu, 0.0) / PI + e.ciel) * (1.0 - renvoi(e.epaisseur / e.trouble / (0.35 + max(e.mu, 0.0))));
        let couleur = textureSampleLevel(jour, carte, n, niveau_flou(textureDimensions(jour).x, flou)).rgb;
        let code = textureSampleLevel(nuit, carte, n, niveau_flou(textureDimensions(nuit).x, flou)).r;
        v.lumiere += (1.0 - net) * trouble * (couleur * recue + lumiere_des_villes(code, dot(n, corps.lumieres[0].direction.xyz)));
    }
    return v;
}

// Part de la lumière qui atteint le sol à travers les nuages, vers la source u.
fn ombre_nuages(p: vec3f, u: vec3f, mu: f32, largeur: f32) -> f32 {
    if !effet(NUAGES) || !effet(OMBRES_NUAGES) {
        return 1.0;
    }
    // Tout près, la même carte que l'air : un rayon éclaire l'endroit qu'il touche.
    var pres = vec2f(1.0, 0.0);
    if PROCHES && mu > 0.02 {
        let o = lire_ombrage(p, u, largeur, true);
        if o.reste <= 0.0 {
            return o.v.y;
        }
        pres = vec2f(o.v.y / max(1.0 - o.reste, 1.0e-3), 1.0 - o.reste);
    }
    // Le même rayon de lumière, prolongé jusqu'au niveau de la mer : les hauteurs des nuages se comptent de là.
    let penche = max(mu, 0.10);
    let sol = max(altitude(p), 0.0);
    let mer = p - u * (sol * corps.a.x / penche);
    // De loin, le cache de lumière. De près, un court trajet plus fin que lui. Entre les deux, un fondu.
    // Le cache a des couches d'un kilomètre : sous un nuage bas, le sol d'un plateau se lit une couche plus bas, le long du rayon.
    // Un sommet qui perce la couche reste à sa hauteur, au soleil.
    let k0 = champ(normale(p), niveau_champ(max(largeur, 3.0e-4)));
    let lue = mix(sol, clamp(k0.base - PLAFOND / f32(textureDimensions(lueur).z), 0.0, sol), smoothstep(-300.0, 0.0, k0.base - sol));
    let ici = place_lueur((mer + u * (lue * corps.a.x / penche)) * (1.0 + 60.0 * corps.a.x));
    let loin = select(0.0, smoothstep(1.5e-4, 3.0e-4, largeur), ici.w > 0.5);
    var part = 0.0;
    if loin > 0.0 {
        part = loin * lumiere_sous(tau_lueur(textureSampleLevel(lueur, lisse, ici.xyz, 0.0).r));
    }
    if loin < 1.0 {
        // Chaque tranche d'altitude cherche la colonne qu'elle traverse, et ne lit la forme que dans le nuage.
        var tau = 0.0;
        for (var i = 0; i < 7; i++) {
            let h0 = 15000.0 * f32(i * i) / 49.0;
            let h1 = 15000.0 * f32((i + 1) * (i + 1)) / 49.0;
            let h = 0.5 * (h0 + h1);
            let k = champ_a(normale(mer + u * (h * corps.a.x / penche)), niveau_champ(max(largeur, 3.0e-4)), h);
            let bas = max(max(h0, sol), k.base);
            let haut = min(h1, k.sommet);
            if k.c < 0.008 || haut <= bas {
                continue;
            }
            let q = mer + u * (0.5 * (bas + haut) * corps.a.x / penche);
            tau += goutte(q, max(largeur, 1.0e-4)).extinction * (haut - bas) * corps.a.x / penche;
        }
        part += (1.0 - loin) * lumiere_sous(tau);
    }
    return mix(part, pres.x, pres.y);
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
