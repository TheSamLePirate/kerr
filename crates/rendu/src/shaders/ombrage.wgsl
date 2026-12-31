// Calcul de la carte d'ombre des nuages : un trajet par case, du dessous des nuages vers l'astre. Lu avec `terre.wgsl`.
@group(0) @binding(8) var carte_ecrite: texture_storage_3d<rgba16float, write>;
@group(0) @binding(9) var<uniform> plan: Ombrage;

fn demi_cote() -> f32 {
    return select(select(plan.est.w, plan.nord.w, plan.calcul.z > 0.5), plan.large.x, plan.calcul.z > 1.5);
}

// Jusqu'à deux cents kilomètres, bien au-delà des volumes proches : la forme se calcule sur place. Une case y est plus large que bien des
// nuages. Un seul rayon par case, aussi fin que ceux de l'étendue d'avant : il passe ou il ne passe pas, et c'est la moyenne des
// cases qui dit la part de lumière. Moyenner l'épaisseur d'abord noircissait tout le lointain.
@compute @workgroup_size(8, 8, 1)
fn cuire_au_large(@builtin(global_invocation_id) id0: vec3u) {
    let t = textureDimensions(carte_ecrite);
    let id = vec2u(id0.x, id0.y + u32(plan.calcul.y));
    if any(id >= t.xy) {
        return;
    }
    let m = corps.a.x;
    let demi = demi_cote();
    // Un peu au hasard dans la case : sur une grille droite, des rangées de nuages feraient un motif.
    let tire = fract(vec2f(id) * mat2x2f(0.754877666, 0.569840291, 0.569840291, 0.754877666));
    let s = ((vec2f(id) + tire) / vec2f(t.xy) * 2.0 - 1.0) * demi;
    let depart = normalize(plan.haut.xyz + plan.est.xyz * s.x + plan.nord.xyz * s.y) * (1.0 + plan.haut.w * m);
    let u = plan.source.xyz;
    let mu = max(dot(normalize(depart), u), 0.02);
    let largeur = 2.0 * plan.nord.w / f32(t.x);
    let fin = max(largeur, max(plan.calcul.x - plan.haut.w, 500.0) * m / mu / 64.0);
    var tau = 0.0;
    var x = 0.5 * fin;
    var bas = 0.0;
    var haut = 0.0;
    for (var i = 0; i < 96; i++) {
        let p = depart + u * x;
        let h = altitude(p);
        if h > plan.calcul.x || tau > 12.0 {
            break;
        }
        let k = goutte(p, largeur);
        if k.extinction <= 0.0 {
            x += max(k.libre, fin);
            continue;
        }
        bas = select(bas, h, tau <= 0.0);
        // Un pas large ne compte que l'épaisseur du nuage qu'il coupe.
        tau += k.extinction * min(fin, max(k.sommet - k.base, 50.0) * m / mu);
        x += fin;
        haut = altitude(depart + u * x);
    }
    let passe = exp(-tau);
    let ombre = 1.0 - passe;
    textureStore(carte_ecrite, vec3u(id, 0u), vec4f(passe, ombre * bas / PLAFOND, ombre * haut / PLAFOND, lumiere_sous(tau)));
}

