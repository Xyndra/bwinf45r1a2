//! Reusable wgpu plumbing shared by all compute passes.

use std::sync::mpsc;

use anyhow::{Context, Result, anyhow};
use bytemuck::Pod;
use image::RgbaImage;

pub struct ComputeShader {
    pub layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
}

impl ComputeShader {
    pub fn new(
        device: &wgpu::Device,
        label: &str,
        source: &str,
        entries: &[wgpu::BindGroupLayoutEntry],
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        Self {
            layout,
            pipeline_layout,
            module,
        }
    }

    pub fn pipeline(&self, device: &wgpu::Device, entry_point: &str) -> wgpu::ComputePipeline {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry_point),
            layout: Some(&self.pipeline_layout),
            module: &self.module,
            entry_point: Some(entry_point),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        })
    }
}

pub fn texture(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    layers: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage,
        view_formats: &[],
    })
}

pub fn create_buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

pub fn uniform_buffer<T: Pod>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    value: &T,
) -> wgpu::Buffer {
    let buffer = create_buffer(
        device,
        label,
        size_of::<T>() as u64,
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    );
    queue.write_buffer(&buffer, 0, bytemuck::bytes_of(value));
    buffer
}

pub fn opaque_bounds(image: &RgbaImage) -> (u32, u32, u32, u32) {
    let (width, height) = image.dimensions();
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] >= 128 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if min_x > max_x {
        (0, 0, width, height)
    } else {
        (min_x, min_y, max_x + 1, max_y + 1)
    }
}

pub fn upload_rgba(queue: &wgpu::Queue, texture: &wgpu::Texture, image: &RgbaImage) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        image.as_raw(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 4),
            rows_per_image: Some(texture.height()),
        },
        wgpu::Extent3d {
            width: texture.width(),
            height: texture.height(),
            depth_or_array_layers: 1,
        },
    );
}

pub fn read_buffer<T>(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
    map_size: u64,
    read: impl FnOnce(&[u8]) -> T,
) -> Result<T> {
    let (sender, receiver) = mpsc::channel();
    buffer
        .slice(0..map_size)
        .map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| anyhow!("GPU poll failed: {error:?}"))?;
    receiver
        .recv()
        .context("buffer map callback was dropped")?
        .map_err(|error| anyhow!("buffer map failed: {error:?}"))?;

    let result = {
        let view = buffer.slice(0..map_size).get_mapped_range();
        read(&view)
    };
    buffer.unmap();
    Ok(result)
}

/// Creates a `storage` buffer (with usage flags like `copy_src`) or a
/// `readback` buffer, used by [`crate::gpu::pass`].
#[macro_export]
macro_rules! buffer {
    ($device:expr, $label:expr, storage $($flags:ident)*, $size:expr) => {
        $crate::gpu::util::create_buffer(
            $device,
            $label,
            $size,
            wgpu::BufferUsages::STORAGE $(| $crate::gpu::util::usage_flag!($flags))*,
        )
    };
    ($device:expr, $label:expr, readback, $size:expr) => {
        $crate::gpu::util::create_buffer(
            $device,
            $label,
            $size,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        )
    };
}

pub use buffer;

#[macro_export]
macro_rules! usage_flag {
    (copy_src) => {
        wgpu::BufferUsages::COPY_SRC
    };
    (copy_dst) => {
        wgpu::BufferUsages::COPY_DST
    };
}

pub use usage_flag;
