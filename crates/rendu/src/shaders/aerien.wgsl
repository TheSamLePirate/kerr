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
                libre = nuages_sur_la_tranche(q + d * (s - 0.5 * ds), d, source_j.direction.xyz, mu, ds);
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
// Moyenne le long d'une tranche. Une tranche de plusieurs kilomètres ne montre plus aucun rayon : l'effet se fond.
const PRISES_AIR = 4;
fn nuages_sur_la_tranche(a: vec3f, d: vec3f, u: vec3f, mu: f32, ds: f32) -> vec2f {
    // `cote.w - 1` : part de cette ombre, nulle si elle est éteinte ou si la caméra est trop haute pour la voir.
    let part = (vue_air.cote.w - 1.0) * (1.0 - smoothstep(4.0e3 * corps.a.x, 1.6e4 * corps.a.x, ds));
    if part <= 0.0 {
        return vec2f(1.0);
    }
    // Une prise tous les quinze cents mètres : plus près, le flou des volumes couvre déjà toute la tranche.
    let n = clamp(i32(ceil(ds / (1500.0 * corps.a.x))), 1, PRISES_AIR);
    var somme = vec2f(0.0);
    for (var i = 0; i < n; i++) {
        somme += nuages_dans_l_air(a + d * (ds * (f32(i) + 0.5) / f32(n)), u, mu, ds / f32(n));
    }
    return mix(vec2f(1.0), somme / f32(n), part);
}

// Part de la lumière de cette source que les nuages laissent à l'air en `p` : la lumière directe, puis tout ce qui traverse,
// même en désordre. Relue dans les volumes déjà éclairés, avec un flou à la mesure de la tranche `ds`.
fn nuages_dans_l_air(p: vec3f, u: vec3f, mu: f32, ds: f32) -> vec2f {
    let m = corps.a.x;
    let h = altitude(p);
    if h > PLAFOND {
        return vec2f(1.0);
    }
    // Lue une case plus loin vers la source : l'intérieur d'un nuage ne déborde plus sur l'air clair qui le surmonte.
    let niveau = clamp(log2(max(ds, 1.0e-9) / (62.0 * m)), 0.0, 2.0);
    let pres = relire_vers(p + u * (90.0 * m * exp2(niveau)), u, niveau, max(mu, 0.05));
    var visible = pres.v.r;
    if pres.part < 1.0 {
        let ici = place_lueur(p + u * (1500.0 * m));
        let loin = select(1.0, textureSampleLevel(lueur, lisse, ici.xyz, 0.0).r, ici.w > 0.5);
        visible = mix(loin, visible, pres.part);
    }
    let tau = tau_lueur(visible);
    return vec2f(exp(-tau), lumiere_sous(tau));
}
fn ranger_air(xy: vec2u, z: u32, lumiere: vec3f, brume: vec3f, passe: vec3f) {
    let c = vec3u(xy, z);
    textureStore(ecrire_air, c, vec4f(min(lumiere / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_brume, c, vec4f(min(brume / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_passe, c, vec4f(passe, 1.0));
}
