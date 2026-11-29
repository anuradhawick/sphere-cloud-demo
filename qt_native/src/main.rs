mod picker;
use cloud_core::{scene, Camera, Point, Selection};
use picker::Picker;
use qtbridge::{qobject, QApp};
use std::{
    ffi::{c_void, CString},
    time::Instant,
};

unsafe extern "C" {
    fn pc_native_install(engine: *mut c_void);
    fn pc_native_upload(points: *const Point, count: u32);
    fn pc_native_selection(points: *const Point, count: u32);
    fn pc_native_view(yaw: f32, pitch: f32, diameter: f32);
    fn pc_native_watch(engine: *mut c_void);
    fn pc_native_request_frame();
    fn pc_native_capture(path: *const std::ffi::c_char) -> bool;
}
pub struct Backend {
    points: Vec<Point>,
    picker: Picker,
    selection: Selection,
    initialized: bool,
    prepare_ms: f64,
    upload_ms: f64,
    pick_ms: f64,
    selection_ms: f64,
}
impl Default for Backend {
    fn default() -> Self {
        let now = Instant::now();
        let points = scene();
        let picker = Picker::new(&points);
        Self {
            points,
            picker,
            selection: Selection::default(),
            initialized: false,
            prepare_ms: now.elapsed().as_secs_f64() * 1000.,
            upload_ms: 0.,
            pick_ms: 0.,
            selection_ms: 0.,
        }
    }
}
#[qobject(Singleton)]
impl Backend {
    #[qslot]
    fn initialize(&mut self) -> i32 {
        if !self.initialized {
            let now = Instant::now();
            // Qt copies this input into its own geometry buffer during the call.
            unsafe {
                pc_native_upload(self.points.as_ptr(), self.points.len() as u32);
            }
            self.upload_ms = now.elapsed().as_secs_f64() * 1000.;
            self.initialized = true;
            println!("QT_NATIVE: {} points | generation/grid {:.2} ms | Qt geometry preparation {:.2} ms",self.points.len(),self.prepare_ms,self.upload_ms);
        }
        self.points.len() as i32
    }
    #[qslot]
    fn mode(&self) -> String {
        if std::env::args().any(|arg| arg == "--smoke") {
            "smoke".into()
        } else if std::env::args().any(|arg| arg == "--bench") {
            "bench".into()
        } else {
            "interactive".into()
        }
    }
    #[qslot]
    fn stats(&self) -> String {
        format!("CPU pick {:.3} ms · selection {:.3} ms · data/grid {:.0} ms · Qt geometry preparation {:.0} ms",self.pick_ms,self.selection_ms,self.prepare_ms,self.upload_ms)
    }
    #[qslot]
    fn pick_id(
        &mut self,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        yaw: f64,
        pitch: f64,
        distance: f64,
        pan_x: f64,
        pan_y: f64,
        diameter_mm: f64,
    ) -> i32 {
        let now = Instant::now();
        let camera = Camera {
            yaw: yaw as f32,
            pitch: pitch as f32,
            distance: distance as f32,
            pan_x: pan_x as f32,
            pan_y: pan_y as f32,
        };
        let id = self.picker.pick(
            &self.points,
            &self.selection,
            camera,
            w as f32,
            h as f32,
            x as f32,
            y as f32,
            diameter_mm as f32,
        );
        self.pick_ms = now.elapsed().as_secs_f64() * 1000.;
        id.map(|id| id as i32).unwrap_or(-1)
    }
    #[qslot]
    fn set_view(&self, yaw: f64, pitch: f64, diameter: f64) {
        if yaw.is_finite() && pitch.is_finite() && diameter.is_finite() && diameter > 0. {
            unsafe {
                pc_native_view(yaw as f32, pitch as f32, diameter as f32);
            }
        }
    }
    #[qslot]
    fn describe(&self, id: i32) -> String {
        if id < 0 {
            return String::new();
        }
        self.points
            .get(id as usize)
            .map(|p| {
                format!(
                    "#{}   X {:.1}   Y {:.1}   Z {:.1} mm",
                    id, p.xyz[0], p.xyz[1], p.xyz[2]
                )
            })
            .unwrap_or_default()
    }
    #[qslot]
    fn select_id(&mut self, id: i32, additive: bool) -> i32 {
        let now = Instant::now();
        let id = if id >= 0 && (id as usize) < self.points.len() {
            Some(id as u32)
        } else {
            None
        };
        if !self.selection.apply(id, additive).is_empty() {
            let selected: Vec<Point> = self
                .selection
                .ids()
                .map(|id| self.points[id as usize])
                .collect();
            // Only the selected-point overlay changes; the full cloud stays resident.
            unsafe {
                pc_native_selection(selected.as_ptr(), selected.len() as u32);
            }
        }
        self.selection_ms = now.elapsed().as_secs_f64() * 1000.;
        self.selection.len() as i32
    }
    #[qslot]
    fn request_frame(&self) {
        unsafe {
            pc_native_request_frame();
        }
    }
    #[qslot]
    fn finish(&self, samples: String) {
        if !samples.is_empty() {
            let mut times: Vec<f64> = samples.split(',').filter_map(|v| v.parse().ok()).collect();
            times.sort_by(f64::total_cmp);
            if !times.is_empty() {
                println!("QT_NATIVE presented-frame intervals: median {:.2} ms, p95 {:.2} ms ({} samples, includes Qt presentation/vsync)",times[times.len()/2],times[(times.len()*95/100).min(times.len()-1)],times.len());
            }
        }
        let args: Vec<String> = std::env::args().collect();
        if let Some(path) = args
            .iter()
            .position(|arg| arg == "--capture")
            .and_then(|i| args.get(i + 1))
        {
            let path = CString::new(path.as_str()).expect("Capture path contains a NUL byte");
            if unsafe { pc_native_capture(path.as_ptr()) } {
                println!("QT_NATIVE capture saved");
            } else {
                eprintln!("QT_NATIVE capture failed");
            }
        }
    }
}
fn main() {
    let mut app = QApp::new();
    // QApp owns the engine; the native adapter installs Qt-owned geometry objects.
    let engine = unsafe { app.qml_engine().get_unchecked_mut() as *mut _ as *mut c_void };
    unsafe {
        pc_native_install(engine);
    }
    app.register::<Backend>()
        .load_qml(include_bytes!("Main.qml"));
    unsafe {
        pc_native_watch(engine);
    }
    let exit_code = app.run();
    drop(app);
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
