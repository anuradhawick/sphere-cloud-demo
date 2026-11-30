// Shared GPU program for the Qt, egui, and GPUI viewers.
//
// DATA FLOW
//   scene.rs creates the XYZ positions and colours in millimetres.
//   renderer.rs uploads them once, then submits one instanced draw:
//       draw(vertices = 0..4, instances = 0..point_count)
//   This vertex shader creates four corners around each projected point.
//   The GPU rasterizes those corners as two triangles (a triangle strip).
//   The fragment shader removes the square's corners, shades the remaining
//   disk, and writes both its visible colour and its hidden picking ID.
//
// WGSL notation used below:
//   f32 / u32             32-bit float / unsigned integer
//   vecN / mat4x4         N-component vector / 4-by-4 matrix
//   @vertex / @fragment   entry points for the two GPU pipeline stages
//   @builtin(...)        values supplied to, or interpreted by, the GPU
//   @location(N)         numbered input/output channels for vertex attributes
//                        and stage-to-stage data; each stage has its own scope
//   @group / @binding    address of a resource supplied by the Rust renderer
//
// These are opaque, camera-facing disks with sphere-like lighting. They do not
// create sphere meshes or curved surface depth. The large cube/sphere/cylinder
// in the scene are actual 3D volumes of points; that is separate from how an
// individual point is drawn here.

// One uniform buffer, shared by every instance. renderer.rs writes exactly
// this 80-byte layout, in column-major matrix order:
//   byte  0: view_projection  16 floats (64 bytes)
//   byte 64: viewport_size    width and height in render pixels (8 bytes)
//   byte 72: min_diameter_px  minimum visible diameter (4 bytes)
//   byte 76: diameter_mm      requested world-space diameter (4 bytes)
// Keep field order/types in sync with Renderer::render when changing this.
struct Camera {
    view_projection: mat4x4<f32>,
    viewport_size: vec2<f32>,
    min_diameter_px: f32,
    diameter_mm: f32,
}
@group(0) @binding(0)
var<uniform> camera: Camera;

// Perspective focal scale: 1 / (2 * tan(vertical_FOV / 2)). camera.rs currently
// uses a 45-degree vertical FOV; update this constant if that FOV changes.
const FOCAL_SCALE: f32 = 1.20710678;
// Browser draws fit within the standard WebGPU buffer limit. Native uses offset zero.
override point_offset: u32 = 0u;
const SELECTED_COLOR = vec3(1.0, 0.82, 0.08);

// The GPU interpolates color and uv over each triangle before calling fs.
// IDs and flags must remain exact integers, so @interpolate(flat) passes a
// single vertex's value unchanged. All four vertices have the same ID/flag.
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @interpolate(flat)
    @location(1) id: u32,
    @location(2) uv: vec2<f32>,
    @interpolate(flat)
    @location(3) selected: u32,
}

