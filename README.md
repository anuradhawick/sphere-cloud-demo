# Sphere cloud demo

Four Rust desktop viewers for Linux, comparing the same point-cloud workload. `qt`, `egui`, and
`gpui` host a shared wgpu renderer. `qt_native` renders directly through Qt Quick 3D geometry and
built-in materials. All four share the point generator, camera math, and selection behavior.

![Point cloud preview](assets/preview.png)

## Run

From the repository root:

```console
cargo run --release --locked -p pc-qt
cargo run --release --locked -p pc-egui
cargo run --release --locked -p pc-gpui
cargo run --release --locked -p pc-qt-native
```

Or use the optional `justfile`, which delegates directly to those Cargo commands:

```console
just qt
just egui
just gpui
just qt_native
```

Build all viewers without running them:

```console
cargo build --release --locked --workspace
```

Cargo builds into the root `target/` directory and uses a single committed `Cargo.lock`. The first
build fetches crates and the pinned Qt Bridge and GPUI git revisions; subsequent builds can use
Cargo's `--offline` flag once dependencies are cached.

## Formatting

Install the pinned formatter tools into the ignored `.deps/formatters` directory:

```console
just fmt-setup
just fmt
just fmt-check
```

Use **just 1.57.0 or newer**. `fmt` runs Cargo/rustfmt for Rust, dprint for Markdown, TOML, JSON and
C++, Qt's `qmlformat` for QML through dprint, `wgslfmt` for the shader, and `just --fmt` for the
justfile. `fmt-check` checks the same formats without rewriting files. Tool and plugin versions are
pinned; rustfmt follows `rust-toolchain.toml`.

Qt **6.12.1** tooling must include `qmlformat` in `qt/.deps/qt/bin`. Set `QT_BIN_DIR` when using
another Qt SDK, for example `QT_BIN_DIR=/opt/Qt/6.12.1/gcc_64/bin just fmt`. The dprint
configuration contains style settings and delegates QML to that binary. `.editorconfig` supplies
whitespace defaults for editors and plain-text files. Cargo maintains `Cargo.lock`; the GPL license
text and binary preview are preserved.

## VS Code QML support

Install the recommended **Qt QML** extension (`theqtcompany.qt-qml`) and open the repository root in
VS Code. The workspace settings enable QML Language Server, add the local SDK's `qt/.deps/qt/qml`
import directory, select the QML formatter, and disable automatic CMake builds for this Cargo
workspace.

If prompted, allow the extension to download QML Language Server. To use an existing Qt 6.8+
language server instead, set `qt-qml.qmlls.customExePath` in your VS Code user settings to its
executable (for example `/usr/lib/qt6/bin/qmlls` on this Linux setup). When using another Qt SDK,
update `qt-qml.qmlls.additionalImportPaths` to its `qml` directory. Run **Qt: Restart QML Language
Server** after changing these settings.

The Rust-registered `pc_qt` and `pc_qt_native` modules currently have no generated `.qmltypes`
metadata, so completion and diagnostics for those application types may be incomplete.

## Requirements and Qt setup

Requires Rust 1.100 or newer for the pinned GPUI commit. `rust-toolchain.toml` selects stable
1.100.1 automatically through rustup. The verified environment is Linux x86_64, a C++17 compiler,
pkg-config, standard Linux desktop development libraries and a working graphics driver. Vulkan is
the backend verified for the common wgpu renderer. GPUI also needs its normal platform dependencies,
including fontconfig, FreeType, xkbcommon, X11/XCB and Wayland development libraries.

Qt requires **Qt 6.10 or newer**, including Qt Base and Declarative development headers (including
private headers), Qt Quick Controls QML modules, Qt Quick Test, qmake and Qt build tools.
`qt_native` additionally needs Qt Quick 3D development headers/libraries and the QtQuick3D QML
module, installed into the same SDK. The default SDK location is `qt/.deps/qt`, which is ignored by
Git. Cargo discovers and links an existing SDK; it does not download or install Qt.

