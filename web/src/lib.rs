use cloud_core::{scene, Camera, Point, Selection};
use std::cell::RefCell;

#[derive(Default)]
struct Viewer {
    points: Vec<Point>,
    camera: Camera,
    camera_uniform: [f32; 20],
    selection: Selection,
    selection_changes: Vec<(u32, u32)>,
}

thread_local! {
    static VIEWER: RefCell<Viewer> = RefCell::new(Viewer::default());
}

#[no_mangle]
pub extern "C" fn point_count() -> u32 {
    VIEWER.with_borrow_mut(|viewer| {
        if viewer.points.is_empty() {
            viewer.points = scene();
        }
        viewer.points.len() as u32
    })
}

#[no_mangle]
pub extern "C" fn point_data() -> *const Point {
    VIEWER.with_borrow(|viewer| viewer.points.as_ptr())
}

#[no_mangle]
pub extern "C" fn reset_view() {
    VIEWER.with_borrow_mut(|viewer| viewer.camera = Camera::default());
}

#[no_mangle]
pub extern "C" fn orbit(dx: f32, dy: f32) {
    VIEWER.with_borrow_mut(|viewer| viewer.camera.orbit(dx, dy));
}

#[no_mangle]
pub extern "C" fn pan(dx: f32, dy: f32, height: f32) {
    VIEWER.with_borrow_mut(|viewer| viewer.camera.pan(dx, dy, height));
}

#[no_mangle]
pub extern "C" fn zoom(delta: f32) {
    VIEWER.with_borrow_mut(|viewer| viewer.camera.zoom(delta));
}

#[no_mangle]
pub extern "C" fn camera_uniform(
    width: u32,
    height: u32,
    min_pixels: f32,
    diameter_mm: f32,
) -> *const f32 {
    VIEWER.with_borrow_mut(|viewer| {
        viewer.camera_uniform[..16]
            .copy_from_slice(&viewer.camera.view_projection(width, height).to_cols_array());
        viewer.camera_uniform[16..].copy_from_slice(&[
            width as f32,
            height as f32,
            min_pixels,
            diameter_mm,
        ]);
        viewer.camera_uniform.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn select_point(encoded_id: u32, additive: u32) -> u32 {
    VIEWER.with_borrow_mut(|viewer| {
        let id = encoded_id
            .checked_sub(1)
            .filter(|&id| (id as usize) < viewer.points.len());
        viewer.selection_changes = viewer.selection.apply(id, additive != 0);
        viewer.selection_changes.len() as u32
    })
}

#[no_mangle]
pub extern "C" fn selection_change(index: u32) -> u32 {
    VIEWER.with_borrow(|viewer| {
        let (id, selected) = viewer.selection_changes[index as usize];
        (id << 1) | selected
    })
}

#[no_mangle]
pub extern "C" fn selected_count() -> u32 {
    VIEWER.with_borrow(|viewer| viewer.selection.len() as u32)
}
