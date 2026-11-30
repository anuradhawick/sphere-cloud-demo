use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(QmlModule::new("PcCxxQt").qml_files(["src/Main.qml"]))
        .qt_module("Quick3D")
        .files(["src/backend.rs", "src/geometry.rs"])
        .build();

    // Resolve the repository's local Qt SDK when launching the binary on Linux.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let qmake = std::env::var_os("QMAKE").unwrap_or_else(|| "qmake6".into());
        let output = std::process::Command::new(qmake)
            .args(["-query", "QT_INSTALL_LIBS"])
            .output()
            .expect("run qmake to locate Qt libraries");
        assert!(
            output.status.success(),
            "qmake could not locate Qt libraries"
        );
        let lib = String::from_utf8(output.stdout).expect("Qt library path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", lib.trim());
    }
}
