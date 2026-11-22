use crate::gpu::pass;
use crate::gpu::util;
use image::RgbaImage;

pass! {
    /// Sobel edge detection on the luma channel.
    ///
    /// The opaque bounding box of the input is stretched onto the full output,
    /// so differently sized (letterboxed) flags share one shape coordinate
    /// system and the transparent padding contributes no edges.
    pub SobelPass {
        shader "sobel",
        args { width: u32, height: u32, shape_size: u32 },
        params {
            width: u32 = shape_size,
            height: u32 = shape_size,
            input_width: u32 = width,
            input_height: u32 = height,
            origin_x: f32 = 0.0,
            origin_y: f32 = 0.0,
            scale_x: f32 = 1.0,
            scale_y: f32 = 1.0,
        },
        textures { input = [width, height, 1], output = [shape_size, shape_size, 1], },
        bindings { 1 texture &input.view, 2 storage &output.view, },
        steps { sobel = [shape_size.div_ceil(8), shape_size.div_ceil(8), 1], },
    }
}

impl SobelPass {
    pub fn upload(&self, queue: &wgpu::Queue, image: &RgbaImage) {
        util::upload_rgba(queue, &self.input.texture, image);

        let (x0, y0, x1, y1) = util::opaque_bounds(image);
        let mut params = self.params;
        params.origin_x = x0 as f32;
        params.origin_y = y0 as f32;
        params.scale_x = (x1 - x0 - 1) as f32 / params.width.saturating_sub(1).max(1) as f32;
        params.scale_y = (y1 - y0 - 1) as f32 / params.height.saturating_sub(1).max(1) as f32;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
    }
}
