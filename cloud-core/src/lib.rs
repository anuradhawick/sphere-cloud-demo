//! Point generation, camera math, and selection semantics shared by all viewers.
//! The optional `gpu` feature adds the custom wgpu renderer used by Qt, egui,
//! and GPUI. The native Qt viewer disables it and renders Qt geometry directly.

mod camera;
#[cfg(feature = "gpu")]
mod cli;
#[cfg(feature = "gpu")]
mod renderer;
mod scene;
mod selection;

pub use camera::Camera;
#[cfg(feature = "gpu")]
pub use cli::cli;
#[cfg(feature = "gpu")]
pub use renderer::{Frame, PointStyle, Renderer};
pub use scene::{scene, Point};
pub use selection::Selection;
