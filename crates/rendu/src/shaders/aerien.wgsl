// Air autour de la caméra, calculé une fois par image et lu par tous les points : ce que l'air ajoute et ce qu'il laisse
// passer, de la caméra jusqu'à chaque distance. Lu avec `terre.wgsl`.
//
// Un cran par azimut et par hauteur depuis l'horizon. Les crans se serrent vers l'horizon, là où l'air change d'un point à
// l'autre. Une image de l'écran ne ferait pas l'affaire : vue de haut, la
// brume de l'horizon y tient en deux dixièmes de degré.
//
// La lumière des aérosols de la première source se garde à part, sans sa phase : son éclat autour du Soleil reste net.

// Groupe 0 : les groupes 2 et 3 portent la lumière des nuages, qui font de l'ombre dans l'air.
@group(0) @binding(8) var ecrire_air: texture_storage_3d<rgba16float, write>;
@group(0) @binding(9) var ecrire_brume: texture_storage_3d<rgba16float, write>;
@group(0) @binding(10) var ecrire_passe: texture_storage_3d<rgba16float, write>;
@group(0) @binding(11) var<uniform> vue_air: Aerien;

// La troisième étendue de `ombrage_lire.wgsl`, jusqu'à deux cents kilomètres.
@group(0) @binding(19) var ombrage_large: texture_3d<f32>;

@compute @workgroup_size(8, 8, 1)
fn cuire_air(@builtin(global_invocation_id) id: vec3u) {
    let e = hauteur_de(vue_air, f32(id.y));
    let azimut = (2.0 * f32(id.x) / f32(AZIMUTS - 1u) - 1.0) * vue_air.devant.w;
    let c = course(vue_air, e);
    let l = vue_air.bornes.w;
    // Hauteur depuis l'horizontale : horizon + e.
    let sh = -vue_air.bornes.z / l;
    let ch = 1.0 / l;
    let sinus = sh * cos(e) + ch * sin(e);
    let cosinus = ch * cos(e) - sh * sin(e);
    let d = vue_air.haut.xyz * sinus + (vue_air.devant.xyz * cos(azimut) + vue_air.cote.xyz * sin(azimut)) * cosinus;
    let q = corps.o.xyz - d * c.camera;

    let g = air.aerosols.w;
    let premiere = source_vive(vue_air);
    var phases: array<vec2f, 2>;
    for (var j = 0; j < 2; j++) {
        let k = dot(d, normalize(corps.lumieres[j].direction.xyz));
        phases[j] = vec2f(phase_molecules(k), select(phase_aerosols(g, k), 0.0, j == premiere));
    }
    var lumiere = vec3f(0.0);
    var brume = vec3f(0.0);
    var passe = vec3f(1.0);
    var avant = c.debut;
    ranger_air(id.xy, 0u, lumiere, brume, passe);
    for (var i = 1u; i < PROFONDEURS; i++) {
        let apres = c.debut + c.longueur * part_du_trajet(e, f32(i) / f32(PROFONDEURS - 1u));
        let ds = max(apres - avant, 0.0);
        let s = 0.5 * (avant + apres);
        avant = apres;
        let p = q + d * s;
        let lp = length(p);
        let h = max((s * s - c.sous) / (lp + 1.0), 0.0);
        let m = milieu(air, h);
        let u = p / lp;
        var source = vec3f(0.0);
        var source_brume = vec3f(0.0);
        for (var j = 0; j < 2; j++) {
            let source_j = corps.lumieres[j];
            let mu = dot(u, source_j.direction.xyz);
            if source_j.eclairement.w <= 0.0 || (j == 0 && mu < -0.35) {
                continue;
            }
            let eclat = source_j.eclairement.rgb * select(1.0, eclipse(p), j == 0);
            let direct = vers_source(1.0 + h, mu, source_j.direction.w);
            var libre = vec2f(1.0);
            if j == premiere && mu > 0.0 && h < PLAFOND * corps.a.x {
                libre = nuages_sur_la_tranche(q + d * (s - 0.5 * ds), d, source_j.direction.xyz, ds);
            }
            // La lumière du ciel tout entier baisse moins qu'elle sous un nuage : elle vient aussi d'à côté.
            source += eclat * (direct * libre.y * (m.molecules * phases[j].x + m.aerosols * phases[j].y) + multiple(1.0 + h, mu) * mix(0.5, 1.0, libre.y) * (m.molecules + m.aerosols));
            if j == premiere {
                source_brume = eclat * direct * libre.x * m.aerosols;
            }
        }
        let etape = exp(-m.extinction * ds);
        let part = passe * ds * part_sortie(m.extinction * ds);
        lumiere += source * part;
        brume += source_brume * part;
        passe *= etape;
        ranger_air(id.xy, i, lumiere, brume, passe);
    }
}
// Moyenne le long d'une tranche.
const PRISES_AIR = 4;
fn nuages_sur_la_tranche(a: vec3f, d: vec3f, u: vec3f, ds: f32) -> vec2f {
    // `cote.w - 1` : part de cette ombre, nulle si elle est éteinte ou si la caméra est trop haute pour la voir.
    let part = vue_air.cote.w - 1.0;
    if part <= 0.0 {
        return vec2f(1.0);
    }
    // Ce qui compte est le chemin fait en travers des rayons : le long d'eux, l'ombre ne change pas.
    let travers = ds * sqrt(max(1.0 - dot(d, u) * dot(d, u), 0.0));
    // Toujours autant de prises : d'une rangée du volume à l'autre, un nombre qui change dessinait des bandes dans les rayons.
    // Une seule suffit dans une tranche mince, ou plus haut que tout ce qui fait de l'ombre.
    let n = select(PRISES_AIR, 1, ds < 60.0 * corps.a.x || altitude(a + d * (0.5 * ds)) > max(ombrage.calcul.x, 5000.0));
    var somme = vec2f(0.0);
    for (var i = 0; i < n; i++) {
        somme += nuages_dans_l_air(a + d * (ds * (f32(i) + 0.5) / f32(n)), u, travers / f32(n));
    }
    return mix(vec2f(1.0), somme / f32(n), part);
}

