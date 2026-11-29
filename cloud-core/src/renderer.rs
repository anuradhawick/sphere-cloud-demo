//! GPU buffers, circular splats, depth-tested picking, and selection state.

use crate::{scene, Camera, Point};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    sync::mpsc,
    time::Instant,
};
use wgpu::util::DeviceExt;

pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub ids: Vec<u32>,
    pub milliseconds: f64,
}
impl Frame {
    pub fn pick(&self, x: f32, y: f32, points: &[Point]) -> Option<(u32, Point)> {
        let x = x.round() as i32;
        let y = y.round() as i32;
        // Exact pixel first, then a small tolerance for sparse points. IDs are depth-tested.
        for radius in 0i32..=4 {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dy.abs()) != radius {
                        continue;
                    }
                    let (px, py) = (x + dx, y + dy);
                    if px < 0 || py < 0 || px >= self.width as i32 || py >= self.height as i32 {
                        continue;
                    }
                    let id = self.ids[py as usize * self.width as usize + px as usize];
                    if id > 0 {
                        return Some((id - 1, points[(id - 1) as usize]));
                    }
                }
            }
        }
        None
    }
    pub fn tooltip(&self, x: f32, y: f32, points: &[Point]) -> String {
        self.pick(x, y, points)
            .map(|(id, p)| {
                format!(
                    "#{}   X {:.1}   Y {:.1}   Z {:.1} mm",
                    id, p.xyz[0], p.xyz[1], p.xyz[2]
                )
            })
            .unwrap_or_default()
    }
}
/// Physical diameter in mm, with a minimum render-pixel diameter for interaction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointStyle {
    pub diameter_mm: f32,
    pub min_pixels: f32,
}
impl Default for PointStyle {
    fn default() -> Self {
        Self {
            diameter_mm: 1.,
            min_pixels: 5.,
        }
    }
}
#[derive(Default)]
pub struct Selection {
    ids: HashSet<u32>,
    revision: u64,
}
impl Selection {
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    // Only changed flags are uploaded. A Ctrl-click of empty space is a no-op.
    fn apply(&mut self, id: Option<u32>, additive: bool) -> Vec<(u32, u32)> {
        let mut changes = Vec::new();
        if additive {
            if let Some(id) = id {
                if self.ids.remove(&id) {
                    changes.push((id, 0));
                } else {
                    self.ids.insert(id);
                    changes.push((id, 1));
                }
            }
        } else if !(self.ids.len() == 1 && id.is_some_and(|id| self.ids.contains(&id))) {
            for old in self.ids.drain() {
                changes.push((old, 0));
            }
            if let Some(id) = id {
                self.ids.insert(id);
                changes.push((id, 1));
            }
        }
        if !changes.is_empty() {
            self.revision += 1;
        }
        changes
    }
}
struct Targets {
    width: u32,
    height: u32,
    textures: [wgpu::Texture; 3],
    buffers: [wgpu::Buffer; 2],
}
pub struct Renderer {
    targets: RefCell<Option<Targets>>,
    pub points: Vec<Point>,
    pub adapter_name: String,
    device: wgpu::Device,
    queue: wgpu::Queue,
    vertices: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    flags: wgpu::Buffer,
    selection: RefCell<Selection>,
    style: Cell<PointStyle>,
    interaction_ms: Cell<f64>,
}
impl Renderer {
    pub fn new() -> Self {
        pollster::block_on(Self::init(scene()))
    }
    async fn init(points: Vec<Point>) -> Self {
        let instance = wgpu::Instance::default();
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .expect("No GPU adapter: check Vulkan/Mesa drivers");
        let info = adapter.get_info();
        let adapter_name = format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type);
        // The filled scene is ~336 MB; wgpu's default per-buffer limit is 256 MiB.
        let vertex_bytes = std::mem::size_of_val(points.as_slice()) as u64;
        let mut limits = wgpu::Limits::default();
        limits.max_buffer_size = limits.max_buffer_size.max(vertex_bytes);
        assert!(
            limits.max_buffer_size <= adapter.limits().max_buffer_size,
            "Point cloud requires a {} byte GPU vertex buffer; adapter supports {} bytes",
            vertex_bytes,
            adapter.limits().max_buffer_size
        );
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("point cloud"),
                required_features: wgpu::Features::empty(),
                required_limits: limits,
                ..Default::default()
            })
            .await
            .expect("GPU device creation failed");
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("resident point cloud"),
            contents: bytemuck::cast_slice(&points),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let flags = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("selection flags"),
            contents: bytemuck::cast_slice(&vec![0u32; points.len()]),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("instanced circular splats"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 16,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0=>Float32x3,1=>Unorm8x4],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 4,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![2=>Uint32],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                    Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    }),
                ],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            flags,
            selection: RefCell::new(Selection::default()),
            style: Cell::new(PointStyle::default()),
            interaction_ms: Cell::new(0.),
            targets: RefCell::new(None),
            points,
            adapter_name,
            device,
            queue,
            vertices,
            uniform,
            bind,
            pipeline,
        }
    }
    pub fn style(&self) -> PointStyle {
        self.style.get()
    }
    pub fn set_style(&self, style: PointStyle) {
        self.style.set(PointStyle {
            diameter_mm: style.diameter_mm.clamp(0.1, 20.),
            min_pixels: style.min_pixels.clamp(1., 15.),
        });
    }
    pub fn selection_revision(&self) -> u64 {
        self.selection.borrow().revision()
    }
    pub fn selected_count(&self) -> usize {
        self.selection.borrow().len()
    }
    pub fn interaction_ms(&self) -> f64 {
        self.interaction_ms.get()
    }
    pub fn select(&self, id: Option<u32>, additive: bool) {
        let start = Instant::now();
        let id = id.filter(|&id| (id as usize) < self.points.len());
        let changes = self.selection.borrow_mut().apply(id, additive);
        for (id, flag) in changes {
            self.queue
                .write_buffer(&self.flags, id as u64 * 4, bytemuck::bytes_of(&flag));
        }
        self.interaction_ms
            .set(start.elapsed().as_secs_f64() * 1000.);
    }
    pub fn render(&self, camera: Camera, width: u32, height: u32) -> Frame {
        let start = Instant::now();
        let width = width.clamp(1, 2560);
        let height = height.clamp(1, 1600);
        let mut uniform = Vec::from(camera.matrix(width, height).to_cols_array());
        let style = self.style.get();
        uniform.extend_from_slice(&[
            width as f32,
            height as f32,
            style.min_pixels,
            style.diameter_mm,
        ]);
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&uniform));
        let stride = (width * 4 + 255) & !255;
        let mut targets = self.targets.borrow_mut();
        if targets.as_ref().map(|t| (t.width, t.height)) != Some((width, height)) {
            let make = |format, usage| {
                self.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
            };
            let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
            let color = make(wgpu::TextureFormat::Rgba8Unorm, usage);
            let ids = make(wgpu::TextureFormat::R32Uint, usage);
            let depth = make(
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            );

            let read = || {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: stride as u64 * height as u64,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                })
            };
            *targets = Some(Targets {
                width,
                height,
                textures: [color, ids, depth],
                buffers: [read(), read()],
            });
        }
        let targets = targets.as_ref().unwrap();
        let [color, ids, depth] = &targets.textures;
        let buffers = &targets.buffers;
        let views = [
            color.create_view(&Default::default()),
            ids.create_view(&Default::default()),
            depth.create_view(&Default::default()),
        ];
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &views[0],
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.035,
                                g: 0.045,
                                b: 0.065,
                                a: 1.,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &views[1],
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &views[2],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_vertex_buffer(1, self.flags.slice(..));
            // Four corners form two triangles per point.
            pass.draw(0..4, 0..self.points.len() as u32);
        }
        for (texture, buffer) in [color, ids].iter().zip(buffers) {
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.queue.submit(Some(encoder.finish()));
        let (tx, rx) = mpsc::channel();
        for b in buffers {
            let tx = tx.clone();
            b.slice(..)
                .map_async(wgpu::MapMode::Read, move |r| tx.send(r).unwrap());
        }
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("GPU polling failed");
        for _ in 0..2 {
            rx.recv().unwrap().expect("GPU readback failed");
        }
        let packed = |b: &wgpu::Buffer| {
            let data = b
                .slice(..)
                .get_mapped_range()
                .expect("GPU buffer mapping failed");
            let mut result = Vec::with_capacity((width * height * 4) as usize);
            for row in data.chunks(stride as usize) {
                result.extend_from_slice(&row[..width as usize * 4]);
            }
            result
        };
        let rgba = packed(&buffers[0]);
        let idbytes = packed(&buffers[1]);
        let ids = idbytes
            .chunks_exact(4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
            .collect();
        for b in buffers {
            b.unmap();
        }
        Frame {
            width,
            height,
            rgba,
            ids,
            milliseconds: start.elapsed().as_secs_f64() * 1000.,
        }
    }
}
