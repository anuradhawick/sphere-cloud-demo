//! Shared point generation and GPU rendering for Qt, egui, and GPUI.
//! Frontends handle presentation/input; geometry, camera, shader, picking and
//! selection behavior live here so each UI evaluates the same workload.

mod camera;
mod cli;
mod renderer;
mod scene;

pub use camera::Camera;
pub use cli::cli;
pub use renderer::{Frame, PointStyle, Renderer};
pub use scene::{scene, Point};
