# Run viewers and format the repository.
set positional-arguments

# Keep formatter installs local; use the same Qt SDK as the demos by default.
qt_bin := env("QT_BIN_DIR", justfile_directory() / ".deps/qt/bin")
export PATH := justfile_directory() / ".deps/formatters/bin" + ":" + qt_bin + ":" + env("PATH")

default:
    @just --list

qt *args:
    cargo run --release --locked -p pc-qt -- "$@"

egui *args:
    cargo run --release --locked -p pc-egui -- "$@"

gpui *args:
    cargo run --release --locked -p pc-gpui -- "$@"

qt_native *args:
    cargo run --release --locked -p pc-qt-native -- "$@"

cxx_qt *args:
    cargo run --release --locked -p pc-cxx-qt -- "$@"

# Build the static browser viewer.
web:
    bash web/build.sh

# Install the local Qt SDK used by Cargo, QML tooling, and the formatters.
qt-setup:
    bash install-qt.sh

# Install pinned formatter CLIs locally. qmlformat comes from the Qt SDK.
fmt-setup:
    cargo install --locked --root .deps/formatters --version 0.65.0 dprint
    cargo install --locked --root .deps/formatters --git https://github.com/wgsl-analyzer/wgsl-analyzer --rev 80733ae34d7b972a45a185df68ca9c2adf5bda5b wgslfmt
    dprint install

# Format every maintained source/config/document format, including this file.
fmt:
    cargo fmt --all
    dprint fmt
    wgslfmt cloud-core/src/shader.wgsl
    just --fmt

# Check the same files without rewriting them.
fmt-check:
    cargo fmt --all --check
    dprint check
    wgslfmt --check cloud-core/src/shader.wgsl
    just --fmt --check
