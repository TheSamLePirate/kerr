//! Surface d'une fenêtre : configuration, images à présenter, pertes et retours.

use crate::peripherique::{Adaptateur, ErreurGpu, Peripherique};

pub struct Surface {
    surface: wgpu::Surface<'static>,
    reglages: wgpu::SurfaceConfiguration,
}

/// Ce que la fenêtre rend quand on lui demande où dessiner.
pub enum Prise {
    Image(ImageFenetre),
    /// Fenêtre cachée, ou image pas encore libre : rien à dessiner cette fois.
    Rien,
    /// La surface a changé : elle vient d'être reconfigurée, redemander.
    Refaire,
}

pub struct ImageFenetre {
    texture: wgpu::SurfaceTexture,
    pub vue: wgpu::TextureView,
}

impl ImageFenetre {
    pub fn presenter(self, p: &Peripherique) {
        p.queue.present(self.texture);
    }
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture.texture
    }
}

impl Surface {
    /// Ouvre le périphérique capable de présenter dans cette fenêtre, et sa surface. `avance` : images préparées
    /// d'avance au plus. Chacune ajoute du retard entre la main et l'image.
    pub fn ouvrir(
        fenetre: impl Into<wgpu::SurfaceTarget<'static>>,
        choix: Adaptateur,
        (largeur, hauteur): (u32, u32),
        avance: u32,
    ) -> Result<(Peripherique, Self), ErreurGpu> {
        let cible = fenetre.into();
        let creer = |i: &wgpu::Instance| {
            i.create_surface(cible)
                .map_err(|e| ErreurGpu::Validation(e.to_string()))
        };
        let (p, s) = Peripherique::ouvrir_pour(choix, Some(creer))?;
        let Some((surface, c)) = s else {
            return Err(ErreurGpu::Validation("surface non créée".into()));
        };
        // Codage sRGB fait par le programme de sortie, avec son bruit : un format qui recoderait les fausserait.
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|f| c.formats.contains(f))
            .ok_or_else(|| ErreurGpu::CapacitesManquantes(vec!["surface en huit bits non codée".into()]))?;
        let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
        if c.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            usage |= wgpu::TextureUsages::COPY_SRC;
        }
        let s = Self {
            surface,
            reglages: wgpu::SurfaceConfiguration {
                usage,
                format,
                color_space: wgpu::SurfaceColorSpace::Srgb,
                width: largeur.max(1),
                height: hauteur.max(1),
                present_mode: wgpu::PresentMode::AutoVsync,
                desired_maximum_frame_latency: avance,
                alpha_mode: wgpu::CompositeAlphaMode::Auto,
                view_formats: vec![],
            },
        };
        s.configurer(&p)?;
        Ok((p, s))
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.reglages.format
    }
    pub fn taille(&self) -> (u32, u32) {
        (self.reglages.width, self.reglages.height)
    }

    fn configurer(&self, p: &Peripherique) -> Result<(), ErreurGpu> {
        p.surveiller(|| self.surface.configure(&p.device, &self.reglages))
    }

    /// Nouvelle taille de la fenêtre. Une fenêtre réduite à rien garde l'ancienne.
    pub fn redimensionner(
        &mut self,
        p: &Peripherique,
        (largeur, hauteur): (u32, u32),
    ) -> Result<(), ErreurGpu> {
        if largeur == 0 || hauteur == 0 || self.taille() == (largeur, hauteur) {
            return Ok(());
        }
        (self.reglages.width, self.reglages.height) = (largeur, hauteur);
        self.configurer(p)
    }

    pub fn prendre(&self, p: &Peripherique) -> Result<Prise, ErreurGpu> {
        use wgpu::CurrentSurfaceTexture as C;
        Ok(match self.surface.get_current_texture() {
            C::Success(texture) | C::Suboptimal(texture) => Prise::Image(ImageFenetre {
                vue: texture
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default()),
                texture,
            }),
            C::Timeout | C::Occluded => Prise::Rien,
            C::Outdated | C::Lost => {
                self.configurer(p)?;
                Prise::Refaire
            }
            // Un périphérique perdu refuse aussi l'image : c'est une perte, dont on se relève.
            C::Validation => {
                return Err(p.perte_derriere_un_refus().map_or_else(
                    || ErreurGpu::Validation("image de fenêtre refusée".into()),
                    ErreurGpu::Perdu,
                ));
            }
        })
    }
}
