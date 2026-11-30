use crate::{geometry::PointInstances, picker::Picker};
use cloud_core::{scene, Camera, Point, Selection};
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QPointF, QSizeF, QString};
use glam::Vec2;
use std::{pin::Pin, time::Instant};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qpointf.h");
        include!("cxx-qt-lib/qsizef.h");
        include!("cxx-qt-lib/qstring.h");
        type QPointF = cxx_qt_lib::QPointF;
        type QSizeF = cxx_qt_lib::QSizeF;
        include!("pc-cxx-qt/src/geometry.cxxqt.h");
        type QString = cxx_qt_lib::QString;
        type PointInstances = crate::geometry::PointInstances;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type Backend = super::BackendRust;

        #[qinvokable]
        unsafe fn initialize(self: Pin<&mut Backend>, instances: *mut PointInstances) -> i32;
        #[qinvokable]
        fn stats(self: &Backend) -> QString;
        #[qinvokable]
        fn describe(self: &Backend, id: i32) -> QString;
        #[qinvokable]
        unsafe fn select_id(
            self: Pin<&mut Backend>,
            id: i32,
            additive: bool,
            instances: *mut PointInstances,
        ) -> i32;
        #[qinvokable]
        fn pick_id(
            self: Pin<&mut Backend>,
            cursor: &QPointF,
            viewport: &QSizeF,
            orbit: &QPointF,
            distance: f64,
            pan: &QPointF,
            diameter_mm: f64,
        ) -> i32;
    }
}

pub struct BackendRust {
    points: Vec<Point>,
    picker: Picker,
    selection: Selection,
    initialized: bool,
    prepare_ms: f64,
    upload_ms: f64,
    pick_ms: f64,
    selection_ms: f64,
}
impl Default for BackendRust {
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
impl ffi::Backend {
    unsafe fn initialize(mut self: Pin<&mut Self>, instances: *mut PointInstances) -> i32 {
        let Some(instances) = (unsafe { instances.as_mut() }) else {
            return 0;
        };
        let mut state = self.as_mut().rust_mut();
        if !state.initialized {
            let now = Instant::now();
            unsafe { Pin::new_unchecked(instances) }.upload(state.points.iter().copied(), true);
            state.upload_ms = now.elapsed().as_secs_f64() * 1000.;
            state.initialized = true;
            println!(
                "CXX_QT: {} points | generation/grid {:.2} ms | Qt geometry preparation {:.2} ms",
                state.points.len(),
                state.prepare_ms,
                state.upload_ms
            );
        }
        state.points.len() as i32
    }
    fn stats(&self) -> QString {
        format!("CPU pick {:.3} ms · selection {:.3} ms · data/grid {:.0} ms · Qt geometry preparation {:.0} ms",self.pick_ms,self.selection_ms,self.prepare_ms,self.upload_ms).into()
    }
    fn pick_id(
        mut self: Pin<&mut Self>,
        cursor: &QPointF,
        viewport: &QSizeF,
        orbit: &QPointF,
        distance: f64,
        pan: &QPointF,
        diameter_mm: f64,
    ) -> i32 {
        let now = Instant::now();
        let camera = Camera {
            yaw: orbit.x() as f32,
            pitch: orbit.y() as f32,
            distance: distance as f32,
            pan_x: pan.x() as f32,
            pan_y: pan.y() as f32,
        };
        let state = self.as_mut().rust_mut();
        let BackendRust {
            picker,
            points,
            selection,
            pick_ms,
            ..
        } = state.get_mut();
        let id = picker.pick(
            points,
            selection,
            camera,
            Vec2::new(viewport.width() as f32, viewport.height() as f32),
            Vec2::new(cursor.x() as f32, cursor.y() as f32),
            diameter_mm as f32,
        );
        *pick_ms = now.elapsed().as_secs_f64() * 1000.;
        id.map(|id| id as i32).unwrap_or(-1)
    }
    fn describe(&self, id: i32) -> QString {
        if id < 0 {
            return QString::default();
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
            .into()
    }
    unsafe fn select_id(
        mut self: Pin<&mut Self>,
        id: i32,
        additive: bool,
        instances: *mut PointInstances,
    ) -> i32 {
        let Some(instances) = (unsafe { instances.as_mut() }) else {
            return self.selection.len() as i32;
        };
        let mut state = self.as_mut().rust_mut();
        let now = Instant::now();
        let id = if id >= 0 && (id as usize) < state.points.len() {
            Some(id as u32)
        } else {
            None
        };
        if !state.selection.apply(id, additive).is_empty() {
            let selected: Vec<Point> = state
                .selection
                .ids()
                .map(|id| state.points[id as usize])
                .collect();
            // Only the selected-point overlay changes; the full cloud stays resident.
            unsafe { Pin::new_unchecked(instances) }.upload(selected.into_iter(), false);
        }
        state.selection_ms = now.elapsed().as_secs_f64() * 1000.;
        state.selection.len() as i32
    }
}