@compute @workgroup_size(8, 8, 1)
fn cuire_ombrage(@builtin(global_invocation_id) id0: vec3u) {
    let t = textureDimensions(carte_ecrite);
    let id = vec2u(id0.x, id0.y + u32(plan.calcul.y));
    if any(id >= t.xy) {
        return;
    }
    let m = corps.a.x;
    let demi = demi_cote();
    let s = ((vec2f(id) + 0.5) / vec2f(t.xy) * 2.0 - 1.0) * demi;
    let depart = normalize(plan.haut.xyz + plan.est.xyz * s.x + plan.nord.xyz * s.y) * (1.0 + plan.haut.w * m);
    let u = plan.source.xyz;
    // Le détail plus fin qu'une case se fond dans sa moyenne.
    let largeur = 2.0 * demi / f32(t.x);
    let fin = max(45.0 * m, 0.7 * largeur);
    var tau = 0.0;
    var x = 0.0;
    var pas = fin;
    var bas = 0.0;
    var haut = 0.0;
    for (var i = 0; i < 128; i++) {
        let p = depart + u * x;
        let h = altitude(p);
        if h > plan.calcul.x {
            break;
        }
        let lu = lire_forme(p);
        if lu.garde <= 0.0 {
            // Hors des volumes proches, le grand cache dit le reste.
            let loin = place_lueur(p);
            if loin.w > 0.5 && h < PLAFOND {
                let reste = tau_lueur(textureSampleLevel(lueur, lisse, loin.xyz, 0.0).r);
                if reste > 0.05 {
                    bas = select(bas, h, tau <= 0.0);
                    haut = plan.calcul.x;
                    tau += reste;
                }
            }
            break;
        }
        let k = goutte_lue(p, lu, largeur);
        if k.extinction <= 0.0 {
            x += max(k.libre, fin);
            pas = fin;
            continue;
        }
        bas = select(bas, h, tau <= 0.0);
        tau += k.extinction * pas;
        x += pas;
        haut = altitude(depart + u * x);
        // Au cœur d'un nuage, le détail ne compte plus.
        pas *= select(1.0, 1.4, tau > 4.0);
    }
    let passe = exp(-tau);
    let ombre = 1.0 - passe;
    textureStore(carte_ecrite, vec3u(id, 0u), vec4f(passe, ombre * bas / PLAFOND, ombre * haut / PLAFOND, lumiere_sous(tau)));
}

// Altitude sous laquelle le relief cache l'astre, le long de ce même rayon : celle du plus haut point où il touche le sol. Tout ce
// qui est plus bas sur le rayon est à l'ombre. Un rayon pour quatre cases.
@compute @workgroup_size(8, 8, 1)
fn cuire_cretes(@builtin(global_invocation_id) id0: vec3u) {
    let t = textureDimensions(carte_ecrite);
    let id = 2u * id0.xy + vec2u(0u, u32(plan.calcul.y));
    if any(id >= t.xy) {
        return;
    }
    let m = corps.a.x;
    let demi = demi_cote();
    let s = ((vec2f(id) + 1.0) / vec2f(t.xy) * 2.0 - 1.0) * demi;
    let depart = normalize(plan.haut.xyz + plan.est.xyz * s.x + plan.nord.xyz * s.y) * (1.0 + plan.haut.w * m);
    let u = plan.source.xyz;
    let mu = dot(normalize(depart), u);
    let largeur = 4.0 * demi / f32(t.x);
    var touche = 0.0;
    // Soleil haut, l'ombre d'un sommet reste à son pied. Couché, tout est à l'ombre de la planète, que l'air connaît déjà.
    if mu > 0.01 && mu < 0.8 {
        // D'en haut, en descendant : le premier sol touché est le plus haut. Un rayon rasant va loin avant de perdre de la hauteur.
        var x = (EVEREST - plan.haut.w) * m / mu;
        for (var i = 0; i < 160; i++) {
            let p = depart + u * x;
            let l = length(p);
            let h = l - 1.0;
            if h <= 0.0 {
                break;
            }
            let libre = h - hauteur(p / l, largeur);
            if libre <= 0.0 {
                touche = h;
                break;
            }
            // Aucune pente moyenne ne dépasse un pour deux sur cette distance. Tout près du sol, une case à la fois.
            x -= max(libre / (0.5 + mu), largeur);
        }
    }
    for (var i = 0u; i < 4u; i++) {
        textureStore(carte_ecrite, vec3u(id + vec2u(i & 1u, i >> 1u), 1u), vec4f(touche / m / PLAFOND, 0.0, 0.0, 0.0));
    }
}
