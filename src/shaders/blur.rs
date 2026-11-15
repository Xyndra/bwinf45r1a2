use crate::gpu::pass;

pass! {
    /// Separable box blur: the horizontal half goes into a temporary GPU
    /// buffer, the vertical half into one edge-array layer per flag.
    pub BlurPass {
        shader "blur",
        args { width: u32, height: u32, layers: u32, radius: u32, input: &wgpu::TextureView },
        params { width: u32, height: u32, radius: u32, layer: u32 = 0, },
        textures { edges = [width, height, layers], },
        buffers { temp: storage = width as u64 * height as u64 * 4, },
        bindings { 1 texture input, 2 read_write temp, 3 storage_array &edges.view, },
        steps {
            blur_horizontal = [width.div_ceil(8), height.div_ceil(8), 1],
            blur_vertical = [width.div_ceil(8), height.div_ceil(8), 1],
        },
    }
}

impl BlurPass {
    pub fn set_layer(&self, queue: &wgpu::Queue, layer: u32) {
        let mut params = self.params;
        params.layer = layer;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
    }
}