// Part de la lumière de cette source que les nuages laissent à l'air en `p` : la lumière directe, puis tout ce qui traverse,
// même en désordre. `travers` : largeur à moyenner.
fn nuages_dans_l_air(p: vec3f, u: vec3f, travers: f32) -> vec2f {
    let m = corps.a.x;
    let h = altitude(p);
    if h > PLAFOND {
        return vec2f(1.0);
    }
    let pres = lire_ombrage(p, u, travers);
    var o = pres.v;
    var libre = pres.libre;
    var reste = pres.reste;
    if reste > 0.0 {
        let place = sur_la_carte(p, u);
        let demi = ombrage.large.x;
        let t = place.xy / demi;
        let dedans = select(0.0, reste * (1.0 - smoothstep(0.85, 0.98, max(abs(t.x), abs(t.y)))), place.z > 0.0);
        if dedans > 0.0 {
            let case_ici = 2.0 * demi / f32(textureDimensions(ombrage_large).x);
            let niveau = clamp(log2(max(travers / case_ici, 1.0)), 0.0, 5.0);
            o += dedans * passe_ici(textureSampleLevel(ombrage_large, lisse, vec3f(t * 0.5 + 0.5, 0.25), niveau), h);
            reste -= dedans;
            if ombrage_de(ombrage, 1u) {
                let crete = textureSampleLevel(ombrage_large, lisse, vec3f(t * 0.5 + 0.5, 0.75), 0.0).x * PLAFOND;
                libre -= dedans * (1.0 - sous_la_crete(crete, h, max(travers, case_ici)));
            }
        }
    }
    // Au-delà de deux cents kilomètres, une tranche d'air couvre des dizaines de nuages : leur ombre n'y a plus de forme.
    o += vec2f(reste);
    // Une crête arrête le Soleil tout net : il ne reste que la lumière du ciel.
    return o * libre;
}
fn ranger_air(xy: vec2u, z: u32, lumiere: vec3f, brume: vec3f, passe: vec3f) {
    let c = vec3u(xy, z);
    textureStore(ecrire_air, c, vec4f(min(lumiere / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_brume, c, vec4f(min(brume / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_passe, c, vec4f(passe, 1.0));
}
