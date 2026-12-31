// Lecture du volume d'air de `aerien.wgsl`, et la forme commune aux deux côtés.

const AZIMUTS = 128u;
const HAUTEURS = 96u;
const PROFONDEURS = 48u;

// Hauteur au-dessus de l'horizon [rad] du cran y. Première moitié : sous l'horizon, du plus bas à l'horizon.
fn hauteur_de(a: Aerien, y: f32) -> f32 {
    let moitie = f32(HAUTEURS / 2u);
    if y < moitie {
        let v = 1.0 - y / (moitie - 1.0);
        return -a.bornes.x * v * v;
    }
    let v = (y - moitie) / (moitie - 1.0);
    return a.bornes.y * v * v;
}
fn cran_de(a: Aerien, e: f32) -> f32 {
    let moitie = f32(HAUTEURS / 2u);
    if e < 0.0 {
        return (moitie - 1.0) * (1.0 - sqrt(min(-e / a.bornes.x, 1.0)));
    }
    return moitie + (moitie - 1.0) * sqrt(min(e / a.bornes.y, 1.0));
}

// Ce qu'un rayon parcourt dans l'air, d'après sa seule hauteur sur l'horizon. Abscisses depuis le point le plus bas.
struct Course {
    camera: f32,
    // 1 - b², sans différence de grands nombres : c'est lui qui place le sol au ras de l'horizon.
    sous: f32,
    debut: f32,
    longueur: f32,
};
fn course(a: Aerien, e: f32) -> Course {
    // Distance à l'horizon.
    let h = a.bornes.z;
    let se = sin(e);
    let ce = cos(e);
    var c: Course;
    c.camera = se - h * ce;
    c.sous = se * se * (1.0 - h * h) - 2.0 * h * se * ce;
    let sortie = sqrt(max(air.bornes.x * air.bornes.x - 1.0 + c.sous, 0.0));
    c.debut = min(max(-sortie, c.camera), sortie);
    c.longueur = select(sortie, -sqrt(max(c.sous, 0.0)), e < 0.0) - c.debut;
    return c;
}
// Part du trajet atteinte au cran w, de 0 à 1. Les crans se serrent près de la caméra, où le relief est tout proche ; et vers
// le sol, où l'air est dense. Sans les premiers, une montagne à cinq kilomètres perdrait sa brume au ras de l'horizon.
fn part_du_trajet(e: f32, w: f32) -> f32 {
    return select(w * w, 0.5 - 0.5 * cos(PI * w), e < 0.0);
}
fn cran_du_trajet(e: f32, part: f32) -> f32 {
    let p = clamp(part, 0.0, 1.0);
    return select(sqrt(p), acos(1.0 - 2.0 * p) / PI, e < 0.0);
}

// Source dont la brume se range à part : le Soleil, puis la Lune quand il n'éclaire plus aucun air visible.
fn source_vive(a: Aerien) -> i32 {
    return select(1, 0, dot(a.haut.xyz, corps.lumieres[0].direction.xyz) > -0.6 || corps.lumieres[1].eclairement.w <= 0.0);
}
