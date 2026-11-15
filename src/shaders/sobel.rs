use crate::gpu::pass;
use crate::gpu::util;
use image::RgbaImage;

pass! {
    /// Sobel edge detection on the luma channel.
    pub SobelPass {
        shader "sobel",
        args { width: u32, height: u32 },
        params { width: u32, height: u32 },
        textures { input = [width, height, 1], output = [width, height, 1], },
        bindings { 1 texture &input.view, 2 storage &output.view, },
        steps { sobel = [width.div_ceil(8), height.div_ceil(8), 1], },
    }
}

impl SobelPass {
    pub fn upload(&self, queue: &wgpu::Queue, image: &RgbaImage) {
        util::upload_rgba(queue, &self.input.texture, image);
    }
}