// Runs four times per point, once per square corner. The vertex buffers use
// Instance stepping, so position/color/selected advance once per POINT, rather
// than once per corner:
//   location 0: XYZ, Float32x3, bytes 0..12 of a 16-byte Point
//   location 1: RGBA, Unorm8x4, bytes 12..16; GPU converts bytes to floats [0,1]
//   location 2: selection flag, Uint32, a separate 4-byte-per-point buffer
// vertex is 0..3; point is the zero-based index into the original point array.
@vertex
fn vs(
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) selected: u32,
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) point: u32,
) -> VertexOutput {
    // Local coordinates run from -1 to +1. Corner order produces triangles
    // (0,1,2) and (2,1,3). The square always faces the camera because its corner
    // offsets are applied AFTER the world point has been projected.
    // The local array is indexed by the corner number supplied by the draw.
    var corners = array<vec2<f32>, 4>(
            vec2(-1.0, -1.0),
            vec2(1.0, -1.0),
            vec2(-1.0, 1.0),
            vec2(1.0, 1.0),
        );
    let uv = corners[vertex];

    // World position -> homogeneous clip coordinates. The GPU later divides
    // XYZ by W to perform perspective projection. For this camera, positive W
    // represents the point's forward camera distance in the same units as XYZ.
    var clip = camera.view_projection * vec4(position, 1.0);

    // Project the physical diameter into pixels: nearby points become larger.
    // The denominator guard avoids division by zero; normal GPU clipping still
    // handles points outside the camera's near/far planes or behind the camera.
    let physical_px = camera.diameter_mm * camera.viewport_size.y * FOCAL_SCALE
        / max(clip.w, 0.001);

    // A real 1 mm point can be subpixel at the default zoom. The pixel minimum
    // keeps it visible/clickable. A selected point is another 4 pixels wider.
    var diameter_px = max(physical_px, camera.min_diameter_px);
    if selected != 0u {
        diameter_px += 4.0;
    }

    // NDC spans 2 units per viewport dimension. A radius of diameter_px/2
    // therefore becomes diameter_px/viewport_size in NDC (the twos cancel).
    // Multiplying by W compensates for the perspective divide that follows.
    // Leave Z and W unchanged: every pixel of this disk has its centre's depth.
    clip = vec4(clip.xy + uv * diameter_px / camera.viewport_size * clip.w, clip.zw);

    // The picking texture is cleared to zero. Reserve zero for background and
    // store point+1 so Rust can recover the original array index as ID-1.
    return VertexOutput(clip, color.rgb, point_offset + point + 1u, uv, selected);
}

// Multiple render targets (MRT): the same visible fragment writes two textures.
//   location 0 -> Rgba8Unorm, displayed by the frontend
//   location 1 -> R32Uint, read by Rust for hover/click picking
// Integer IDs use no blending. Alpha is always 1 for surviving fragments.
struct FragmentOutput {
    @location(0) color: vec4<f32>,
    @location(1) id: u32,
}

// Runs for candidate pixels covered by the two triangles. Depth testing and
// depth writes are configured in renderer.rs (Depth32Float, comparison Less).
// They ensure colour and ID describe the same frontmost visible point.
@fragment
fn fs(input: VertexOutput) -> FragmentOutput {
    // Circle equation: x*x + y*y <= 1. Discarded pixels write neither colour,
    // picking ID nor depth, so the point can be clicked through at its corners.
    let radius_squared = dot(input.uv, input.uv);
    if radius_squared > 1.0 {
        discard;
    }

    // Reconstruct a unit hemisphere normal from x*x+y*y+z*z=1. The Y flip
    // chooses the shading's screen orientation. max() guards sqrt against
    // small floating-point errors at the circle boundary.
    let normal = vec3(input.uv.x, -input.uv.y, sqrt(max(0.0, 1.0 - radius_squared)));

    // Fixed camera-relative directional light. normalize() makes its length 1;
    // dot(normal, light) measures how directly this part of the disk faces it.
    // Brightness = 50% ambient + up to 50% diffuse; shaded edges remain visible.
    let light = normalize(vec3(-0.4, 0.6, 1.0));
    let brightness = 0.5 + 0.5 * max(0.0, dot(normal, light));
    var color = input.color * brightness;

    // Selection changes appearance but preserves the original picking ID.
    // A brightness floor makes the yellow highlight readable even on the rim.
    if input.selected != 0u {
        color = SELECTED_COLOR * max(0.85, brightness);
    }

    return FragmentOutput(vec4(color, 1.0), input.id);
}

// PERFORMANCE / LIMITS
// - All points, including occluded interior points, are submitted; no LOD or
//   CPU culling is hidden in this shader. Four vertices run for every point.
// - Increasing diameter increases fragment work and overlapping pixels.
// - Selection flags are separate from geometry: Rust uploads only changed
//   flags, without copying the full cloud. A change still requires a redraw.
// - The hard circular edge is not antialiased; the pipeline uses one sample.
// - This file does not read pixels back or show a tooltip. renderer.rs reads
//   colour/IDs back after a draw; frontends display the image and use cached IDs.
