// Configures alpha-capable window surfaces while reusing iced's renderer and presentation path.
use iced_wgpu::graphics::{self, color, compositor};
use std::sync::{Arc, Weak};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("window surface creation failed")]
    Surface(#[from] wgpu::CreateSurfaceError),
    #[error("no compatible graphics adapter")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("graphics device creation failed")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("window surface has no supported color format")]
    Format,
}

pub struct Surface {
    pub(crate) raw: Result<Arc<wgpu::Surface<'static>>, wgpu::CreateSurfaceError>,
    pub(crate) window: Weak<winit::window::Window>,
    width: u32,
    height: u32,
    nonblocking_mode: Option<wgpu::PresentMode>,
    present_mode: Option<wgpu::PresentMode>,
    configure_pending: bool,
    pub(crate) presenter: Option<crate::presentation::Presenter>,
    pub(crate) presenter_failed: bool,
}

impl Surface {
    fn presenting(&self) -> bool {
        self.presenter.as_ref().is_some_and(crate::presentation::Presenter::busy)
    }
}

pub(crate) struct Compositor {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    _quality_device: std::sync::Arc<crate::quality::DeviceRegistration>,
    engine: iced_wgpu::Engine,
    settings: iced_wgpu::Settings,
    format: wgpu::TextureFormat,
    alpha: wgpu::CompositeAlphaMode,
}

