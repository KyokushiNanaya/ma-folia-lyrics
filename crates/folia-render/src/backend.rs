// Shared graphics backend selection and native fullscreen frame policy.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use wgpu::Backends;
pub use wgpu::PowerPreference;

/// An explicit environment value is authoritative, including an empty/invalid selection.
pub fn candidates(windows: bool, requested: Option<&str>) -> Vec<Backends> {
    match requested {
        Some(value) => vec![Backends::from_comma_list(value)],
        // Vulkan keeps large DirectComposition-free windows presenting on Windows hosts whose DX12
        // composition path stalls when a second transparent window is visible.
        None if windows => vec![Backends::VULKAN, Backends::DX12],
        None => vec![Backends::PRIMARY],
    }
}

/// Selects a nonblocking multi-window presentation mode on Windows.
pub fn nonblocking_present_mode(
    windows: bool,
    backend: wgpu::Backend,
    modes: &[wgpu::PresentMode],
) -> Option<wgpu::PresentMode> {
    if !windows {
        return None;
    }
    match backend {
        wgpu::Backend::Dx12 => modes.contains(&wgpu::PresentMode::Mailbox).then_some(wgpu::PresentMode::Mailbox),
        // Windowed Vulkan on Windows composites through DWM; Immediate avoids FIFO starvation when Mailbox is absent.
        wgpu::Backend::Vulkan => {
            [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Immediate].into_iter().find(|mode| modes.contains(mode))
        }
        _ => None,
    }
}

pub fn configured() -> Vec<Backends> {
    candidates(cfg!(windows), std::env::var("WGPU_BACKEND").ok().as_deref())
}

/// Prefer an eight-bit alpha surface for transparent windows. RGB10A2 offers only four
/// alpha levels, which cannot preserve premultiplied text edges, fades or glass shadows.
pub fn surface_format(formats: &[wgpu::TextureFormat], gamma_correction: bool) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat;
    let preferred = if gamma_correction {
        [TextureFormat::Bgra8UnormSrgb, TextureFormat::Rgba8UnormSrgb]
    } else {
        [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm]
    };
    preferred
        .into_iter()
        .find(|format| formats.contains(format))
        .or_else(|| {
            formats
                .iter()
                .copied()
                .find(|format| format.required_features().is_empty() && format.is_srgb() == gamma_correction)
        })
        .or_else(|| formats.first().copied())
}

static POWER: Mutex<wgpu::PowerPreference> = Mutex::new(wgpu::PowerPreference::HighPerformance);
static ADAPTER_NAME: Mutex<Option<String>> = Mutex::new(None);

/// Sets the saved preference before the first compositor is created. Environment overrides remain authoritative.
pub fn configure_power_preference(preference: wgpu::PowerPreference) {
    *POWER.lock() = preference;
}

pub fn power_preference() -> wgpu::PowerPreference {
    wgpu::PowerPreference::from_env().unwrap_or(*POWER.lock())
}

pub fn power_preference_overridden() -> bool {
    wgpu::PowerPreference::from_env().is_some()
}

pub(crate) fn adapter_ready(name: String) {
    *ADAPTER_NAME.lock() = Some(name);
}

pub fn active_adapter() -> Option<String> {
    ADAPTER_NAME.lock().clone()
}

/// Only hidden or minimized windows qualify. Losing keyboard focus alone keeps rendering live.
pub fn window_hidden() -> bool {
    WINDOW
        .lock()
        .upgrade()
        .is_some_and(|window| window.is_minimized() == Some(true) || window.is_visible() == Some(false))
}

pub fn native_blur_supported() -> bool {
    let Some(window) = WINDOW.lock().upgrade() else { return false };
    #[cfg(windows)]
    return crate::native_frame::backdrop(&window).is_ok();
    #[cfg(target_os = "macos")]
    return true;
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = window;
        false
    }
}

pub fn set_native_blur(enabled: bool) -> std::io::Result<()> {
    let window = WINDOW.lock().upgrade().ok_or_else(|| std::io::Error::other("native window is unavailable"))?;
    #[cfg(windows)]
    return crate::native_frame::set_backdrop(&window, enabled).map_err(std::io::Error::other);
    #[cfg(target_os = "macos")]
    {
        window.set_blur(enabled);
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (window, enabled);
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "native window blur is unavailable"))
    }
}

#[cfg(windows)]
pub fn system_reduced_motion() -> std::io::Result<bool> {
    crate::native_frame::system_reduced_motion()
}

/// Uses the same ordered attempts as the window compositor without creating a window.
pub async fn device() -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    device_with_options(wgpu::BackendOptions::default()).await
}

/// Initializes an independent device with caller-owned backend options and the saved adapter preference.
pub async fn device_with_options(
    backend_options: wgpu::BackendOptions,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), String> {
    let mut errors = Vec::new();
    for backends in configured() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            backend_options: backend_options.clone(),
            ..Default::default()
        });
        let adapter = match instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: power_preference(),
                ..Default::default()
            })
            .await
        {
            Ok(adapter) => adapter,
            Err(err) => {
                errors.push(format!("{backends:?}: {err}"));
                continue;
            }
        };
        match adapter.request_device(&wgpu::DeviceDescriptor::default()).await {
            Ok((device, queue)) => return Ok((adapter, device, queue)),
            Err(err) => errors.push(format!("{backends:?}: {err}")),
        }
    }
    Err(errors.join("; "))
}

// Only a weak native-window handle is shared; winit dispatches native changes to its event loop.
static WINDOW: Mutex<Weak<winit::window::Window>> = Mutex::new(Weak::new());
static WINDOWS: Mutex<Vec<Weak<winit::window::Window>>> = Mutex::new(Vec::new());
static MULTI_WINDOW_MAILBOX: AtomicBool = AtomicBool::new(false);
static DISPLAY_RATE: Mutex<Option<(winit::monitor::MonitorHandle, std::time::Instant, u32)>> = Mutex::new(None);

