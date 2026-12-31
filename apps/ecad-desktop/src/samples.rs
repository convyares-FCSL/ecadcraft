//! The window's multisampling: [`WANTED`] samples per pixel where the graphics adapter offers them for the
//! window's formats, so the sheet's lines and filled text have smooth edges on screen; one sample otherwise.
//!
//! The count is chosen before the window opens, because eframe builds its render pass with it: an adapter is
//! requested with the same instance settings and power preference eframe will use, and asked which sample counts
//! it offers for the colour formats a window may get and for the stencil buffer. A failure to get an adapter or a
//! count it doesn't offer gives one sample, logged once; the window still opens. `ECAD_SAMPLES=1` asks for one sample
//! (to compare frame times, or where a driver draws multisampled windows badly).
//!
//! On Windows the adapter is not asked ([`always_offered`]): it takes a second connection to every graphics system there, about
//! half of what a start takes, to hear what is known.
//!
//! This module excludes the canvas pipelines, which `CadApp::set_wgpu_with_samples` builds with the chosen count.

use eframe::egui_wgpu::{WgpuSetup, wgpu};

/// Samples per pixel ECAD asks for.
pub const WANTED: u32 = 4;

/// The environment variable that sets the samples asked for: `1` or `4`.
pub const ENV: &str = "ECAD_SAMPLES";

/// The samples asked for: `value` of [`ENV`] when it is 1 or 4, else [`WANTED`].
pub fn asked(value: Option<&str>) -> u32 {
    match value.map(str::trim) {
        Some("1") => 1,
        Some("4") => 4,
        _ => WANTED,
    }
}

/// The colour formats eframe picks a window's surface format from.
const COLOUR_FORMATS: [wgpu::TextureFormat; 4] =
    [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Bgra8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureFormat::Rgba8UnormSrgb];

/// Whether every adapter eframe can get from `backends` offers [`WANTED`] samples, so that none has to be asked. WebGPU
/// promises them for all the formats a window uses, and with Direct 12 among the backends Windows always has an adapter that
/// keeps that promise, if only the one that draws with the processor.
fn always_offered(windows: bool, backends: wgpu::Backends) -> bool {
    windows && backends.contains(wgpu::Backends::DX12)
}

/// The sample count for a window set up by `setup` with a `stencil` buffer: the samples [`asked`] for when the adapter
/// offers them, or always does ([`always_offered`]), else 1.
pub fn choose(setup: &WgpuSetup, stencil: Option<wgpu::TextureFormat>) -> u32 {
    let wanted = asked(std::env::var(ENV).ok().as_deref());
    if wanted == 1 {
        log::info!("multisampling: {ENV}=1; one sample");
        return 1;
    }
    let WgpuSetup::CreateNew(create) = setup else {
        log::info!("multisampling: the window uses an existing wgpu setup; one sample");
        return 1;
    };
    let d = &create.instance_descriptor;
    if always_offered(cfg!(windows), d.backends) {
        log::info!("multisampling: {wanted} samples per pixel, which every adapter here offers");
        return wanted;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: d.backends,
        flags: d.flags,
        memory_budget_thresholds: d.memory_budget_thresholds,
        backend_options: d.backend_options.clone(),
        display: None,
    });
    let options = wgpu::RequestAdapterOptions {
        power_preference: create.power_preference,
        force_fallback_adapter: false,
        compatible_surface: None,
        ..Default::default()
    };
    let adapter = match pollster::block_on(instance.request_adapter(&options)) {
        Ok(a) => a,
        Err(e) => {
            log::warn!("multisampling: no adapter to ask ({e}); one sample");
            return 1;
        }
    };
    let formats: Vec<wgpu::TextureFormat> = COLOUR_FORMATS.into_iter().chain(stencil).collect();
    let offered = formats.iter().all(|f| adapter.get_texture_format_features(*f).flags.sample_count_supported(wanted));
    let samples = if offered { wanted } else { 1 };
    if samples == wanted {
        log::info!("multisampling: {samples} samples per pixel on {}", adapter.get_info().name);
    } else {
        log::warn!("multisampling: {} doesn't offer {wanted} samples for the window's formats; one sample", adapter.get_info().name);
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::{COLOUR_FORMATS, WANTED, always_offered, asked, wgpu};

    #[test]
    fn no_adapter_is_asked_only_where_each_offers_the_samples() {
        let all = wgpu::Backends::PRIMARY | wgpu::Backends::GL;
        assert!(always_offered(true, all) && always_offered(true, wgpu::Backends::DX12));
        for (windows, backends) in [(false, all), (true, wgpu::Backends::GL), (true, wgpu::Backends::VULKAN), (true, wgpu::Backends::empty())] {
            assert!(!always_offered(windows, backends), "{windows} {backends:?}");
        }
        // What it relies on: the promise covers the window's formats.
        let stencil = eframe::egui_wgpu::depth_format_from_bits(0, crate::window::STENCIL_BITS);
        for f in COLOUR_FORMATS.into_iter().chain(stencil) {
            assert!(f.guaranteed_format_features(wgpu::Features::empty()).flags.sample_count_supported(WANTED), "{f:?}");
        }
    }

    #[test]
    fn the_environment_asks_for_one_or_four_samples_and_anything_else_is_the_default() {
        assert_eq!(asked(Some("1")), 1);
        assert_eq!(asked(Some(" 4 ")), 4);
        for v in [None, Some(""), Some("8"), Some("off")] {
            assert_eq!(asked(v), WANTED, "{v:?}");
        }
    }
}
