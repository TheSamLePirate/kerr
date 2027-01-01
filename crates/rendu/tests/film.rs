//! Ce que la caméra dépose en mémoire est ce que l'écran montrait, et elle n'attend jamais.
#![cfg(any(target_os = "macos", windows))]

use std::sync::mpsc::channel;
use std::time::Duration;

use kerr_rendu::film::{Camera, taille};
use kerr_rendu::peripherique::{Adaptateur, Peripherique};

fn ecran(p: &Peripherique, (l, h): (u32, u32), point: impl Fn(u32, u32) -> [u8; 4]) -> wgpu::Texture {
    let t = p.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: l,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let o: Vec<u8> = (0..l * h).flat_map(|i| point(i % l, i / l)).collect();
    p.queue.write_texture(
        t.as_image_copy(),
        &o,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * l),
            rows_per_image: None,
        },
        t.size(),
    );
    t
}

#[test]
fn la_camera_rend_l_ecran_et_n_attend_pas() {
    let p = Peripherique::ouvrir(Adaptateur::Materiel)
        .or_else(|_| Peripherique::ouvrir(Adaptateur::Logiciel))
        .unwrap();
    let attendre = || p.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();

    // À taille égale, chaque point est le même. Largeur sans rapport avec le bourrage des rangées.
    let point = |x: u32, y: u32| {
        [
            (x * 7 % 256) as u8,
            (y * 5 % 256) as u8,
            ((x + y) % 256) as u8,
            255,
        ]
    };
    let t = ecran(&p, (150, 90), point);
    let (vers, recu) = channel();
    let c = Camera::new(&p, &t, taille((150, 90), 1080), vers).unwrap();
    assert!(c.prendre(&p, &t, Duration::from_millis(5)));
    attendre();
    let i = recu.try_recv().unwrap();
    assert_eq!(i.instant, Duration::from_millis(5));
    i.lire(|o| {
        for y in 0..90 {
            for x in 0..150 {
                let k = y as usize * i.pas + 4 * x as usize;
                assert_eq!(o[k..k + 4], point(x, y), "{x}, {y}");
            }
        }
    })
    .unwrap();

    // Quatre images en attente : la cinquième manque. Une lâchée, une de plus.
    drop(i);
    assert_eq!(
        (0..5)
            .map(|n| c.prendre(&p, &t, Duration::from_millis(n)))
            .filter(|o| *o)
            .count(),
        4
    );
    attendre();
    drop(recu.try_recv().unwrap());
    assert!(c.prendre(&p, &t, Duration::from_millis(9)));

    // Deux fois plus petite : un damier d'un point devient un gris uni, sans motif.
    let damier = ecran(&p, (256, 128), |x, y| [if (x + y) % 2 == 0 { 255 } else { 0 }; 4]);
    assert!(!c.convient(&damier) && c.convient(&t));
    let (vers, recu) = channel();
    let c = Camera::new(&p, &damier, taille((256, 128), 64), vers).unwrap();
    assert!(c.prendre(&p, &damier, Duration::ZERO));
    attendre();
    let i = recu.try_recv().unwrap();
    i.lire(|o| {
        for y in 1..63 {
            for x in 1..127 {
                let v = o[y * i.pas + 4 * x];
                assert!((126..=129).contains(&v), "{v} en {x}, {y}");
            }
        }
    })
    .unwrap();
}