pub(crate) fn configure_multi_window_mailbox(enabled: bool) {
    MULTI_WINDOW_MAILBOX.store(enabled, Ordering::Relaxed);
}

pub(crate) fn multi_window_nonblocking() -> bool {
    MULTI_WINDOW_MAILBOX.load(Ordering::Relaxed)
        && WINDOWS
            .lock()
            .iter()
            .filter_map(Weak::upgrade)
            .filter(|window| window.is_visible() != Some(false) && window.is_minimized() != Some(true))
            .take(2)
            .count()
            == 2
}

/// Replaces redraw feedback with a monitor-rate clock while native windows share nonblocking presentation.
pub fn multi_window_refresh_rate() -> Option<u32> {
    if !multi_window_nonblocking() {
        return None;
    }
    let monitor = WINDOW.lock().upgrade().and_then(|window| window.current_monitor());
    let Some(monitor) = monitor else { return Some(60) };
    let now = std::time::Instant::now();
    let mut cached = DISPLAY_RATE.lock();
    if let Some((previous, at, rate)) = &*cached
        && previous == &monitor
        && now.saturating_duration_since(*at) < std::time::Duration::from_secs(1)
    {
        return Some(*rate);
    }
    let rate = monitor.refresh_rate_millihertz().filter(|rate| *rate > 1000).map_or(60, |rate| (rate + 500) / 1000);
    *cached = Some((monitor, now, rate));
    Some(rate)
}

/// Resolves a live compositor window without extending its lifetime beyond the operation.
pub fn native_window(raw_id: u64) -> Option<Arc<winit::window::Window>> {
    let mut windows = WINDOWS.lock();
    windows.retain(|window| window.strong_count() > 0);
    windows.iter().filter_map(Weak::upgrade).find(|window| u64::from(window.id()) == raw_id)
}

// Prepared before window creation and read when the compositor receives the native window.
#[cfg(windows)]
static TASKBAR_ICON: Mutex<Option<winit::window::Icon>> = Mutex::new(None);

/// Supplies the Windows taskbar icon before the compositor opens its first surface.
#[cfg(windows)]
pub fn prepare_taskbar_icon(icon: iced::window::Icon) -> Result<(), winit::window::BadIcon> {
    let (rgba, size) = icon.into_raw();
    let icon = winit::window::Icon::from_rgba(rgba, size.width, size.height)?;
    *TASKBAR_ICON.lock() = Some(icon);
    Ok(())
}

pub(crate) fn remember(window: &impl std::any::Any, direct_composition: bool) {
    #[cfg(not(windows))]
    let _ = direct_composition;
    if let Some(window) = (window as &dyn std::any::Any).downcast_ref::<Arc<winit::window::Window>>() {
        let mut primary = WINDOW.lock();
        if primary.upgrade().is_none() {
            *primary = Arc::downgrade(window);
        }
        drop(primary);
        let mut windows = WINDOWS.lock();
        windows.retain(|window| window.strong_count() > 0);
        if !windows.iter().any(|entry| entry.ptr_eq(&Arc::downgrade(window))) {
            windows.push(Arc::downgrade(window));
        }
        drop(windows);
        #[cfg(windows)]
        if let Err(err) = configure_native_frame(window, direct_composition) {
            tracing::error!(error = &err as &dyn std::error::Error, "native frame setup failed");
        }
        #[cfg(windows)]
        if let Some(icon) = TASKBAR_ICON.lock().clone() {
            use winit::platform::windows::WindowExtWindows;
            window.set_taskbar_icon(Some(icon));
        }
    }
}

#[cfg(windows)]
pub use crate::native_frame::Error as NativeFrameError;

/// Configures the non-client message policy for an owned frameless compositor window.
/// DirectComposition hosts also clear the legacy bitmap underneath their swapchain visual.
#[cfg(windows)]
pub fn configure_native_frame(
    window: &winit::window::Window,
    direct_composition: bool,
) -> Result<(), NativeFrameError> {
    if window.is_decorated() {
        return Ok(());
    }
    crate::native_frame::install(window, direct_composition)?;
    tracing::info!(window = ?window.id(), direct_composition, "frameless window procedure installed");
    Ok(())
}

/// Creates the alpha-capable frameless window used by the host compositor.
pub fn window_settings(size: iced::Size, minimum: iced::Size) -> iced::window::Settings {
    #[cfg(windows)]
    let platform_specific = iced::window::settings::PlatformSpecific {
        // The non-client shadow inset makes DWM replace transparent pixels with white.
        undecorated_shadow: false,
        corner_preference: iced::window::settings::platform::CornerPreference::Round,
        ..Default::default()
    };
    #[cfg(not(windows))]
    let platform_specific = iced::window::settings::PlatformSpecific::default();
    iced::window::Settings {
        size,
        min_size: Some(minimum),
        decorations: false,
        transparent: true,
        platform_specific,
        ..Default::default()
    }
}

/// Alpha-capable windows keep the non-client shadow disabled, including after fullscreen.
pub fn fullscreen_frame(fullscreen: bool) {
    #[cfg(windows)]
    if let Some(window) = WINDOW.lock().upgrade() {
        use winit::platform::windows::{CornerPreference, WindowExtWindows};
        window.set_undecorated_shadow(false);
        window.set_corner_preference(if fullscreen { CornerPreference::DoNotRound } else { CornerPreference::Round });
    }
    #[cfg(not(windows))]
    let _ = fullscreen;
}
