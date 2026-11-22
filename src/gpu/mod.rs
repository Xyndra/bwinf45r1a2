pub mod bindings;
pub mod util;

use anyhow::{Context, Result, bail};
use image::RgbaImage;

use crate::flags::color::{BinParams, ColorGroup, ROTATIONS};
use crate::shaders::{BlurPass, ColorPass, ShapeComparePass, SobelPass};

const BLUR_RADIUS: u32 = 16;

/// An internally created texture together with its default view.
pub struct Tex {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

impl Tex {
    pub fn new(device: &wgpu::Device, label: &str, width: u32, height: u32, layers: u32) -> Self {
        let texture = util::texture(
            device,
            label,
            width,
            height,
            layers,
            wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }
}

/// A dispatchable pipeline together with its workgroup count.
pub struct Step {
    pub pipeline: wgpu::ComputePipeline,
    pub workgroups: [u32; 3],
}

impl Step {
    pub fn dispatch(&self, pass: &mut wgpu::ComputePass, bind_group: &wgpu::BindGroup) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.dispatch_workgroups(self.workgroups[0], self.workgroups[1], self.workgroups[2]);
    }
}

pub struct Engine {
    device: wgpu::Device,
    queue: wgpu::Queue,
    width: u32,
    height: u32,
    layers: u32,
    sobel: SobelPass,
    blur: BlurPass,
    color: ColorPass,
    shape_compare: Option<ShapeComparePass>,
}

impl Engine {
    pub fn new(width: u32, height: u32, layers: u32, bins: BinParams) -> Result<Self> {
        if width == 0 || height == 0 {
            bail!("image dimensions must be non-zero");
        }
        if layers == 0 {
            bail!("at least one image layer is required");
        }

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .context("no suitable GPU adapter found")?;

        let info = adapter.get_info();
        eprintln!("GPU: {} ({:?})", info.name, info.backend);

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("flag-similarity"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            trace: wgpu::Trace::Off,
        }))
        .context("failed to create GPU device")?;

        let limits = device.limits();
        if width > limits.max_texture_dimension_2d || height > limits.max_texture_dimension_2d {
            bail!(
                "image size {width}x{height} exceeds GPU limit {}",
                limits.max_texture_dimension_2d
            );
        }
        if layers > limits.max_texture_array_layers {
            bail!(
                "{layers} images exceed the GPU texture-array limit of {}",
                limits.max_texture_array_layers
            );
        }
        let pair_count = layers * (layers - 1) / 2;
        if pair_count > limits.max_compute_workgroups_per_dimension {
            bail!("too many shape-comparison pairs for one dispatch");
        }

        let shape_size = width.min(height);
        if shape_size == 0 {
            bail!("shape canvas size must be non-zero");
        }

        let sobel = SobelPass::new(&device, &queue, width, height, shape_size);
        let blur = BlurPass::new(
            &device,
            &queue,
            shape_size,
            shape_size,
            layers,
            BLUR_RADIUS,
            &sobel.output.view,
        );
        let color = ColorPass::new(&device, &queue, width, height, bins, &sobel.input.view);
        let shape_compare = (layers >= 2).then(|| {
            ShapeComparePass::new(
                &device,
                &queue,
                shape_size,
                shape_size,
                layers,
                &blur.edges.view,
            )
        });

        Ok(Self {
            device,
            queue,
            width,
            height,
            layers,
            sobel,
            blur,
            color,
            shape_compare,
        })
    }

    pub fn process(&self, image: &RgbaImage, layer: u32) -> Result<Vec<ColorGroup>> {
        if image.dimensions() != (self.width, self.height) {
            bail!(
                "image is {}x{}, expected {}x{}",
                image.width(),
                image.height(),
                self.width,
                self.height
            );
        }
        if layer >= self.layers {
            bail!("layer {layer} is outside the edge array");
        }

        self.sobel.upload(&self.queue, image);
        self.color.set_bounds(&self.queue, image);
        self.blur.set_layer(&self.queue, layer);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("image-encoder"),
            });
        self.color.clear(&mut encoder);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("image-pass"),
                timestamp_writes: None,
            });
            self.sobel.run(&mut pass);
            self.blur.run(&mut pass);
            self.color.run(&mut pass);
        }
        self.color.encode_readback(&mut encoder);
        self.queue.submit(Some(encoder.finish()));

        self.color.read_groups(&self.device)
    }

    pub fn compare_shape(&self) -> Result<Vec<[f32; ROTATIONS]>> {
        let Some(compare) = &self.shape_compare else {
            return Ok(Vec::new());
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("shape-compare-encoder"),
            });
        compare.clear(&mut encoder);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("shape-compare-pass"),
                timestamp_writes: None,
            });
            compare.run(&mut pass);
        }
        compare.encode_readback(&mut encoder);
        self.queue.submit(Some(encoder.finish()));

        compare.read_scores(&self.device)
    }
}

