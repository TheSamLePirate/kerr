// Accumulation des nuages : chaque image calcule un point de chaque maille, à tour de rôle. Les précédentes,
// ramenées à leur nouvelle place, comblent les autres et effacent le grain.

struct Reprise {
    // Lignes de la matrice qui rend la place dans l'image d'avant d'une direction prise depuis sa caméra.
    lignes: array<vec4f, 3>,
    // Chemin de la caméra depuis l'image d'avant, espace unité. Calculé en double précision : la différence de deux places
    // sur la planète perdrait ici un tiers de point d'image. w : images déjà réunies.
    o: vec4f,
    // Point de référence de l'image d'avant. z : plus petite part d'un nouveau point, vue arrêtée. w : à quel point les volumes proches et
    // le calcul lointain se partagent l'image, de zéro à un.
    reference: vec4f,
};
@group(2) @binding(0) var volume_demi: texture_2d<f32>;
@group(2) @binding(1) var profondeur: texture_2d<f32>;
@group(2) @binding(2) var histoire: texture_2d<f32>;
@group(2) @binding(3) var<uniform> reprise: Reprise;

// Lecture entre les points sans les adoucir (Catmull et Rom), en cinq prises.
fn lire_histoire(place: vec2f) -> vec4f {
    let t = vec2f(textureDimensions(histoire));
    let c = floor(place - 0.5) + 0.5;
    let f = place - c;
    let a = f * (-0.5 + f * (1.0 - 0.5 * f));
    let b = 1.0 + f * f * (-2.5 + 1.5 * f);
    let d = f * (0.5 + f * (2.0 - 1.5 * f));
    let e = f * f * (-0.5 + 0.5 * f);
    let m = b + d;
    let pm = (c + d / m) / t;
    let pa = (c - 1.0) / t;
    let pe = (c + 2.0) / t;
    var s = textureSampleLevel(histoire, lisse, vec2f(pm.x, pm.y), 0.0) * (m.x * m.y);
    s += textureSampleLevel(histoire, lisse, vec2f(pm.x, pa.y), 0.0) * (m.x * a.y);
    s += textureSampleLevel(histoire, lisse, vec2f(pa.x, pm.y), 0.0) * (a.x * m.y);
    s += textureSampleLevel(histoire, lisse, vec2f(pe.x, pm.y), 0.0) * (e.x * m.y);
    s += textureSampleLevel(histoire, lisse, vec2f(pm.x, pe.y), 0.0) * (m.x * e.y);
    return s / (m.x * m.y + m.x * a.y + a.x * m.y + e.x * m.y + m.x * e.y);
}

// Distance du sol en un point de l'image, ou zéro pour le ciel.
fn sol_en(place: vec2f) -> f32 {
    return textureLoad(sol_vu, vec2i(clamp(place, vec2f(0.0), image.taille.xy - 1.0)), 0).r;
}
// Un rayon arrêté par une crête ne dit rien du ciel d'à côté, ni l'inverse. Les mêler dessinait un escalier le long des
// montagnes dès que la caméra bougeait. Presque nul et non nul : seul de son espèce, un point garde ce qu'il a.
fn accord(ici: f32, voisin: f32) -> f32 {
    if ici <= 0.0 || voisin <= 0.0 {
        return select(1.0e-5, 1.0, ici <= 0.0 && voisin <= 0.0);
    }
    return select(1.0e-5, 1.0, max(ici, voisin) < 1.3 * min(ici, voisin));
}

// Resserrement du noyau quand l'histoire est neuve.
const LARGEUR_JEUNE = 0.25;
const DEBUT = 2.0;
const FIN = 8.0;

