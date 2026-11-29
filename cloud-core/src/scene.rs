//! Deterministic solid point clouds in millimetres, sampled on a 5 mm XYZ grid.

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Point {
    pub xyz: [f32; 3],
    pub color: [u8; 4],
}
pub fn scene() -> Vec<Point> {
    let mut p = Vec::with_capacity(20_999_939);
    // Inclusive 1000 mm cube, uniformly sampled in all three dimensions at 5 mm.
    for z in 0..=200 {
        for y in 0..=200 {
            for x in 0..=200 {
                p.push(Point {
                    xyz: [
                        x as f32 * 5. - 500.,
                        y as f32 * 5. - 500.,
                        z as f32 * 5. - 500.,
                    ],
                    color: [
                        (45 + x * 180 / 200) as u8,
                        (90 + y * 140 / 200) as u8,
                        (140 + z * 110 / 200) as u8,
                        255,
                    ],
                });
            }
        }
    }
    // Solid sphere: integer lattice coordinates keep the 5 mm boundary test exact.
    // Each row spans all grid points inside radius 600 mm, centred at X=1400.
    for z in -120i32..=120 {
        for y in -120i32..=120 {
            let remaining = 120 * 120 - y * y - z * z;
            if remaining < 0 {
                continue;
            }
            let extent = remaining.isqrt();
            for x in -extent..=extent {
                p.push(Point {
                    xyz: [1400. + x as f32 * 5., y as f32 * 5., z as f32 * 5.],
                    color: [
                        245,
                        (110 + y * 95 / 120) as u8,
                        (70 + z * 40 / 120) as u8,
                        255,
                    ],
                });
            }
        }
    }
    // Solid cylinder: all disk samples at every 5 mm Y layer, including both ends.
    // Radius 400 mm, height 1400 mm, centred at X=-1500.
    for y in -140i32..=140 {
        for z in -80i32..=80 {
            let extent = (80 * 80 - z * z).isqrt();
            for x in -extent..=extent {
                p.push(Point {
                    xyz: [-1500. + x as f32 * 5., y as f32 * 5., z as f32 * 5.],
                    color: [
                        80,
                        (195 + y * 40 / 140) as u8,
                        (170 + z * 60 / 80) as u8,
                        255,
                    ],
                });
            }
        }
    }
    p
}