/// Declarative construction of compute passes.
///
/// [`pass!`] turns a small description into a complete wgpu compute pass: it
/// creates textures, buffers, pipelines and the bind group, and exposes
/// `run`/`clear` methods for the engine. The sections are (in order, all
/// except `params`/`bindings`/`steps` optional):
///
/// - `shader "name"` loads `name.wgsl` next to the invoking file and doubles
///   as the label prefix
/// - `args` are forwarded to `new` after `device` and `queue`; the first two
///   are usually `width`/`height` and may be referenced by all later sections
/// - `let` computes locals usable by the later sections
/// - `params` declares the uniform struct mirrored by the WGSL `Params`;
///   `field: ty` uses the arg/local with the same name, `field: ty = expr` an
///   explicit value
/// - `textures` creates internal textures as [`Tex`], exposed as public
///   fields; dims are `[width, height, layers]`
/// - `buffers` creates buffers, exposed as public fields; kind is `storage`
///   (plus usage flags like `copy_src`) or `readback`
/// - `clear` names buffers cleared by the generated `clear` method
/// - `bindings` maps binding numbers to resources: an arg, a local (`&tex`
///   needs the view: `&tex.view`), or a buffer; kind is `texture`,
///   `texture_array`, `storage`, `storage_array` (views) or `read`/`read_write`
///   (buffers)
/// - `steps` names pipelines after their WGSL entry points with their
///   workgroup counts; `run` dispatches all of them in order
///
/// Binding 0 is always the uniform `params` buffer.
#[macro_export]
macro_rules! pass {
    (
        $(#[$meta:meta])*
        pub $name:ident {
            shader $shader:literal,
            $(args { $($arg:ident : $arg_ty:ty),* $(,)? },)?
            $(let { $($let_name:ident = $let_val:expr),* $(,)? },)?
            params { $($field:ident : $field_ty:ty $(= $field_val:expr)?),* $(,)? },
            $(textures { $($tex:ident = $tex_dims:expr),* $(,)? },)?
            $(buffers {
                $($buf:ident : $buf_kind:ident $($buf_flag:ident)* = $buf_size:expr),* $(,)?
            },)?
            $(clear { $($cleared:ident),* $(,)? },)?
            bindings { $($binding:literal $binding_kind:ident $binding_resource:expr),* $(,)? },
            steps { $($step:ident = $workgroups:expr),+ $(,)? },
        }
    ) => {
        $(#[$meta])*
        pub struct $name {
            pub bind_group: wgpu::BindGroup,
            pub params: Params,
            pub uniform: wgpu::Buffer,
            $( $( pub $tex: $crate::gpu::Tex, )* )?
            $( $( pub $buf: wgpu::Buffer, )* )?
            $( pub $step: $crate::gpu::Step, )*
        }

        /// Uniform parameters mirrored by the WGSL `Params` struct.
        #[repr(C)]
        #[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
        pub struct Params {
            $( pub $field: $field_ty, )*
        }

        impl $name {
            pub fn new(
                device: &wgpu::Device,
                queue: &wgpu::Queue,
                $( $( $arg: $arg_ty, )* )?
            ) -> Self {
                $( $( let $let_name = $let_val; )* )?

                $(
                    $(
                        let $tex = $crate::gpu::Tex::new(
                            device,
                            concat!($shader, "-", stringify!($tex)),
                            $tex_dims[0],
                            $tex_dims[1],
                            $tex_dims[2],
                        );
                    )*
                )?

                $(
                    $(
                        let $buf = $crate::gpu::util::buffer!(
                            device,
                            concat!($shader, "-", stringify!($buf)),
                            $buf_kind $($buf_flag)*,
                            $buf_size
                        );
                    )*
                )?

                let shader = $crate::gpu::util::ComputeShader::new(
                    device,
                    $shader,
                    include_str!(concat!($shader, ".wgsl")),
                    &[
                        $crate::gpu::bindings::uniform_entry(0),
                        $( $crate::gpu::bindings::layout!($binding, $binding_kind), )*
                    ],
                );

                $(
                    let $step = $crate::gpu::Step {
                        pipeline: shader.pipeline(device, stringify!($step)),
                        workgroups: $workgroups,
                    };
                )*

                let params = Params {
                    $( $field $(: $field_val)? , )*
                };
                let uniform = $crate::gpu::util::uniform_buffer(
                    device,
                    queue,
                    concat!($shader, "-params"),
                    &params,
                );

                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(concat!($shader, "-bind-group")),
                    layout: &shader.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniform.as_entire_binding(),
                        },
                        $( $crate::gpu::bindings::entry!($binding, $binding_kind, $binding_resource), )*
                    ],
                });

                Self {
                    bind_group,
                    params,
                    uniform,
                    $( $( $tex, )* )?
                    $( $( $buf, )* )?
                    $( $step, )*
                }
            }

            pub fn run(&self, pass: &mut wgpu::ComputePass) {
                $( self.$step.dispatch(pass, &self.bind_group); )*
            }

            $(
                pub fn clear(&self, encoder: &mut wgpu::CommandEncoder) {
                    $( encoder.clear_buffer(&self.$cleared, 0, None); )*
                }
            )?
        }
    };
}

pub use pass;
