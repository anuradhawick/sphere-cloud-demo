mod backend;
mod geometry;
// Both Qt Quick 3D viewers use the same CPU disk picking implementation.
#[path = "../../qt_native/src/picker.rs"]
mod picker;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::{
    process::ExitCode,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

fn main() -> ExitCode {
    let mut app = QGuiApplication::new();
    cxx_qt::init_qml_module!("PcCxxQt");

    let mut engine = QQmlApplicationEngine::new();
    let loaded = Arc::new(AtomicBool::new(false));
    let connection = engine.pin_mut().on_object_created({
        let loaded = Arc::clone(&loaded);
        move |_, object, _| loaded.store(!object.is_null(), Ordering::Relaxed)
    });
    engine
        .pin_mut()
        .load(&QUrl::from("qrc:/qt/qml/PcCxxQt/src/Main.qml"));
    drop(connection);

    if loaded.load(Ordering::Relaxed) && app.pin_mut().exec() == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
