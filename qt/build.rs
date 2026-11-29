// QtBridge handles the Rust/QML bindings itself. This script only compiles
// our QQuickImageProvider adapter, which the current QtBridge API does not expose.
use qtbridge_build_utils::qt_build::QtInstallation;

fn main() {
    let qt = QtInstallation::default();
    let modules = ["Core", "Gui", "Qml", "Quick"];
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .flag_if_supported("-fPIC")
        .file("src/provider.cpp");
    qt.configure_builder(&mut build);
    for include in qt.include_dirs(modules, false) {
        build.include(include);
    }
    build.compile("cloud_provider");
    qt.link_modules(modules);
    // Let direct `cargo run` locate the selected SDK without a shell wrapper.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let libraries = qt
            .qt_paths
            .query("QT_INSTALL_LIBS")
            .expect("Qt library path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{libraries}");
    }
    println!("cargo:rerun-if-changed=src/provider.cpp");
}
