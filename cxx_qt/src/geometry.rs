use cloud_core::Point;
use cxx_qt_lib::{QByteArray, QSize, QVector3D};
use glam::Vec3;
use std::pin::Pin;

#[cxx_qt::bridge]
mod ffi {
    #[repr(i32)]
    enum PrimitiveType {
        Triangles = 5,
    }

    #[repr(i32)]
    enum AttributeSemantic {
        IndexSemantic = 0,
        PositionSemantic = 1,
        TexCoordSemantic = 3,
    }

    #[repr(i32)]
    enum AttributeType {
        U16Type = 0,
        F32Type = 3,
    }

    #[repr(i32)]
    enum TextureFormat {
        RGBA8 = 1,
    }

    unsafe extern "C++" {
        include!("pc-cxx-qt/include/quick3d.h");
        include!("cxx-qt-lib/qbytearray.h");
        include!("cxx-qt-lib/qsize.h");
        include!("cxx-qt-lib/qvector3d.h");

        type PrimitiveType;
        type AttributeSemantic;
        type AttributeType;
        type TextureFormat;
        type GeometryBase;
        type InstancingBase;
        type TextureDataBase;
        type QByteArray = cxx_qt_lib::QByteArray;
        type QSize = cxx_qt_lib::QSize;
        type QVector3D = cxx_qt_lib::QVector3D;

        fn clear(self: Pin<&mut GeometryBase>);
        #[cxx_name = "setStride"]
        fn set_stride(self: Pin<&mut GeometryBase>, stride: i32);
        #[cxx_name = "setPrimitiveType"]
        fn set_primitive_type(self: Pin<&mut GeometryBase>, primitive: PrimitiveType);
        #[cxx_name = "addAttribute"]
        fn add_attribute(
            self: Pin<&mut GeometryBase>,
            semantic: AttributeSemantic,
            offset: i32,
            component: AttributeType,
        );
        #[cxx_name = "setBounds"]
        fn set_bounds(self: Pin<&mut GeometryBase>, min: &QVector3D, max: &QVector3D);
        #[cxx_name = "setVertexData"]
        fn set_vertex_data(self: Pin<&mut GeometryBase>, bytes: &QByteArray);
        #[cxx_name = "setIndexData"]
        fn set_index_data(self: Pin<&mut GeometryBase>, bytes: &QByteArray);
        fn update(self: Pin<&mut GeometryBase>);

        #[cxx_name = "setSize"]
        fn set_size(self: Pin<&mut TextureDataBase>, size: &QSize);
        #[cxx_name = "setFormat"]
        fn set_format(self: Pin<&mut TextureDataBase>, format: TextureFormat);
        #[cxx_name = "setHasTransparency"]
        fn set_has_transparency(self: Pin<&mut TextureDataBase>, enabled: bool);
        #[cxx_name = "setTextureData"]
        fn set_texture_data(self: Pin<&mut TextureDataBase>, bytes: &QByteArray);
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = GeometryBase]
        type PointQuad = super::PointQuadRust;

        #[qobject]
        #[qml_element]
        #[base = TextureDataBase]
        type PointTexture = super::PointTextureRust;

        #[qobject]
        #[qml_element]
        #[base = InstancingBase]
        type PointInstances = super::PointInstancesRust;

        #[qinvokable]
        fn rebuild(self: Pin<&mut PointQuad>, yaw: f32, pitch: f32, diameter: f32);

        #[qinvokable]
        fn initialize(self: Pin<&mut PointTexture>);

        #[cxx_override]
        #[cxx_name = "getInstanceBuffer"]
        unsafe fn get_instance_buffer(
            self: Pin<&mut PointInstances>,
            count: *mut i32,
        ) -> QByteArray;

        #[inherit]
        #[cxx_name = "markDirty"]
        fn mark_dirty(self: Pin<&mut PointInstances>);
    }
}

pub use ffi::PointInstances;

#[derive(Default)]
pub struct PointQuadRust;

#[derive(Default)]
pub struct PointTextureRust;

#[derive(Default)]
pub struct PointInstancesRust {
    data: QByteArray,
    count: i32,
}

