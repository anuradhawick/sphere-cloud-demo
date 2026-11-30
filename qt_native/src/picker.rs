//! CPU picking for native Qt geometry, which has no per-point ID render target.
//! A uniform grid stores point indices once. Picking traverses ray-adjacent cells
//! front-to-back and intersects only nearby disks, rather than scanning the cloud.
use cloud_core::{Camera, Point, Selection};
use glam::{Mat4, Vec2, Vec3};

// Vertical focal length in pixels per unit of viewport height at 45 degrees.
const FOCAL_SCALE: f32 = 1.207_106_8;
const CELL_MM: f32 = 20.;

pub struct Picker {
    minimum: Vec3,
    maximum: Vec3,
    dimensions: [usize; 3],
    offsets: Vec<usize>,
    indices: Vec<u32>,
    visited: Vec<u32>,
    epoch: u32,
}
impl Picker {
    pub fn new(points: &[Point]) -> Self {
        let mut minimum = Vec3::splat(f32::INFINITY);
        let mut maximum = Vec3::splat(f32::NEG_INFINITY);
        for p in points {
            let v = Vec3::from_array(p.xyz);
            minimum = minimum.min(v);
            maximum = maximum.max(v);
        }
        let dims = ((maximum - minimum) / CELL_MM).floor().as_uvec3() + glam::UVec3::ONE;
        let dimensions = [dims.x as usize, dims.y as usize, dims.z as usize];
        let cells = dimensions.iter().product::<usize>();
        let flat = |p: &Point| {
            let c = ((Vec3::from_array(p.xyz) - minimum) / CELL_MM)
                .floor()
                .as_uvec3();
            c.x as usize + dimensions[0] * (c.y as usize + dimensions[1] * c.z as usize)
        };
        let mut offsets = vec![0usize; cells + 1];
        for p in points {
            offsets[flat(p) + 1] += 1;
        }
        for i in 1..offsets.len() {
            offsets[i] += offsets[i - 1];
        }
        let mut cursor = offsets[..cells].to_vec();
        let mut indices = vec![0u32; points.len()];
        for (id, p) in points.iter().enumerate() {
            let bin = flat(p);
            indices[cursor[bin]] = id as u32;
            cursor[bin] += 1;
        }
        Self {
            minimum,
            maximum,
            dimensions,
            offsets,
            indices,
            visited: vec![0; cells],
            epoch: 0,
        }
    }
    fn ray_interval(&self, origin: Vec3, direction: Vec3, padding: f32) -> Option<(f32, f32)> {
        let mut near = 0f32;
        let mut far = f32::INFINITY;
        for axis in 0..3 {
            let lo = self.minimum[axis] - padding;
            let hi = self.maximum[axis] + padding;
            if direction[axis].abs() < 1e-8 {
                if origin[axis] < lo || origin[axis] > hi {
                    return None;
                }
            } else {
                let a = (lo - origin[axis]) / direction[axis];
                let b = (hi - origin[axis]) / direction[axis];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
                if near > far {
                    return None;
                }
            }
        }
        Some((near, far))
    }
    pub fn pick(
        &mut self,
        points: &[Point],
        selection: &Selection,
        camera: Camera,
        viewport: Vec2,
        cursor: Vec2,
        diameter_mm: f32,
    ) -> Option<u32> {
        let [width, height] = viewport.to_array();
        let [x, y] = cursor.to_array();
        if width < 1. || height < 1. || x < 0. || y < 0. || x >= width || y >= height {
            return None;
        }
        let matrix = camera.view_projection(width as u32, height as u32);
        let inverse = matrix.inverse();
        let ndc = Vec3::new(x / width * 2. - 1., 1. - y / height * 2., 0.);
        let origin = inverse.project_point3(ndc);
        let end = inverse.project_point3(ndc.with_z(1.));
        let direction = (end - origin).normalize();
        let facing = Vec3::new(
            camera.yaw.sin() * camera.pitch.cos(),
            camera.pitch.sin(),
            camera.yaw.cos() * camera.pitch.cos(),
        );
        // Give the displayed marker first priority; only then allow the same
        // four-pixel tolerance used by the existing viewers for sparse points.
        self.pick_radius(
            points,
            selection,
            matrix,
            origin,
            direction,
            facing,
            height,
            diameter_mm,
            0.,
        )
        .or_else(|| {
            self.pick_radius(
                points,
                selection,
                matrix,
                origin,
                direction,
                facing,
                height,
                diameter_mm,
                4.,
            )
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn pick_radius(
        &mut self,
        points: &[Point],
        selection: &Selection,
        matrix: Mat4,
        origin: Vec3,
        direction: Vec3,
        facing: Vec3,
        height: f32,
        diameter_mm: f32,
        tolerance_px: f32,
    ) -> Option<u32> {
        // Bound the screen-space footprint by a conservative world-space
        // radius at the furthest cloud corner. This only broadens candidates;
        // the final screen-space and depth checks below decide the result.
        let furthest = (self.maximum - origin)
            .abs()
            .max((self.minimum - origin).abs())
            .length()
            + 10.;
        let world_radius = diameter_mm * 0.5 * if !selection.is_empty() { 1.4 } else { 1. }
            + tolerance_px * furthest / (height * FOCAL_SCALE)
            + 1.;
        let (mut t, end) = self.ray_interval(origin, direction, world_radius)?;
        let padding = (world_radius / CELL_MM).ceil() as i32;
        let mut cell = ((origin + direction * (t + 0.001) - self.minimum) / CELL_MM)
            .floor()
            .as_ivec3();
        let step = direction.signum().as_ivec3();
        let mut next = Vec3::splat(f32::INFINITY);
        let mut delta = Vec3::splat(f32::INFINITY);
        for a in 0..3 {
            if direction[a].abs() > 1e-8 {
                let boundary =
                    self.minimum[a] + (cell[a] + if step[a] > 0 { 1 } else { 0 }) as f32 * CELL_MM;
                next[a] = (boundary - origin[a]) / direction[a];
                delta[a] = CELL_MM / direction[a].abs();
            }
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.visited.fill(0);
            self.epoch = 1;
        }
        let mut result = None;
        let mut best_t = f32::INFINITY;
        while t <= end && t <= best_t + world_radius * 2. + CELL_MM * 2. {
            for z in cell.z - padding..=cell.z + padding {
                if z < 0 || z >= self.dimensions[2] as i32 {
                    continue;
                }
                for y_cell in cell.y - padding..=cell.y + padding {
                    if y_cell < 0 || y_cell >= self.dimensions[1] as i32 {
                        continue;
                    }
                    for x_cell in cell.x - padding..=cell.x + padding {
                        if x_cell < 0 || x_cell >= self.dimensions[0] as i32 {
                            continue;
                        }
                        let flat = x_cell as usize
                            + self.dimensions[0]
                                * (y_cell as usize + self.dimensions[1] * z as usize);
                        if self.visited[flat] == self.epoch {
                            continue;
                        }
                        self.visited[flat] = self.epoch;
                        for &id in &self.indices[self.offsets[flat]..self.offsets[flat + 1]] {
                            let p = Vec3::from_array(points[id as usize].xyz);
                            let clip = matrix * p.extend(1.);
                            if clip.w <= 0. || clip.z < 0. || clip.z > clip.w {
                                continue;
                            }
                            // Intersect the camera-facing plane through this
                            // point, then test its circular alpha footprint.
                            // Every surviving pixel has its centre's depth,
                            // matching the native quad and the shared WGSL.
                            let radius =
                                diameter_mm * 0.5 * if selection.contains(id) { 1.4 } else { 1. }
                                    + tolerance_px * clip.w / (height * FOCAL_SCALE);
                            let hit = (p - origin).dot(facing) / direction.dot(facing);
                            if hit >= 0.
                                && hit < best_t
                                && (origin + direction * hit - p).length_squared()
                                    <= radius * radius
                            {
                                best_t = hit;
                                result = Some(id);
                            }
                        }
                    }
                }
            }
            let axis = if next.x <= next.y && next.x <= next.z {
                0
            } else if next.y <= next.z {
                1
            } else {
                2
            };
            t = next[axis];
            next[axis] += delta[axis];
            cell[axis] += step[axis];
        }
        result
    }
}
