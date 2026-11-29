# Thin aliases for the Cargo commands documented in README.md.
set positional-arguments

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
