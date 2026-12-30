use crate::{Frame, geometry::Vertex};
use anyhow::{Context, Result, bail, ensure};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use wgpu as w;

#[derive(Clone)]
pub struct Device(Arc<Resources>);
struct Resources {
    instance: w::Instance,
    adapter: w::Adapter,
    device: w::Device,
    queue: w::Queue,
    pipeline: w::RenderPipeline,
    sampler: w::Sampler,
    failed: Arc<AtomicBool>,
}
pub struct Output {
    surface: w::Surface<'static>,
    config: w::SurfaceConfiguration,
    pub frame: Frame,
    backdrop: Option<(w::Texture, w::BindGroup)>,
    reduced: Option<(w::TextureView, w::BindGroup)>,
    buffer: w::Buffer,
    white: w::BindGroup,
    pub capture: Option<std::path::PathBuf>,
}
impl Device {
    pub fn new() -> Result<Self> {
        let instance = w::Instance::new(w::InstanceDescriptor {
            backends: if cfg!(windows) {
                w::Backends::DX12
            } else {
                w::Backends::PRIMARY
            },
            ..w::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&w::RequestAdapterOptions {
            power_preference: w::PowerPreference::LowPower,
            ..Default::default()
        }))?;
        ensure!(
            adapter.get_info().device_type != w::DeviceType::Cpu,
            "没有硬件图形加速"
        );
        let (device, queue) = pollster::block_on(adapter.request_device(&w::DeviceDescriptor {
            memory_hints: w::MemoryHints::MemoryUsage,
            ..Default::default()
        }))?;
        let failed = Arc::new(AtomicBool::new(false));
        let lost = failed.clone();
        device.set_device_lost_callback(move |_, _| lost.store(true, Ordering::Release));
        let errors = failed.clone();
        device.on_uncaptured_error(Arc::new(move |e| {
            eprintln!("desktop renderer: {e}");
            errors.store(true, Ordering::Release)
        }));
        let module = device.create_shader_module(w::include_wgsl!("desktop.wgsl"));
        let attrs = w::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4];
        let pipeline = device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some("LitePet scene"),
            layout: None,
            vertex: w::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                buffers: &[Some(w::VertexBufferLayout {
                    array_stride: size_of::<Vertex>() as u64,
                    step_mode: w::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                targets: &[Some(w::ColorTargetState {
                    format: w::TextureFormat::Bgra8Unorm,
                    blend: Some(w::BlendState::ALPHA_BLENDING),
                    write_mask: w::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        ensure!(!failed.load(Ordering::Acquire), "无法创建图形管线");
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self(Arc::new(Resources {
            instance,
            adapter,
            device,
            queue,
            pipeline,
            sampler,
            failed,
        })))
    }
    fn buffer(&self, size: u64) -> w::Buffer {
        self.0.device.create_buffer(&w::BufferDescriptor {
            label: Some("scene geometry"),
            size,
            usage: w::BufferUsages::VERTEX | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }
    pub(crate) fn texture(&self, width: u32, height: u32, bgra: &[u8]) -> w::BindGroup {
        let r = &self.0;
        let size = w::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let tex = r.device.create_texture(&w::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: w::TextureFormat::Bgra8Unorm,
            usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        r.queue.write_texture(
            tex.as_image_copy(),
            bgra,
            w::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            size,
        );
        let view = tex.create_view(&Default::default());
        self.bind(&view)
    }
    fn bind(&self, view: &w::TextureView) -> w::BindGroup {
        let r = &self.0;
        r.device.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &r.pipeline.get_bind_group_layout(0),
            entries: &[
                w::BindGroupEntry {
                    binding: 0,
                    resource: w::BindingResource::TextureView(view),
                },
                w::BindGroupEntry {
                    binding: 1,
                    resource: w::BindingResource::Sampler(&r.sampler),
                },
            ],
        })
    }
    /// # Safety
    /// Both handles must remain valid until the returned output is dropped.
    pub unsafe fn attach(
        &self,
        window: RawWindowHandle,
        display: Option<RawDisplayHandle>,
        width: u32,
        height: u32,
    ) -> Result<Output> {
        let r = &self.0;
        let surface = unsafe {
            r.instance
                .create_surface_unsafe(w::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: display,
                    raw_window_handle: window,
                })?
        };
        #[cfg(debug_assertions)]
        eprintln!(
            "LitePet desktop {:?}: {:?}",
            r.adapter.get_info().backend,
            surface.get_capabilities(&r.adapter).formats
        );
        let mut config = surface
            .get_default_config(&r.adapter, width, height)
            .context("不支持该显示器")?;
        ensure!(
            width.max(height) <= r.device.limits().max_texture_dimension_2d,
            "桌面超过显卡纹理限制"
        );
        config.format = w::TextureFormat::Bgra8Unorm;
        ensure!(
            surface
                .get_capabilities(&r.adapter)
                .formats
                .contains(&config.format),
            "设备不支持 BGRA"
        );
        config.present_mode = w::PresentMode::AutoVsync;
        if surface
            .get_capabilities(&r.adapter)
            .usages
            .contains(w::TextureUsages::COPY_SRC)
        {
            config.usage |= w::TextureUsages::COPY_SRC
        }
        surface.configure(&r.device, &config);
        let frame = Frame {
            lenses: vec![],
            reduction: None,
            sprite_bottom: None,
            label_rasterizer: None,
            device: self.clone(),
            tick: 0,
            vertices: vec![],
            batches: vec![],
            viewport: [1.; 2],
            textures: HashMap::new(),
        };
        Ok(Output {
            backdrop: None,
            reduced: None,
            surface,
            config,
            frame,
            capture: None,
            buffer: self.buffer(262144),
            white: self.texture(1, 1, &[255; 4]),
        })
    }
}
impl Output {
    pub fn present(&mut self) -> Result<bool> {
        let f = &mut self.frame;
        let r = &f.device.0;
        ensure!(!r.failed.load(Ordering::Acquire), "图形设备已断开");
        let swap = match self.surface.get_current_texture() {
            w::CurrentSurfaceTexture::Success(t) | w::CurrentSurfaceTexture::Suboptimal(t) => t,
            w::CurrentSurfaceTexture::Timeout | w::CurrentSurfaceTexture::Occluded => return Ok(false),
            w::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&r.device, &self.config);
                return Ok(false);
            }
            _ => bail!("壁纸画面已断开"),
        };
        let data = bytemuck::cast_slice(&f.vertices);
        if data.len() as u64 > self.buffer.size() {
            self.buffer = f.device.buffer(data.len().next_power_of_two() as u64)
        }
        r.queue.write_buffer(&self.buffer, 0, data);
        let view = swap.texture.create_view(&Default::default());
        let mut encoder = r.device.create_command_encoder(&Default::default());
        if !f.lenses.is_empty() && self.backdrop.is_none() {
            ensure!(
                self.config.usage.contains(w::TextureUsages::COPY_SRC),
                "显示器不支持桌面玻璃取样"
            );
            let tex = r.device.create_texture(&w::TextureDescriptor {
                label: Some("desktop glass source"),
                size: swap.texture.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: w::TextureDimension::D2,
                format: self.config.format,
                usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let source = tex.create_view(&Default::default());
            let bind = f.device.bind(&source);
            self.backdrop = Some((tex, bind));
        }
        if f.reduction.is_some() && self.reduced.is_none() {
            let small = r
                .device
                .create_texture(&w::TextureDescriptor {
                    label: Some("desktop glass prefilter"),
                    size: w::Extent3d {
                        width: self.config.width.div_ceil(4),
                        height: self.config.height.div_ceil(4),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: w::TextureDimension::D2,
                    format: self.config.format,
                    usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&Default::default());
            let bind = f.device.bind(&small);
            self.reduced = Some((small, bind));
        }
        let mut reduced = false;
        let mut start = 0;
        let mut load = w::LoadOp::Clear(w::Color::BLACK);
        for layer in 0..=f.lenses.len() {
            let stop = f.lenses.get(layer).map_or(f.batches.len(), |v| v.0);
            let commands = &f.batches[start..stop];
            let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: w::Operations {
                        load,
                        store: w::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&r.pipeline);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            for (id, range) in commands {
                let bind = if *id == 0 {
                    &self.white
                } else if *id == u64::MAX {
                    if reduced {
                        &self.reduced.as_ref().unwrap().1
                    } else {
                        &self.backdrop.as_ref().unwrap().1
                    }
                } else {
                    &f.textures[id].bind
                };
                pass.set_bind_group(0, bind, &[]);
                pass.draw(range.clone(), 0..1);
            }
            drop(pass);
            // Snapshot the pixels under the next panel, including icons and earlier panels.
            let Some(&(_, [x, y, right, bottom], reduce)) = f.lenses.get(layer) else {
                break;
            };
            let origin = w::Origin3d {
                x: x.floor() as u32,
                y: y.floor() as u32,
                z: 0,
            };
            let width = (right.ceil() as u32)
                .min(self.config.width)
                .saturating_sub(origin.x);
            let height = (bottom.ceil() as u32)
                .min(self.config.height)
                .saturating_sub(origin.y);
            if width > 0 && height > 0 {
                encoder.copy_texture_to_texture(
                    w::TexelCopyTextureInfo {
                        origin,
                        ..swap.texture.as_image_copy()
                    },
                    w::TexelCopyTextureInfo {
                        origin,
                        ..self.backdrop.as_ref().unwrap().0.as_image_copy()
                    },
                    w::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                );
            }
            reduced = reduce;
            if reduce && width > 0 && height > 0 {
                let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                    color_attachments: &[Some(w::RenderPassColorAttachment {
                        view: &self.reduced.as_ref().unwrap().0,
                        resolve_target: None,
                        depth_slice: None,
                        ops: w::Operations {
                            load: w::LoadOp::Clear(w::Color::BLACK),
                            store: w::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                let (left, top) = (origin.x / 4, origin.y / 4);
                pass.set_scissor_rect(
                    left,
                    top,
                    (origin.x + width).div_ceil(4) - left,
                    (origin.y + height).div_ceil(4) - top,
                );
                pass.set_pipeline(&r.pipeline);
                pass.set_vertex_buffer(0, self.buffer.slice(..));
                pass.set_bind_group(0, &self.backdrop.as_ref().unwrap().1, &[]);
                pass.draw(f.reduction.clone().unwrap(), 0..1);
            }
            start = stop;
            load = w::LoadOp::Load;
        }
        let w = self.config.width;
        let h = self.config.height;
        let stride = (w * 4).next_multiple_of(256);
        let capture = self
            .capture
            .take()
            .filter(|_| self.config.usage.contains(w::TextureUsages::COPY_SRC))
            .map(|path| {
                let buffer = r.device.create_buffer(&w::BufferDescriptor {
                    label: Some("wallpaper export"),
                    size: stride as u64 * h as u64,
                    usage: w::BufferUsages::MAP_READ | w::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    swap.texture.as_image_copy(),
                    w::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: w::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(stride),
                            rows_per_image: Some(h),
                        },
                    },
                    w::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                (buffer, path)
            });
        let submission = r.queue.submit([encoder.finish()]);
        r.queue.present(swap);
        if let Some((buffer, path)) = capture {
            let (tx, rx) = std::sync::mpsc::channel();
            buffer.slice(..).map_async(w::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            let timeout = std::time::Duration::from_secs(5);
            r.device.poll(w::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(timeout),
            })?;
            rx.recv_timeout(timeout)??;
            let data = buffer.slice(..).get_mapped_range()?;
            let mut rgb = Vec::with_capacity((w * h * 3) as usize);
            for row in data.chunks_exact(stride as usize) {
                for px in row[..w as usize * 4].chunks_exact(4) {
                    rgb.extend_from_slice(&[px[2], px[1], px[0]])
                }
            }
            image::save_buffer(path, &rgb, w, h, image::ColorType::Rgb8)?;
        }
        f.textures.retain(|_, tex| tex.seen + 45 >= f.tick);
        Ok(true)
    }
}
