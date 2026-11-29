//! Orbit camera shared by all three frontends.

use glam::{
    camera::rh::{proj::directx::perspective, view::look_at_mat4},
    Mat4, Vec3,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub pan_x: f32,
    pub pan_y: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            yaw: 0.65,
            pitch: 0.4,
            distance: 5400.,
            pan_x: 0.,
            pan_y: 0.,
        }
    }
}
impl Camera {
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.5, 1.5);
    }
    pub fn zoom(&mut self, delta: f32) {
        self.distance = (self.distance * (-delta * 0.0015).exp()).clamp(150., 30000.);
    }
    pub fn pan(&mut self, dx: f32, dy: f32, h: f32) {
        let scale = self.distance * 0.83 / h.max(1.);
        self.pan_x -= dx * scale;
        self.pan_y += dy * scale;
    }
    /// Camera transform with Y-up clip space and a zero-to-one depth range.
    pub fn view_projection(&self, w: u32, h: u32) -> Mat4 {
        let direction = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.cos() * self.pitch.cos(),
        );
        let right = Vec3::new(self.yaw.cos(), 0., -self.yaw.sin());
        let up = direction.cross(right);
        let target = Vec3::new(300., 0., 0.) + right * self.pan_x + up * self.pan_y;
        // wgpu uses Y-up clip space with a [0,1] depth range, matching this projection.
        perspective(45_f32.to_radians(), w as f32 / h as f32, 10., 60000.)
            * look_at_mat4(target + direction * self.distance, target, Vec3::Y)
    }
}
