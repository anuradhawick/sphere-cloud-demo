// Compile the native Qt Quick 3D geometry adapter. No custom shader compiler.
use qtbridge_build_utils::qt_build::QtInstallation;

fn main() {
    let qt = QtInstallation::default();
    let modules = ["Core", "Gui", "Qml", "Quick", "Quick3D"];
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .flag_if_supported("-fPIC")
        .file("src/geometry.cpp");
    qt.configure_builder(&mut build);
    for include in qt.include_dirs(modules, false) {
        build.include(include);
    }
    build.compile("native_cloud_geometry");
    qt.link_modules(modules);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        let lib = qt
            .qt_paths
            .query("QT_INSTALL_LIBS")
            .expect("Qt library path");
        println!("cargo:rustc-link-arg=-Wl,-rpath,{lib}");
    }
    println!("cargo:rerun-if-changed=src/geometry.cpp");
}
