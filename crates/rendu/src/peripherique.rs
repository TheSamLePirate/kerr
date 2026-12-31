//! Ouverture d'un périphérique, description de ce qui a été réellement choisi, erreurs rendues sans panique.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Attente maximale d'un travail GPU. Au-delà, le périphérique est tenu pour bloqué.
const ATTENTE_MAX: Duration = Duration::from_secs(20);
/// La même quand le processeur dessine à la place d'une carte : des dizaines de secondes n'y sont pas un blocage.
const ATTENTE_LOGICIEL: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adaptateur {
    /// Le matériel le plus rapide.
    Materiel,
    /// Le rendu logiciel du système (WARP sous Windows). Vérifie des résultats, jamais une cadence.
    Logiciel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErreurGpu {
    /// Aucun adaptateur de ce type. Une épreuve non exécutée n'est pas une épreuve réussie.
    AucunAdaptateur(String),
    /// L'adaptateur existe, il lui manque ceci.
    CapacitesManquantes(Vec<String>),
    /// Refus de wgpu ou du pilote : shader invalide, ressource incohérente.
    Validation(String),
    Perdu(String),
    /// Le GPU n'a pas répondu à temps.
    Bloque,
}

impl fmt::Display for ErreurGpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AucunAdaptateur(d) => write!(f, "aucun adaptateur : {d}"),
            Self::CapacitesManquantes(l) => write!(f, "capacités manquantes : {}", l.join(", ")),
            Self::Validation(d) => write!(f, "refus de validation : {d}"),
            Self::Perdu(d) => write!(f, "périphérique perdu : {d}"),
            Self::Bloque => write!(f, "le GPU n'a pas répondu à temps"),
        }
    }
}

/// Ce qui tourne vraiment. À joindre à toute preuve et à toute mesure.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fiche {
    pub nom: String,
    pub api: String,
    pub genre: String,
    pub pilote: String,
    pub logiciel: bool,
    pub horodatages: bool,
    pub texture_max: u32,
    pub tampon_max: u64,
}

impl fmt::Display for Fiche {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let oui = |b| if b { "oui" } else { "non" };
        writeln!(f, "adaptateur   {} ({}, {})", self.nom, self.api, self.genre)?;
        writeln!(
            f,
            "pilote       {}",
            if self.pilote.is_empty() {
                "non communiqué"
            } else {
                &self.pilote
            }
        )?;
        writeln!(f, "logiciel     {}", oui(self.logiciel))?;
        writeln!(f, "horodatages  {}", oui(self.horodatages))?;
        write!(
            f,
            "limites      texture {} px, tampon {} Mio",
            self.texture_max,
            self.tampon_max >> 20
        )
    }
}

pub struct Peripherique {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    fiche: Fiche,
    perte: Arc<Mutex<Option<String>>>,
}

/// Objets graphiques vivants, comptés par le pilote de wgpu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vivants {
    pub textures: isize,
    pub vues: isize,
    pub tampons: isize,
    pub groupes: isize,
    pub programmes: isize,
}

impl Peripherique {
    /// Attend d'abord la fin du travail en cours : une image en vol garde ses copies et ses groupes.
    pub fn vivants(&self) -> Vivants {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let c = self.device.get_internal_counters().hal;
        Vivants {
            textures: c.textures.read(),
            vues: c.texture_views.read(),
            tampons: c.buffers.read(),
            groupes: c.bind_groups.read(),
            programmes: c.render_pipelines.read() + c.compute_pipelines.read() + c.shader_modules.read(),
        }
    }
}

fn api_du_systeme() -> wgpu::Backends {
    wgpu::Backends::METAL | wgpu::Backends::DX12
}

/// Offertes par tous les GPU visés, Apple Silicon et Direct3D 12.
const REQUISES: wgpu::Features =
    wgpu::Features::TEXTURE_COMPRESSION_BC.union(wgpu::Features::TEXTURE_FORMAT_16BIT_NORM);

/// Le socle de WebGPU, et plus d'images lues à la fois : dessiner la Terre en demande trente-trois. Metal et Direct3D 12
/// en offrent au moins cent vingt-huit.
fn socle() -> wgpu::Limits {
    wgpu::Limits {
        max_sampled_textures_per_shader_stage: 40,
        // Deux fois le minimum de la norme : Metal et Direct3D 12 en tiennent 2 048.
        max_texture_array_layers: crate::tuiles::PILE_MAX,
        ..wgpu::Limits::default()
    }
}

