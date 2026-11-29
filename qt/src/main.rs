use cloud_core::{Camera, Frame, PointStyle, Renderer};
use qtbridge::{qobject, QApp};
use std::ffi::c_void;
unsafe extern "C" {
    fn pc_install(engine: *mut c_void);
    fn pc_update(data: *const u8, w: u32, h: u32);
}
pub struct Backend {
    renderer: Renderer,
    frame: Option<Frame>,
}
impl Default for Backend {
    fn default() -> Self {
        Self {
            renderer: Renderer::new(),
            frame: None,
        }
    }
}
#[qobject(Singleton)]
impl Backend {
    #[qslot]
    fn render(
        &mut self,
        w: i32,
        h: i32,
        yaw: f64,
        pitch: f64,
        distance: f64,
        pan_x: f64,
        pan_y: f64,
        min_pixels: f64,
        diameter_mm: f64,
    ) -> String {
        let camera = Camera {
            yaw: yaw as f32,
            pitch: pitch as f32,
            distance: distance as f32,
            pan_x: pan_x as f32,
            pan_y: pan_y as f32,
        };
        self.renderer.set_style(PointStyle {
            min_pixels: min_pixels as f32,
            diameter_mm: diameter_mm as f32,
        });
        let f = self
            .renderer
            .render(camera, w.max(1) as u32, h.max(1) as u32);
        if self.frame.is_none() {
            eprintln!("QT viewport ready: {} points", self.renderer.points.len());
        }
        unsafe {
            pc_update(f.rgba.as_ptr(), f.width, f.height);
        }
        let text = format!(
            "{} points · render/readback {:.2} ms · {} × {} · selection CPU {:.3} ms · {}",
            self.renderer.points.len(),
            f.milliseconds,
            f.width,
            f.height,
            self.renderer.interaction_ms(),
            self.renderer.adapter_name
        );
        self.frame = Some(f);
        text
    }
    #[qslot]
    fn pick_id(&self, x: f64, y: f64, w: f64, h: f64) -> i32 {
        self.frame
            .as_ref()
            .and_then(|f| {
                f.pick(
                    (x / w) as f32 * f.width as f32,
                    (y / h) as f32 * f.height as f32,
                    &self.renderer.points,
                )
            })
            .map(|(id, _)| id as i32)
            .unwrap_or(-1)
    }
    #[qslot]
    fn select_id(&self, id: i32, additive: bool) -> i32 {
        self.renderer
            .select(if id >= 0 { Some(id as u32) } else { None }, additive);
        self.renderer.selected_count() as i32
    }
    #[qslot]
    fn pick(&self, x: f64, y: f64, w: f64, h: f64) -> String {
        self.frame
            .as_ref()
            .map(|f| {
                f.tooltip(
                    (x / w) as f32 * f.width as f32,
                    (y / h) as f32 * f.height as f32,
                    &self.renderer.points,
                )
            })
            .unwrap_or_default()
    }
}
fn main() {
    if cloud_core::cli() {
        return;
    }
    let mut app = QApp::new();
    unsafe {
        let engine = app.qml_engine().get_unchecked_mut() as *mut _ as *mut c_void;
        pc_install(engine);
    }
    app.register::<Backend>()
        .load_qml(include_bytes!("Main.qml"))
        .run();
}
