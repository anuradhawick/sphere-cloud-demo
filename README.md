# Sphere cloud demo

Three Rust desktop viewers for Linux, comparing Qt Bridge, egui and GPUI while hosting the same point-cloud workload. They share one point generator, camera, wgpu renderer, shader, picking implementation and selection state.

![Point cloud preview](assets/preview.png)

## Run

From the repository root:

```console
cargo run --release --locked -p pc-qt
cargo run --release --locked -p pc-egui
cargo run --release --locked -p pc-gpui
```

Or use the optional `justfile`, which delegates directly to those Cargo commands:

```console
just qt
just egui
just gpui
```

Build all viewers without running them:

```console
cargo build --release --locked --workspace
```

Cargo builds into the root `target/` directory and uses a single committed `Cargo.lock`. The first build fetches crates and the pinned Qt Bridge and GPUI git revisions; subsequent builds can use Cargo's `--offline` flag once dependencies are cached.

## Requirements and Qt setup

Requires Rust 1.100 or newer for the pinned GPUI commit. `rust-toolchain.toml` selects stable 1.100.1 automatically through rustup. The verified environment is Linux x86_64, a C++17 compiler, pkg-config, standard Linux desktop development libraries and a working graphics driver. Vulkan is the backend verified for the common wgpu renderer. GPUI also needs its normal platform dependencies, including fontconfig, FreeType, xkbcommon, X11/XCB and Wayland development libraries.

Qt requires **Qt 6.10 or newer**, including Qt Base and Declarative development headers (including private headers), Qt Quick Controls QML modules, Qt Quick Test, qmake and Qt build tools. The default SDK location is `qt/.deps/qt`, which is ignored by Git. Install a complete SDK there or configure another location as shown below.

`.cargo/config.toml` points `QMAKE`, `QT_PLUGIN_PATH` and `QML_IMPORT_PATH` at that local SDK. Environment values override these defaults. To use a different complete SDK, for example:

```console
QMAKE=/opt/Qt/6.10.2/gcc_64/bin/qmake6 \
QT_PLUGIN_PATH=/opt/Qt/6.10.2/gcc_64/plugins \
QML_IMPORT_PATH=/opt/Qt/6.10.2/gcc_64/qml \
cargo run --release --locked -p pc-qt
```

Qt's build script embeds the selected SDK's library directory as a Linux runtime search path, allowing direct `cargo run` without an `LD_LIBRARY_PATH` wrapper. Rebuild after relocating the SDK.