The installer pins **Qt 6.12.1**, the current patch release of the
[latest LTS series, Qt 6.12](https://www.qt.io/blog/qt-6.12.1-released). Install the Linux x86_64
SDK with:

```console
just qt-setup
# Or, without just (also works from another working directory):
bash qt/install-qt.sh
```

The script uses [aqtinstall](https://aqtinstall.readthedocs.io/en/stable/getting_started.html)
**3.3.0** in an isolated Python environment under `qt/.deps/aqt-venv`. It installs the base SDK plus
Quick 3D and Shader Tools, checks private headers, QML modules, `qmlformat`, and `qmlls`, then links
`qt/.deps/qt` to `qt/.deps/sdk/6.12.1/gcc_64`. Keeping the versioned installation in place preserves
aqt's patched SDK paths. All downloaded files are ignored by Git.

Requires Python 3 with venv/pip support (on Ubuntu/Debian, install `python3-venv`), internet access,
and the Linux system dependencies described above. An existing complete Qt 6.12.1 destination is
reused. An incomplete or different SDK is preserved and reported; move it aside before rerunning.
The script also accepts an optional destination: `bash qt/install-qt.sh /path/to/qt`. For a custom
destination, configure the editor's import path and the environment variables below; use
`QT_BIN_DIR=/path/to/qt/bin` for formatting.

`.cargo/config.toml` points `QMAKE`, `QT_PLUGIN_PATH` and `QML_IMPORT_PATH` at that local SDK.
Environment values override these defaults. To use a different complete SDK, for example:

```console
QMAKE=/opt/Qt/6.12.1/gcc_64/bin/qmake6 \
QT_PLUGIN_PATH=/opt/Qt/6.12.1/gcc_64/plugins \
QML_IMPORT_PATH=/opt/Qt/6.12.1/gcc_64/qml \
cargo run --release --locked -p pc-qt
```

Qt's build script embeds the selected SDK's library directory as a Linux runtime search path,
allowing direct `cargo run` without an `LD_LIBRARY_PATH` wrapper. Rebuild after relocating the SDK.

Qt Bridge comes from [qt/qtbridge-rust](https://github.com/qt/qtbridge-rust), pinned in Cargo to
`4a470dbd8322158eedcbf09be8107cb5c60b0afc` (upstream HEAD when prepared). It is **not** a vendored
checkout or a crates.io release. Both `qtbridge` and its build utilities use that revision. To adopt
a future commit, update both `rev` values in the root manifest and regenerate the lockfile.

Qt Bridge itself needs no application build script for Rust/QML registration. `qt/build.rs` remains
solely to compile `qt/src/provider.cpp`, our small `QQuickImageProvider` adapter. The current Qt
Bridge API does not expose that image-provider API. This preserves the existing image presentation
path without introducing encoded images, files or a local server.

## Source layout

```text
Cargo.toml / Cargo.lock          workspace and dependency versions
cloud-core/
  src/scene.rs                  Point layout and solid point generation
  src/camera.rs                 shared perspective/orbit camera
  src/selection.rs              shared replace/toggle/clear semantics
  src/renderer.rs               optional custom GPU pipeline and image/ID readback
  src/cli.rs                    manual rendering/export and benchmarks
  src/shader.wgsl               canonical, thoroughly commented GPU shader
qt/                             Qt Bridge backend, QML UI, image-provider adapter
qt_native/                      Qt Quick 3D geometry/materials and CPU spatial picking
egui/                           egui UI and texture presentation
gpui/                           GPUI UI and Linux platform integration
justfile                        optional Cargo aliases
```

The shared wgpu renderer loads `cloud-core/src/shader.wgsl`. Edit this single file to change
rendering in `qt`, `egui`, and `gpui`. `qt_native` does not use it. The `cloud-core` `gpu` feature
is disabled for a standalone native build, so it does not pull in wgpu, pollster, or the custom
shader.

GPUI and its Linux backend are pinned to Zed upstream commit
`9fa23a0cf0d173f29afc19998b029855ba298326`, rather than the older crates.io release. Both pins are
in the root Cargo.toml. This demo uses `gpui_linux` directly because the cross-platform convenience
crate currently brings a web-only Unicode dependency pin that conflicts with current egui, even when
building on Linux. The native Linux backend supports X11 and Wayland.

Direct registry dependencies were checked against crates.io and updated to current stable releases:

| Dependency             | Version |
| ---------------------- | ------- |
| wgpu (shared renderer) | 30.0.2  |
| eframe / egui          | 0.37.0  |
| glam                   | 0.34.3  |
| pollster               | 1.0.3   |
| bytemuck               | 1.25.2  |
| image                  | 0.25.10 |
| cc                     | 1.12.0  |

`Cargo.lock` also uses the newest transitive versions allowed by upstream requirements. Two patch
versions are held back by exact upstream pins: GPUI requires taffy 0.15.0, and crypto-common
requires generic-array 0.14.7. GPUI also pins its own internal wgpu git revision, independently of
the shared renderer's stable wgpu dependency. These constraints are retained rather than overriding
upstream APIs. Run `cargo update --verbose` to inspect the current dependency resolution.

## Scene

Coordinates and physical sizes are in millimetres, with Y up. All solids use a uniform **5 mm
Cartesian XYZ grid**, including interior samples and boundary grid points.

| Geometry        | Size and position                                       |         Points |
| --------------- | ------------------------------------------------------- | -------------: |
| Filled cube     | 1000 × 1000 × 1000, centred at origin                   |      8,120,601 |
| Filled sphere   | 1200 diameter, centre X=1400                            |      7,236,577 |
| Filled cylinder | 800 diameter × 1400 high, centre X=-1500, ends included |      5,642,761 |
| **Total**       | **No ground plane**                                     | **20,999,939** |

Interior points are uploaded and submitted to the GPU even though depth testing usually hides them
from outside. There is no surface-only substitution, LOD or point subsampling.

In the three wgpu viewers, individual markers are shaded camera-facing **circles**, not sphere
meshes. Default diameter is **1 mm with a minimum of 5 render pixels** so distant points remain
visible and clickable. Both sizes are adjustable. Selected points are yellow and four pixels wider.
The shader simulates rounded lighting while retaining each point centre's depth.

## Controls

| Action                      | Result                                         |
| --------------------------- | ---------------------------------------------- |
| Click a point               | Select only that point                         |
| Ctrl-click a point          | Add/remove it from the selection               |
| Click empty background      | Clear selection                                |
| Ctrl-click empty background | Keep selection                                 |
| Right-click                 | Open point actions: select only, toggle, clear |
| Left drag                   | Orbit without selecting                        |
| Right drag                  | Pan without opening point actions              |
| Wheel                       | Zoom                                           |
| Hover                       | Show original XYZ coordinates and point ID     |

Picking reads a cached, depth-tested integer ID image with a four-render-pixel tolerance for sparse
regions. It targets visible points, not hidden points behind them. The toolbar reports selected
count, CPU selection-update time, and render/readback time.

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

The `just` aliases forward arguments, for example `just egui --bench`. `--smoke` renders one frame
without opening a window. `--bench` additionally reports CPU time to enqueue 1,000 selection flag
toggles; this excludes GPU completion and 1,000 displayed click interactions.

## Native Qt Quick 3D viewer

```console
just qt_native
# Equivalent:
cargo run --release --locked -p pc-qt-native
```

This viewer renders all 20,999,939 points as **instanced camera-facing quads**, with Qt's built-in
`PrincipledMaterial`. Each point uses four shared vertices and two triangles. A single 128×128 RGBA
texture, generated once in memory, supplies the circular alpha mask and hemisphere shading.
`alphaMode: Mask` discards corners without writing depth and keeps surviving pixels opaque; there is
no transparency sorting. No custom WGSL/GLSL, image provider or wgpu is used; Qt internally
generates its material GPU programs.

The instance table holds each point's original 3D position and colour. Orbiting rotates only the
tiny shared quad mesh to face the camera, leaving the full instance table untouched. The cloud
retains perspective and depth occlusion; the markers are shaded disks, with each disk at its
centre's depth, rather than sphere meshes. A second small instance table draws selected points
yellow and 40% larger.

- The default diameter is **1 mm**, with a 5 mm grid spacing. Zoom in to inspect the circular
  markers and gaps. The cube, cylinder and sphere retain every interior point.
- **Min px (at target)** defaults to **0**, preserving the physical diameter and perspective
  scaling. An optional minimum enlarges the shared quad to that size at the orbit target. It does
  not impose a per-point pixel minimum. Large markers overlap and hide the interior.
- Hover/click picking traverses a CPU spatial grid and intersects camera-facing disks front to back.
  A four-pixel fallback tolerance helps pick tiny samples. The analytic circle can differ slightly
  from the filtered 128×128 alpha mask at its edge. It includes larger selected markers.
- Qt's `View3D.renderStats` reports frame/FPS/GPU statistics. GPU time displays `n/a` if the backend
  does not provide timestamps. Enable **Auto orbit** or drag to evaluate active frame rate.

Qt's instance format uses 80 bytes per point: about **1.68 GB** of GPU instance data, plus Qt's CPU
copy and Rust's point/grid data. The full cloud submits roughly **42 million triangles per frame**.
No points are silently dropped. Size/orientation changes update only the two shared quads. Selection
updates only its small instance table. The viewport uses Qt's normal device resolution.

The native manual commands require a desktop/display connection:

```console
just qt_native --smoke
just qt_native --smoke --capture native.png
just qt_native --bench
```

`--smoke` presents three frames and exits. `--capture` optionally saves the Qt-rendered window as
PNG; this explicit export is the only colour readback. `--bench` rotates through 34 presented
frames, skips two warm-up intervals, and reports 32 presented-frame intervals. These include Qt
composition, presentation and vsync, so compare them with native interactivity, not with the other
viewers' offscreen render/readback timings.

## What the comparison measures

The `qt`, `egui`, and `gpui` viewers host the **same custom renderer**. Geometry is uploaded once;
each draw uses four triangle-strip vertices per point and writes RGBA, integer picking IDs and
depth. Selection uploads only changed flags. Render targets and readback buffers are reused until
the viewport changes. Hovering uses cached IDs without redrawing the cloud.

The colour and ID images are read back to CPU memory before framework-specific image presentation.
Qt uses a QQuickImageProvider, egui uses a texture, and GPUI uses a RenderImage. Rendering/readback
blocks the UI while updating. Images are cached until the camera, selection, size or viewport
changes. Rendering is capped at 2560 × 1600 logical pixels and stretched to the available viewport.

Reported render timings include GPU work, blocking colour/ID readback and CPU packing. They exclude
later UI texture upload, compositing, display and interaction latency. The headless benchmark is a
common-renderer baseline, **not a framework ranking**. Compare native responsiveness with one app
open at a time and equal viewport sizes. `qt_native` provides the separate native Qt Quick 3D
geometry path described above; it does not share this render/readback benchmark. None of the three
wgpu presentation paths uses zero-copy GPU interop.

The filled dataset uses a 335,999,024-byte point buffer and an 83,999,756-byte selection flag
buffer. The renderer requests an adequate per-buffer limit and verifies adapter support.

## Licence

The repository's existing [GPL v3 licence](LICENSE) is preserved. Application/shared-crate manifests
declare `GPL-3.0-only`. Third-party dependencies retain their respective licences.