@fragment
fn cumuler(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let t = vec2i(textureDimensions(volume_demi));
    // Place dans la grille calculée : ses points tombent sur les demis.
    let q = (place.xy - image.demi.xy) / image.demi.z;
    let ici = vec2i(floor(q));
    var somme = vec4f(0.0);
    var poids = 0.0;
    var m1 = vec4f(0.0);
    var m2 = vec4f(0.0);
    var proche = 1e9;
    var vide = 1e9;
    var plus_pres = 0.0;
    let devant = sol_en(place.xy);
    var comptes = 0.0;
    // Largeur du noyau en points de l'image finale. Plus large il floute, plus étroit il laisse le grain : 1,5 donne le plus
    // petit écart au calcul complet, à un point sur quatre comme à un sur neuf.
    let serre = select(1.5, 3.0, image.demi.z < 1.5) * image.demi.z * image.demi.z;
    // Entre les volumes proches et le calcul lointain, chaque point tire au sort celui qu'il montre. Après une coupe, il n'a que quelques
    // tirages : une trame se voyait deux secondes. D'abord, la moyenne des neuf points calculés alentour ; le détail vient quand
    // l'histoire suffit. Ailleurs, rien à lisser : les nuages y perdraient leur netteté.
    let tours = floor(reprise.o.w / (image.demi.z * image.demi.z));
    let jeune = reprise.reference.w * (1.0 - smoothstep(DEBUT, FIN, tours));
    let large = serre * mix(1.0, LARGEUR_JEUNE, jeune);
    for (var i = 0; i < 9; i++) {
        let k = ici + vec2i(i % 3 - 1, i / 3 - 1);
        let c = clamp(k, vec2i(0), t - 1);
        let v = textureLoad(volume_demi, c, 0);
        let e = vec2f(k) + 0.5 - q;
        let a = accord(devant, sol_en((vec2f(c) + 0.5) * image.demi.z + image.demi.xy));
        let w = exp(-large * dot(e, e)) * a;
        somme += v * w;
        poids += w;
        m1 += v * a;
        m2 += v * v * a;
        comptes += a;
        plus_pres = max(plus_pres, exp(-serre * dot(e, e)) * a);
        let d = textureLoad(profondeur, c, 0).a;
        if d > 0.0 {
            proche = min(proche, d);
        } else if d < 0.0 {
            vide = min(vide, -d);
        }
    }
    let neuf = somme / poids;
    // Sans nuage alentour, l'altitude moyenne des nuages sert de repère.
    proche = select(proche, vide, proche > 1e8);
    if reprise.o.w < 0.5 || proche > 1e8 {
        return neuf;
    }
    let r = rayon(place.xy);
    let p = r.d * proche + reprise.o.xyz;
    let a = vec3f(dot(reprise.lignes[0].xyz, p), dot(reprise.lignes[1].xyz, p), dot(reprise.lignes[2].xyz, p));
    let avant = a.xy / a.z + reprise.reference.xy;
    if a.z <= 0.0 || any(avant < vec2f(0.0)) || any(avant > image.taille.xy) {
        return neuf;
    }
    let bouge = length(avant - place.xy);
    let moyenne = m1 / comptes;
    let ecart = sqrt(max(m2 / comptes - moyenne * moyenne, vec4f(0.0)));
    // Immobile, toute l'histoire est bonne. En mouvement, ce qui sort du voisinage n'est plus vrai.
    let vif = smoothstep(0.02, 0.6, bouge);
    let marge = ecart * mix(6.0, 1.25, vif) + vec4f(moyenne.rgb, 1.0) * (1.0 - vif) + 1e-4;
    // Lumière et transparence reviennent ensemble vers le voisinage. Bornées une à une, une trouée se refermerait sans
    // recevoir de lumière : un point noir.
    let passe = lire_histoire(avant) - moyenne;
    let exces = abs(passe) / marge;
    let vieux = moyenne + passe / max(max(max(exces.r, exces.g), max(exces.b, exces.a)), 1.0);
    // Seul un point calculé ici même corrige vraiment l'histoire. Un voisin ne ferait que l'adoucir.
    // Une histoire courte n'est qu'une moyenne : chaque image y entre à part égale.
    let part = mix(max(1.0 / (max(tours - DEBUT * reprise.reference.w, 0.0) + 1.0), mix(reprise.reference.z, 0.14, vif)) * plus_pres, 1.0 / (reprise.o.w + 1.0), jeune);
    let o = mix(vieux, neuf, part);
    return vec4f(max(o.rgb, vec3f(0.0)), clamp(o.a, 0.0, 1.0));
}