Qt Bridge comes from [qt/qtbridge-rust](https://github.com/qt/qtbridge-rust), pinned in Cargo to `4a470dbd8322158eedcbf09be8107cb5c60b0afc` (upstream HEAD when prepared). It is **not** a vendored checkout or a crates.io release. Both `qtbridge` and its build utilities use that revision. To adopt a future commit, update both `rev` values in the root manifest and regenerate the lockfile.

Qt Bridge itself needs no application build script for Rust/QML registration. `qt/build.rs` remains solely to compile `qt/src/provider.cpp`, our small `QQuickImageProvider` adapter. The current Qt Bridge API does not expose that image-provider API. This preserves the existing image presentation path without introducing encoded images, files or a local server.

## Source layout

```text
Cargo.toml / Cargo.lock          workspace and dependency versions
cloud-core/
  src/scene.rs                  Point layout and solid point generation
  src/camera.rs                 shared perspective/orbit camera
  src/renderer.rs               GPU pipeline, image/ID readback, picking, selection
  src/cli.rs                    manual rendering/export and benchmarks
  src/shader.wgsl               canonical, thoroughly commented GPU shader
qt/                             Qt Bridge backend, QML UI, image-provider adapter
egui/                           egui UI and texture presentation
gpui/                           GPUI UI and Linux platform integration
justfile                        optional Cargo aliases
```

The shared renderer loads `cloud-core/src/shader.wgsl`. Edit this single file to change point rendering for all three viewers.

GPUI and its Linux backend are pinned to Zed upstream commit `9fa23a0cf0d173f29afc19998b029855ba298326`, rather than the older crates.io release. Both pins are in the root Cargo.toml. This demo uses `gpui_linux` directly because the cross-platform convenience crate currently brings a web-only Unicode dependency pin that conflicts with current egui, even when building on Linux. The native Linux backend supports X11 and Wayland.

Direct registry dependencies were checked against crates.io and updated to current stable releases:

| Dependency | Version |
| --- | --- |
| wgpu (shared renderer) | 30.0.2 |
| eframe / egui | 0.37.0 |
| glam | 0.34.3 |
| pollster | 1.0.3 |
| bytemuck | 1.25.2 |
| image | 0.25.10 |
| cc | 1.12.0 |

`Cargo.lock` also uses the newest transitive versions allowed by upstream requirements. Two patch versions are held back by exact upstream pins: GPUI requires taffy 0.15.0, and crypto-common requires generic-array 0.14.7. GPUI also pins its own internal wgpu git revision, independently of the shared renderer's stable wgpu dependency. These constraints are retained rather than overriding upstream APIs. Run `cargo update --verbose` to inspect the current dependency resolution.

## Scene

Coordinates and physical sizes are in millimetres, with Y up. All solids use a uniform **5 mm Cartesian XYZ grid**, including interior samples and boundary grid points.

| Geometry | Size and position | Points |
| --- | --- | ---: |
| Filled cube | 1000 × 1000 × 1000, centred at origin | 8,120,601 |
| Filled sphere | 1200 diameter, centre X=1400 | 7,236,577 |
| Filled cylinder | 800 diameter × 1400 high, centre X=-1500, ends included | 5,642,761 |
| **Total** | **No ground plane** | **20,999,939** |

Interior points are uploaded and submitted to the GPU even though depth testing usually hides them from outside. There is no surface-only substitution, LOD or point subsampling.

Individual markers are shaded camera-facing **circles**, not sphere meshes. Default diameter is **1 mm with a minimum of 5 render pixels** so distant points remain visible and clickable. Both sizes are adjustable. Selected points are yellow and four pixels wider. The shader simulates rounded lighting while retaining each point centre's depth.

## Controls

| Action | Result |
| --- | --- |
| Click a point | Select only that point |
| Ctrl-click a point | Add/remove it from the selection |
| Click empty background | Clear selection |
| Ctrl-click empty background | Keep selection |
| Right-click | Open point actions: select only, toggle, clear |
| Left drag | Orbit without selecting |
| Right drag | Pan without opening point actions |
| Wheel | Zoom |
| Hover | Show original XYZ coordinates and point ID |

Picking reads a cached, depth-tested integer ID image with a four-render-pixel tolerance for sparse regions. It targets visible points, not hidden points behind them. The toolbar reports selected count, CPU selection-update time, and render/readback time.

## Manual performance commands

Render one frame without opening a window:

```console
cargo run --release --locked -p pc-egui -- --smoke
```

Export the initial view as a PPM image:

```console
cargo run --release --locked -p pc-egui -- --smoke --ppm preview.ppm
```

Measure 32 deterministic 1200 × 800 camera views, excluding two warm-up frames:

```console
cargo run --release --locked -p pc-qt -- --bench
cargo run --release --locked -p pc-egui -- --bench
cargo run --release --locked -p pc-gpui -- --bench
```

Compare point footprints:

```console
cargo run --release --locked -p pc-egui -- --bench --point-px 1
cargo run --release --locked -p pc-egui -- --bench --point-px 15
```

The `just` aliases forward arguments, for example `just egui --bench`. `--smoke` renders one frame without opening a window. `--bench` additionally reports CPU time to enqueue 1,000 selection flag toggles; this excludes GPU completion and 1,000 displayed click interactions.

## What the comparison measures

Each framework hosts the **same renderer**. Geometry is uploaded once; each draw uses four triangle-strip vertices per point and writes RGBA, integer picking IDs and depth. Selection uploads only changed flags. Render targets and readback buffers are reused until the viewport changes. Hovering uses cached IDs without redrawing the cloud.

The colour and ID images are read back to CPU memory before framework-specific image presentation. Qt uses a QQuickImageProvider, egui uses a texture, and GPUI uses a RenderImage. Rendering/readback blocks the UI while updating. Images are cached until the camera, selection, size or viewport changes. Rendering is capped at 2560 × 1600 logical pixels and stretched to the available viewport.

Reported render timings include GPU work, blocking colour/ID readback and CPU packing. They exclude later UI texture upload, compositing, display and interaction latency. The headless benchmark is a common-renderer baseline, **not a framework ranking**. Compare native responsiveness with one app open at a time and equal viewport sizes. This does not evaluate native Qt Quick 3D geometry rendering or zero-copy GPU interop.

The filled dataset uses a 335,999,024-byte point buffer and an 83,999,756-byte selection flag buffer. The renderer requests an adequate per-buffer limit and verifies adapter support.

## Licence

The repository's existing [GPL v3 licence](LICENSE) is preserved. Application/shared-crate manifests declare `GPL-3.0-only`. Third-party dependencies retain their respective licences.