/// Ce que le jeu exige, comparé à ce que l'adaptateur offre. Aucun lancer de rayons matériel n'y figure.
fn manques(l: &wgpu::Limits, adapter: &wgpu::Adapter) -> Vec<String> {
    let requis = socle();
    let mut m = Vec::new();
    let mut exiger = |nom: &str, a: u64, r: u64| {
        if a < r {
            m.push(format!("{nom} {a} au lieu de {r}"));
        }
    };
    let (a, r) = (l, &requis);
    exiger(
        "texture 2D",
        a.max_texture_dimension_2d.into(),
        r.max_texture_dimension_2d.into(),
    );
    exiger(
        "liaison de stockage",
        a.max_storage_buffer_binding_size,
        r.max_storage_buffer_binding_size,
    );
    exiger(
        "tampons de stockage par étape",
        a.max_storage_buffers_per_shader_stage.into(),
        r.max_storage_buffers_per_shader_stage.into(),
    );
    exiger(
        "images lues par étape",
        a.max_sampled_textures_per_shader_stage.into(),
        r.max_sampled_textures_per_shader_stage.into(),
    );
    exiger(
        "invocations par groupe",
        a.max_compute_invocations_per_workgroup.into(),
        r.max_compute_invocations_per_workgroup.into(),
    );
    let drapeaux = adapter.get_downlevel_capabilities().flags;
    for (nom, d) in [
        ("calcul", wgpu::DownlevelFlags::COMPUTE_SHADERS),
        ("exécution indirecte", wgpu::DownlevelFlags::INDIRECT_EXECUTION),
    ] {
        if !drapeaux.contains(d) {
            m.push(nom.into());
        }
    }
    for (nom, f) in [
        ("textures en blocs BC", wgpu::Features::TEXTURE_COMPRESSION_BC),
        (
            "textures en seize bits",
            wgpu::Features::TEXTURE_FORMAT_16BIT_NORM,
        ),
    ] {
        if !adapter.features().contains(f) {
            m.push(nom.into());
        }
    }
    let usages = adapter
        .get_texture_format_features(wgpu::TextureFormat::Rgba16Float)
        .allowed_usages;
    if !usages.contains(wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT) {
        m.push("Rgba16Float en écriture".into());
    }
    m
}

impl Peripherique {
    pub fn ouvrir(choix: Adaptateur) -> Result<Self, ErreurGpu> {
        Self::ouvrir_pour(
            choix,
            None::<fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, ErreurGpu>>,
        )
        .map(|(p, _)| p)
    }

