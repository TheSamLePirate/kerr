//! Images montrées à qui lit l'examen : le défaut encadré et grossi, ou deux versions et leur écart.

use std::path::Path;

use kerr_suite::examen::Zone;

/// Image en rouge, vert, bleu, huit bits.
#[derive(Clone)]
pub struct Vue {
    pub taille: (usize, usize),
    pub points: Vec<[u8; 3]>,
}

/// Couleur du cadre : absente d'une Terre, d'une Lune et d'un ciel.
const CADRE: [u8; 3] = [255, 0, 200];

impl Vue {
    pub fn lire(f: &Path) -> Option<Self> {
        let d = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(f).ok()?));
        let mut l = d.read_info().ok()?;
        let mut o = vec![0; l.output_buffer_size()?];
        let i = l.next_frame(&mut o).ok()?;
        (i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight).then(|| Self {
            taille: (i.width as usize, i.height as usize),
            points: o.as_chunks::<4>().0.iter().map(|p| [p[0], p[1], p[2]]).collect(),
        })
    }

    pub fn ecrire(&self, f: &Path) -> crate::Resultat<()> {
        let mut o = Vec::new();
        let mut e = png::Encoder::new(&mut o, self.taille.0 as u32, self.taille.1 as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut w = e.write_header()?;
        w.write_image_data(self.points.as_flattened())?;
        w.finish()?;
        Ok(std::fs::write(f, o)?)
    }

    fn vide(taille: (usize, usize)) -> Self {
        Self {
            taille,
            points: vec![[0; 3]; taille.0 * taille.1],
        }
    }

    fn poser(&mut self, autre: &Self, (x, y): (usize, usize)) {
        for v in 0..autre.taille.1.min(self.taille.1.saturating_sub(y)) {
            for u in 0..autre.taille.0.min(self.taille.0.saturating_sub(x)) {
                self.points[(y + v) * self.taille.0 + x + u] = autre.points[v * autre.taille.0 + u];
            }
        }
    }

    fn encadrer(&mut self, (x, y, l, h): Zone) {
        let (tl, th) = self.taille;
        let (x1, y1) = ((x + l).min(tl - 1), (y + h).min(th - 1));
        for v in y.saturating_sub(2)..=(y1 + 1).min(th - 1) {
            for u in x.saturating_sub(2)..=(x1 + 1).min(tl - 1) {
                if u < x || u >= x1 || v < y || v >= y1 {
                    self.points[v * tl + u] = CADRE;
                }
            }
        }
    }
}

/// Le défaut encadré. `calculee` : taille des canaux, où la zone est comptée.
pub fn defaut(vue: &Vue, zone: Option<Zone>, calculee: Option<(usize, usize)>) -> Vue {
    let mut o = vue.clone();
    if let (Some((x, y, l, h)), Some((cl, ch))) = (zone, calculee) {
        let (kx, ky) = (vue.taille.0 as f64 / cl as f64, vue.taille.1 as f64 / ch as f64);
        let k = |v: usize, k: f64| (v as f64 * k) as usize;
        o.encadrer((k(x, kx), k(y, ky), k(l, kx), k(h, ky)));
    }
    o
}

/// La première, la seconde, puis leur écart grossi huit fois.
pub fn cote_a_cote(a: &Vue, b: &Vue) -> Vue {
    let (l, h) = a.taille;
    let mut o = Vue::vide((3 * l + 8, h));
    o.poser(a, (0, 0));
    o.poser(b, (l + 4, 0));
    if a.taille == b.taille {
        let ecart = Vue {
            taille: a.taille,
            points: a
                .points
                .iter()
                .zip(&b.points)
                .map(|(p, q)| [0, 1, 2].map(|k| p[k].abs_diff(q[k]).saturating_mul(8)))
                .collect(),
        };
        o.poser(&ecart, (2 * l + 8, 0));
    }
    o
}