impl Compositor {
    pub(crate) async fn request(
        settings: iced_wgpu::Settings,
        window: impl compositor::Window,
        shell: graphics::Shell,
    ) -> Result<Self, Error> {
        let mut descriptor = wgpu::InstanceDescriptor { backends: settings.backends, ..Default::default() };
        descriptor.backend_options.dx12.presentation_system = wgpu::wgt::Dx12SwapchainKind::DxgiFromVisual;
        let instance = wgpu::Instance::new(&descriptor);
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: crate::backend::power_preference(),
                force_fallback_adapter: false,
            })
            .await?;
        let capabilities = surface.get_capabilities(&adapter);
        let format =
            crate::backend::surface_format(&capabilities.formats, color::GAMMA_CORRECTION).ok_or(Error::Format)?;
        let alpha = [
            wgpu::CompositeAlphaMode::PreMultiplied,
            wgpu::CompositeAlphaMode::PostMultiplied,
            wgpu::CompositeAlphaMode::Inherit,
        ]
        .into_iter()
        .find(|mode| capabilities.alpha_modes.contains(mode))
        .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        tracing::info!(adapter = ?adapter.get_info(), ?format, ?alpha, "window composition selected");
        crate::backend::adapter_ready(adapter.get_info().name);
        let (device, queue) = request_device(&adapter).await?;
        tracing::info!(features = ?device.features(), limits = ?device.limits(), "graphics device capabilities selected");
        let quality_device = crate::quality::register_device(&adapter, &device, shell.clone());
        let engine = iced_wgpu::Engine::new(&adapter, device.clone(), queue, format, settings.antialiasing, shell);
        let info = adapter.get_info();
        let nonblocking_mode =
            crate::backend::nonblocking_present_mode(cfg!(windows), info.backend, &capabilities.present_modes);
        let nonblocking = nonblocking_mode.is_some() && iced_wgpu::settings::present_mode_from_env().is_none();
        crate::backend::configure_multi_window_mailbox(nonblocking);
        Ok(Self { instance, adapter, device, _quality_device: quality_device, engine, settings, format, alpha })
    }

    pub(crate) fn create_renderer(&self) -> iced_wgpu::Renderer {
        iced_wgpu::Renderer::new(self.engine.clone(), self.settings.default_font, self.settings.default_text_size)
    }

    pub(crate) fn uses_direct_composition(&self) -> bool {
        cfg!(windows) && self.adapter.get_info().backend == wgpu::Backend::Dx12
    }

    pub(crate) fn create_surface(&self, window: impl compositor::Window, width: u32, height: u32) -> Surface {
        let native = (&window as &dyn std::any::Any)
            .downcast_ref::<Arc<winit::window::Window>>()
            .map_or_else(Weak::new, Arc::downgrade);
        let raw = self.instance.create_surface(window).map(Arc::new).inspect_err(|err| {
            tracing::error!(error = err as &dyn std::error::Error, "window surface creation failed");
        });
        let backend = self.adapter.get_info().backend;
        let nonblocking_mode = raw.as_ref().ok().and_then(|surface| {
            crate::backend::nonblocking_present_mode(
                cfg!(windows),
                backend,
                &surface.get_capabilities(&self.adapter).present_modes,
            )
        });
        if raw.is_ok() && nonblocking_mode.is_none() {
            crate::backend::configure_multi_window_mailbox(false);
        }
        let mut surface = Surface {
            raw,
            window: native,
            width,
            height,
            nonblocking_mode,
            present_mode: None,
            configure_pending: true,
            presenter: None,
            presenter_failed: false,
        };
        self.configure_surface(&mut surface, width, height);
        surface
    }

    pub(crate) fn configure_surface(&self, surface: &mut Surface, width: u32, height: u32) {
        surface.width = width;
        surface.height = height;
        surface.configure_pending = true;
        if width == 0 || height == 0 || surface.presenting() {
            return;
        }
        let present_mode = self.present_mode(surface);
        if let Ok(raw) = &surface.raw {
            raw.configure(
                &self.device,
                &wgpu::SurfaceConfiguration {
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    format: self.format,
                    width,
                    height,
                    present_mode,
                    alpha_mode: self.alpha,
                    view_formats: Vec::new(),
                    desired_maximum_frame_latency: 1,
                },
            );
            surface.present_mode = Some(present_mode);
            surface.configure_pending = false;
        }
    }

    pub(crate) fn prepare_present(&self, surface: &mut Surface) -> bool {
        if surface.presenting() || surface.width == 0 || surface.height == 0 {
            return false;
        }
        if surface.nonblocking_mode.is_some()
            && surface.window.strong_count() > 0
            && crate::backend::multi_window_nonblocking()
        {
            if surface.presenter.is_none() && !surface.presenter_failed && surface.raw.is_ok() {
                match crate::presentation::Presenter::new() {
                    Ok(presenter) => surface.presenter = Some(presenter),
                    Err(error) => {
                        surface.presenter_failed = true;
                        tracing::error!(error = &error as &dyn std::error::Error, "native presentation worker failed");
                    }
                }
            }
        } else {
            surface.presenter = None;
        }
        self.sync_present_mode(surface);
        true
    }

    pub(crate) fn sync_present_mode(&self, surface: &mut Surface) {
        if surface.configure_pending || surface.present_mode != Some(self.present_mode(surface)) {
            self.configure_surface(surface, surface.width, surface.height);
        }
    }

    fn present_mode(&self, surface: &Surface) -> wgpu::PresentMode {
        if let Some(mode) = surface.nonblocking_mode
            && surface.window.strong_count() > 0
            && crate::backend::multi_window_nonblocking()
        {
            mode
        } else {
            self.settings.present_mode
        }
    }

    pub(crate) fn information(&self) -> compositor::Information {
        let info = self.adapter.get_info();
        compositor::Information { adapter: info.name, backend: format!("{:?}", info.backend) }
    }
}

async fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), wgpu::RequestDeviceError> {
    let mut descriptor = wgpu::DeviceDescriptor {
        label: Some("ma-folia-lyrics window renderer"),
        required_limits: limits(wgpu::Limits::default()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    };
    match adapter.request_device(&descriptor).await {
        Ok(device) => Ok(device),
        Err(err) => {
            tracing::warn!(error = &err as &dyn std::error::Error, "retrying graphics device with downlevel limits");
            descriptor.required_limits = limits(wgpu::Limits::downlevel_defaults());
            adapter.request_device(&descriptor).await
        }
    }
}

fn limits(limits: wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits { max_bind_groups: 2, max_non_sampler_bindings: 2048, ..limits }
}