impl ffi::PointQuad {
    fn rebuild(self: Pin<&mut Self>, yaw: f32, pitch: f32, diameter: f32) {
        use cxx_qt::casting::Upcast;

        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        let (sin_pitch, cos_pitch) = pitch.sin_cos();
        let right = Vec3::new(cos_yaw, 0., -sin_yaw);
        let facing = Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch);
        let up = facing.cross(right);
        let corners = [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)];
        let vertices = corners.map(|(u, v)| {
            let p = (right * u + up * v) * (diameter * 0.5);
            [p.x, p.y, p.z, (u + 1.) * 0.5, (v + 1.) * 0.5]
        });
        let indices = [0_u16, 1, 2, 2, 1, 3];
        let mut geometry: Pin<&mut ffi::GeometryBase> = self.upcast_pin();
        geometry.as_mut().clear();
        geometry.as_mut().set_stride(20);
        geometry
            .as_mut()
            .set_primitive_type(ffi::PrimitiveType::Triangles);
        geometry.as_mut().add_attribute(
            ffi::AttributeSemantic::PositionSemantic,
            0,
            ffi::AttributeType::F32Type,
        );
        geometry.as_mut().add_attribute(
            ffi::AttributeSemantic::TexCoordSemantic,
            12,
            ffi::AttributeType::F32Type,
        );
        geometry.as_mut().add_attribute(
            ffi::AttributeSemantic::IndexSemantic,
            0,
            ffi::AttributeType::U16Type,
        );
        geometry.as_mut().set_bounds(
            &QVector3D::new(-diameter, -diameter, -diameter),
            &QVector3D::new(diameter, diameter, diameter),
        );
        geometry
            .as_mut()
            .set_vertex_data(&QByteArray::from(bytemuck::cast_slice(&vertices)));
        geometry
            .as_mut()
            .set_index_data(&QByteArray::from(bytemuck::cast_slice(&indices)));
        geometry.update();
    }
}

impl ffi::PointTexture {
    fn initialize(self: Pin<&mut Self>) {
        use cxx_qt::casting::Upcast;

        const SIZE: usize = 128;
        let mut rgba = vec![[0; 4]; SIZE * SIZE];
        let light = Vec3::new(-0.4, 0.6, 1.).normalize();
        for (i, pixel) in rgba.iter_mut().enumerate() {
            let x = (i % SIZE) as f32;
            let y = (i / SIZE) as f32;
            let nx = (x + 0.5) * 2. / SIZE as f32 - 1.;
            let ny = (y + 0.5) * 2. / SIZE as f32 - 1.;
            let r2 = nx * nx + ny * ny;
            let normal = Vec3::new(nx, ny, (1. - r2).max(0.).sqrt());
            let shade = ((0.5 + 0.5 * normal.dot(light).max(0.)) * 255.) as u8;
            let alpha = if r2 <= 1. { 255 } else { 0 };
            *pixel = [shade, shade, shade, alpha];
        }

        let mut texture: Pin<&mut ffi::TextureDataBase> = self.upcast_pin();
        texture
            .as_mut()
            .set_size(&QSize::new(SIZE as i32, SIZE as i32));
        texture.as_mut().set_format(ffi::TextureFormat::RGBA8);
        texture.as_mut().set_has_transparency(true);
        texture.set_texture_data(&QByteArray::from(bytemuck::cast_slice(&rgba)));
    }
}

impl PointInstances {
    pub fn upload(
        mut self: Pin<&mut Self>,
        points: impl ExactSizeIterator<Item = Point>,
        colors: bool,
    ) {
        use cxx_qt::CxxQtType;

        const ENTRY_SIZE: usize = 20 * size_of::<f32>();
        let count = points.len();
        let mut data = QByteArray::default();
        data.fill(0, (count * ENTRY_SIZE) as isize);
        let (entries, _) = data.as_mut_slice().as_chunks_mut::<ENTRY_SIZE>();
        for (point, entry) in points.zip(entries) {
            let [x, y, z] = point.xyz;
            let [r, g, b] = if colors {
                [point.color[0], point.color[1], point.color[2]]
                    .map(|value| f32::from(value) / 255.)
            } else {
                [1.; 3]
            };
            let rows = [
                [1., 0., 0., x],
                [0., 1., 0., y],
                [0., 0., 1., z],
                [r, g, b, 1.],
                [0.; 4],
            ];
            entry.copy_from_slice(bytemuck::bytes_of(&rows));
        }
        let mut state = self.as_mut().rust_mut();
        state.data = data;
        state.count = count as i32;
        self.mark_dirty();
    }

    unsafe fn get_instance_buffer(self: Pin<&mut Self>, count: *mut i32) -> QByteArray {
        if let Some(count) = unsafe { count.as_mut() } {
            *count = self.count;
        }
        self.data.clone()
    }
}