    /// `surface` crée la surface de la fenêtre où cet adaptateur devra présenter.
    pub(crate) fn ouvrir_pour(
        choix: Adaptateur,
        surface: Option<impl FnOnce(&wgpu::Instance) -> Result<wgpu::Surface<'static>, ErreurGpu>>,
    ) -> Result<(Self, Option<(wgpu::Surface<'static>, wgpu::SurfaceCapabilities)>), ErreurGpu> {
        // `Instance::new` panique si aucune API n'est compilée pour ce système.
        if (wgpu::Instance::enabled_backend_features() & api_du_systeme()).is_empty() {
            return Err(ErreurGpu::AucunAdaptateur(
                "ni Metal ni Direct3D 12 sur ce système".into(),
            ));
        }
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = api_du_systeme();
        let instance = wgpu::Instance::new(d);
        let surface = surface.map(|f| f(&instance)).transpose()?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: choix == Adaptateur::Logiciel,
            compatible_surface: surface.as_ref(),
            ..Default::default()
        }))
        .map_err(|e| ErreurGpu::AucunAdaptateur(e.to_string()))?;
        let limites = adapter.limits();
        let manques = manques(&limites, &adapter);
        if !manques.is_empty() {
            return Err(ErreurGpu::CapacitesManquantes(manques));
        }
        let horodatages = adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY);
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("kerr"),
            required_limits: socle(),
            required_features: REQUISES
                | if horodatages {
                    wgpu::Features::TIMESTAMP_QUERY
                } else {
                    wgpu::Features::empty()
                },
            ..Default::default()
        }))
        .map_err(|e| ErreurGpu::Validation(e.to_string()))?;

        let perte = Arc::new(Mutex::new(None));
        let p = Arc::clone(&perte);
        device.set_device_lost_callback(move |raison, texte| {
            *p.lock().unwrap_or_else(PoisonError::into_inner) = Some(format!("{raison:?} {texte}"));
        });
        let i = adapter.get_info();
        let fiche = Fiche {
            logiciel: i.device_type == wgpu::DeviceType::Cpu,
            nom: i.name,
            api: format!("{:?}", i.backend),
            genre: format!("{:?}", i.device_type),
            pilote: format!("{} {}", i.driver, i.driver_info).trim().to_owned(),
            horodatages,
            texture_max: limites.max_texture_dimension_2d,
            tampon_max: limites.max_buffer_size,
        };
        let surface = surface.map(|s| {
            let c = s.get_capabilities(&adapter);
            (s, c)
        });
        let p = Self {
            device,
            queue,
            fiche,
            perte,
        };
        Ok((p, surface))
    }

    pub fn fiche(&self) -> &Fiche {
        &self.fiche
    }

    /// Raison de la perte, si le périphérique est perdu.
    pub fn perte(&self) -> Option<String> {
        self.perte.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Après un refus inexpliqué : wgpu n'annonce une perte qu'une fois le travail en cours fini, on le laisse finir.
    pub fn perte_derriere_un_refus(&self) -> Option<String> {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        self.perte()
    }

    /// Exécute `f` et rend la première erreur de validation, de mémoire ou interne au lieu de paniquer.
    pub fn surveiller<T>(&self, f: impl FnOnce() -> T) -> Result<T, ErreurGpu> {
        if let Some(p) = self.perte() {
            return Err(ErreurGpu::Perdu(p));
        }
        let portees = [
            wgpu::ErrorFilter::Internal,
            wgpu::ErrorFilter::OutOfMemory,
            wgpu::ErrorFilter::Validation,
        ]
        .map(|x| self.device.push_error_scope(x));
        let r = f();
        // Les portées se referment dans l'ordre inverse de leur ouverture.
        let mut erreur = None;
        for p in portees.into_iter().rev() {
            erreur = pollster::block_on(p.pop()).or(erreur);
        }
        match (self.perte(), erreur) {
            (Some(p), _) => Err(ErreurGpu::Perdu(p)),
            (None, Some(e)) => Err(ErreurGpu::Validation(e.to_string())),
            (None, None) => Ok(r),
        }
    }

    /// Tampon rempli par la file. L'utilitaire `create_buffer_init` de wgpu panique sur un périphérique perdu.
    pub fn tampon(&self, contenu: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let t = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: contenu.len() as u64,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&t, 0, contenu);
        t
    }

    /// Lecture synchrone, pour les épreuves et l'export. Jamais sur le chemin d'une image.
    pub fn lire(&self, tampon: &wgpu::Buffer) -> Result<Vec<u8>, ErreurGpu> {
        let (envoi, reception) = std::sync::mpsc::channel();
        tampon.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = envoi.send(r);
        });
        let attente = wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(if self.fiche.logiciel {
                ATTENTE_LOGICIEL
            } else {
                ATTENTE_MAX
            }),
        };
        let fini = self.device.poll(attente);
        if let Some(p) = self.perte() {
            return Err(ErreurGpu::Perdu(p));
        }
        fini.map_err(|_| ErreurGpu::Bloque)?;
        match reception.try_recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(ErreurGpu::Validation(e.to_string())),
            Err(_) => return Err(ErreurGpu::Bloque),
        }
        let vue = tampon
            .get_mapped_range(..)
            .map_err(|e| ErreurGpu::Validation(e.to_string()))?;
        let octets = vue.to_vec();
        drop(vue);
        tampon.unmap();
        Ok(octets)
    }

    /// Octets d'une texture non compressée, ligne après ligne. Lecture synchrone, comme [`Self::lire`].
    pub fn lire_image(&self, t: &wgpu::Texture) -> Result<Vec<u8>, ErreurGpu> {
        let (l, h) = (t.width(), t.height());
        let point = t.format().block_copy_size(None).unwrap_or(4);
        let ligne = (l * point).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let tampon = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(ligne) * u64::from(h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut e = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        e.copy_texture_to_buffer(
            t.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &tampon,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(ligne),
                    rows_per_image: None,
                },
            },
            t.size(),
        );
        self.queue.submit([e.finish()]);
        let o = self.lire(&tampon)?;
        Ok(o.chunks_exact(ligne as usize)
            .flat_map(|x| &x[..(l * point) as usize])
            .copied()
            .collect())
    }

    /// Détruit le périphérique, comme le ferait un pilote qui redémarre. Pour les essais de reprise.
    pub fn provoquer_perte(&self) {
        self.device.destroy();
        let _ = self.device.poll(wgpu::PollType::Poll);
    }
}
