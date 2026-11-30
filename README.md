# Sphere cloud demo

Five Rust desktop viewers for the same 21-million-point scene. `qt`, `egui`, and `gpui` share a wgpu
renderer. `qt_native` and `cxx_qt` render directly with Qt Quick 3D. The `cxx_qt` viewer uses KDAB
CXX-Qt to build the geometry and instance buffers in Rust. All five share the point generator,
camera math, and selection behavior.

![Point cloud preview](assets/preview.png)

## Setup and run

Use Linux x86_64 with a working graphics driver, Rust 1.100 or newer, just 1.57 or newer, a C++17
compiler, and pkg-config. The GPUI build also uses Fontconfig, FreeType, xkbcommon, X11/XCB, and
Wayland development libraries.

For the Qt viewers, run `just qt-setup` once. It installs Qt 6.12.1 under `.deps` and requires
Python 3 with venv and pip support.

From the repository root, run one viewer:

```console
just qt
just egui
just gpui
just qt_native
just cxx_qt
```

Run `just` to list all recipes.

## Browser viewer

[Open the live demo](https://anuradhawick.com/sphere-cloud-demo/)

Install the WebAssembly target with `rustup target add wasm32-unknown-unknown`, then run
`just web`. Serve the output locally with `python3 -m http.server 8000 --directory target/web-site`
and open [localhost:8000](http://localhost:8000) in a WebGPU-capable browser.

The browser draws directly to the canvas and reads a small patch of the GPU picking texture on
pointer input. It uses the same Rust scene, camera, selection behavior, and WGSL as the desktop
wgpu viewers.

Set **Settings → Pages → Source** to **GitHub Actions** in the repository. The Pages workflow
builds pull requests and publishes from `main`.

## Controls

| Action                      | Result                         |
| --------------------------- | ------------------------------ |
| Click a point               | Select only that point         |
| Ctrl-click a point          | Toggle that point in selection |
| Click empty background      | Clear selection                |
| Ctrl-click empty background | Keep selection                 |
| Right-click                 | Open point actions             |
| Left drag                   | Orbit                          |
| Right drag                  | Pan                            |
| Wheel                       | Zoom                           |
| Hover                       | Show XYZ coordinates and ID    |

## Scene and rendering

The scene contains a filled cube, sphere, and cylinder sampled on a 5 mm Cartesian grid. All
20,999,939 points, including interior points, are submitted to the GPU.

The wgpu viewers draw shaded circles and read back colour and picking IDs before displaying the
image. Their displayed render timings include GPU work and readback. The native viewers draw
instanced camera-facing quads, use CPU picking, and display Qt frame statistics. Each full instance
table uses about 1.68 GB of GPU memory. Use equal viewport sizes when comparing responsiveness.

## Formatting

With Qt set up, run `just fmt-setup` once to install the formatter tools. Run `just fmt` to format
the project or `just fmt-check` to check formatting.

## Licence

[GPL v3](LICENSE).
