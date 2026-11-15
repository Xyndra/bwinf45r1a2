//! Bind group layout entries and bind group construction helpers.

pub fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub fn texture_entry(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

pub fn storage_texture_entry(
    binding: u32,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba8Unorm,
            view_dimension,
        },
        count: None,
    }
}

pub fn storage_buffer_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Layout entry for a `bindings` kind of [`crate::gpu::pass`].
#[macro_export]
macro_rules! layout {
    ($binding:literal, texture) => {
        $crate::gpu::bindings::texture_entry($binding, wgpu::TextureViewDimension::D2)
    };
    ($binding:literal, texture_array) => {
        $crate::gpu::bindings::texture_entry($binding, wgpu::TextureViewDimension::D2Array)
    };
    ($binding:literal, storage) => {
        $crate::gpu::bindings::storage_texture_entry($binding, wgpu::TextureViewDimension::D2)
    };
    ($binding:literal, storage_array) => {
        $crate::gpu::bindings::storage_texture_entry($binding, wgpu::TextureViewDimension::D2Array)
    };
    ($binding:literal, read) => {
        $crate::gpu::bindings::storage_buffer_entry($binding, true)
    };
    ($binding:literal, read_write) => {
        $crate::gpu::bindings::storage_buffer_entry($binding, false)
    };
}

pub use layout;

/// Bind group entry for a `bindings` kind of [`crate::gpu::pass`].
#[macro_export]
macro_rules! entry {
    ($binding:literal, texture, $resource:expr) => {
        $crate::gpu::bindings::view_entry($binding, $resource)
    };
    ($binding:literal, texture_array, $resource:expr) => {
        $crate::gpu::bindings::view_entry($binding, $resource)
    };
    ($binding:literal, storage, $resource:expr) => {
        $crate::gpu::bindings::view_entry($binding, $resource)
    };
    ($binding:literal, storage_array, $resource:expr) => {
        $crate::gpu::bindings::view_entry($binding, $resource)
    };
    ($binding:literal, read, $resource:expr) => {
        $crate::gpu::bindings::buffer_entry($binding, &$resource)
    };
    ($binding:literal, read_write, $resource:expr) => {
        $crate::gpu::bindings::buffer_entry($binding, &$resource)
    };
}

pub use entry;

pub fn view_entry(binding: u32, resource: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(resource),
    }
}

pub fn buffer_entry(binding: u32, resource: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: resource.as_entire_binding(),
    }
}
