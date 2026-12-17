use crate::{
    Canvas, Frame, RenderResult,
    art::{self, Paint, Rgb},
};
use ::vello::{
    AaConfig, AaSupport, RenderParams, Renderer, RendererOptions, Scene,
    kurbo::BezPath,
    peniko::{Brush, Color, Fill, Gradient},
};
use objc2::rc::autoreleasepool;
use std::{sync::mpsc, time::Duration};
use wgpu::*;

pub struct Vello {
    canvas: Canvas,
    device: Device,
    queue: Queue,
    renderer: Renderer,
    scene: Scene,
    layers: Vec<(BezPath, Brush, Option<usize>)>,
    target: Texture,
    view: TextureView,
    staging: Buffer,
    padded_row: u32,
    pixels: Vec<u8>,
}

impl Vello {
    pub fn new(canvas: Canvas) -> RenderResult<Self> {
        autoreleasepool(|_| Self::setup(canvas))
    }

    fn setup(canvas: Canvas) -> RenderResult<Self> {
        let instance = Instance::new(InstanceDescriptor {
            backends: Backends::METAL,
            ..InstanceDescriptor::new_without_display_handle()
        });
        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))?;
        let renderer = Renderer::new(
            &device,
            RendererOptions {
                antialiasing_support: AaSupport::area_only(),
                ..RendererOptions::default()
            },
        )?;
        let target = device.create_texture(&TextureDescriptor {
            label: Some("Scout RGBA"),
            size: extent(canvas),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&TextureViewDescriptor::default());
        let padded_row = (canvas.row_bytes() as u32).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let staging = device.create_buffer(&BufferDescriptor {
            label: Some("Scout readback"),
            size: u64::from(padded_row) * u64::from(canvas.height),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layers = art::scout()
            .into_iter()
            .map(|layer| {
                let brush = match layer.paint {
                    Paint::Solid(rgb) => Brush::Solid(color(rgb)),
                    Paint::Chassis(top, bottom) => Brush::Gradient(
                        Gradient::new_linear((0., top), (0., bottom))
                            .with_stops([color(art::LIGHT), color(art::STEEL)]),
                    ),
                };
                (layer.path, brush, layer.link)
            })
            .collect();
        Ok(Self {
            canvas,
            device,
            queue,
            renderer,
            scene: Scene::new(),
            layers,
            target,
            view,
            staging,
            padded_row,
            pixels: canvas.rgba_buffer(),
        })
    }

    /// Render and wait for tightly packed, top-down RGBA8 pixels.
    pub fn render(&mut self, frame: &Frame) -> RenderResult<&[u8]> {
        autoreleasepool(|_| self.draw(frame))?;
        Ok(&self.pixels)
    }

    fn draw(&mut self, frame: &Frame) -> RenderResult<()> {
        self.scene.reset();
        let viewport = self.canvas.transform();
        for (path, brush, link) in &self.layers {
            self.scene.fill(
                Fill::NonZero,
                viewport * frame.transform(*link),
                brush,
                None,
                path,
            );
        }
        self.renderer.render_to_texture(
            &self.device,
            &self.queue,
            &self.scene,
            &self.view,
            &RenderParams {
                base_color: color(art::BACKGROUND),
                width: self.canvas.width,
                height: self.canvas.height,
                antialiasing_method: AaConfig::Area,
            },
        )?;

        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded_row),
                    rows_per_image: None,
                },
            },
            extent(self.canvas),
        );
        let submission = self.queue.submit([encoder.finish()]);
        let slice = self.staging.slice(..);
        let (send, receive) = mpsc::channel();
        slice.map_async(MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        self.device.poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(10)),
        })?;
        receive.try_recv()??;

        {
            let mapped = slice.get_mapped_range()?;
            let stride = self.canvas.row_bytes();
            for (src, dst) in mapped
                .chunks_exact(self.padded_row as usize)
                .zip(self.pixels.chunks_exact_mut(stride))
            {
                dst.copy_from_slice(&src[..stride]);
            }
        }
        self.staging.unmap();
        Ok(())
    }
}

fn extent(canvas: Canvas) -> Extent3d {
    Extent3d {
        width: canvas.width,
        height: canvas.height,
        depth_or_array_layers: 1,
    }
}

fn color([r, g, b]: Rgb) -> Color {
    Color::from_rgb8(r, g, b)
}
