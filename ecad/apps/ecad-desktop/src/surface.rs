//! How the window presents its frames.
//!
//! Follows CADCraft's desktop app (`gpu::surface_config`).

use eframe::egui_wgpu::{SurfaceConfig, wgpu::PresentMode};

/// The environment variable that turns waiting for the display on (`1`) or off (`0`).
pub const VSYNC: &str = "CADCRAFT_VSYNC";

/// The window's surface. The page draws its own crosshair, so every frame the graphics driver holds back shows as the
/// pointer lagging. With `vsync` one frame is queued, but Vulkan raises that to the driver's minimum, two on X11. So
/// without a choice, `low_latency` (Linux and the BSDs) presents without queueing; the compositor still keeps frames
/// whole.
pub fn config(vsync: Option<bool>, low_latency: bool) -> SurfaceConfig {
    let present_mode = if vsync.unwrap_or(!low_latency) { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
    SurfaceConfig { present_mode, desired_maximum_frame_latency: Some(1) }
}
