// Air autour de la caméra, calculé une fois par image et lu par tous les points : ce que l'air ajoute et ce qu'il laisse
// passer, de la caméra jusqu'à chaque distance. Lu avec `terre.wgsl`.
//
// Un cran par azimut et par hauteur depuis l'horizon. Les crans se serrent vers l'horizon, là où l'air change d'un point à
// l'autre. Une image de l'écran ne ferait pas l'affaire : vue de haut, la
// brume de l'horizon y tient en deux dixièmes de degré.
//
// La lumière des aérosols de la première source se garde à part, sans sa phase : son éclat autour du Soleil reste net.

// Groupe 0 : les groupes 2 et 3 restent libres pour l'ombre des nuages dans l'air.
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
            source += eclat * (direct * (m.molecules * phases[j].x + m.aerosols * phases[j].y) + multiple(1.0 + h, mu) * (m.molecules + m.aerosols));
            if j == premiere {
                source_brume = eclat * direct * m.aerosols;
            }
        }
        let etape = exp(-m.extinction * ds);
        let part = passe * (1.0 - etape) / m.extinction;
        lumiere += source * part;
        brume += source_brume * part;
        passe *= etape;
        ranger_air(id.xy, i, lumiere, brume, passe);
    }
}
fn ranger_air(xy: vec2u, z: u32, lumiere: vec3f, brume: vec3f, passe: vec3f) {
    let c = vec3u(xy, z);
    textureStore(ecrire_air, c, vec4f(min(lumiere / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_brume, c, vec4f(min(brume / UNITE_VOLUME, vec3f(ECRETAGE)), 1.0));
    textureStore(ecrire_passe, c, vec4f(passe, 1.0));
}
