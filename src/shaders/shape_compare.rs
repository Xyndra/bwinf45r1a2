use anyhow::Result;

use crate::gpu::{pass, util};

const COMPARE_TILE: u32 = 32;

pass! {
    /// Sums absolute edge differences over every unordered pair of layers.
    pub ShapeComparePass {
        shader "shape_compare",
        args { width: u32, height: u32, layers: u32, edges: &wgpu::TextureView },
        let { pair_count = layers * (layers - 1) / 2, },
        params { width: u32, height: u32, layers: u32, pair_count: u32, },
        buffers {
            sums: storage copy_src copy_dst = pair_count as u64 * 4,
            staging: readback = (pair_count as u64 * 4).div_ceil(8) * 8,
        },
        clear { sums, },
        bindings { 1 texture_array edges, 2 read_write sums, },
        steps { compare = [width.div_ceil(COMPARE_TILE), height.div_ceil(COMPARE_TILE), pair_count], },
    }
}

impl ShapeComparePass {
    pub fn encode_readback(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_buffer_to_buffer(
            &self.sums,
            0,
            &self.staging,
            0,
            self.params.pair_count as u64 * 4,
        );
    }

    pub fn read_sums(&self, device: &wgpu::Device) -> Result<Vec<u32>> {
        let sums_bytes = self.params.pair_count as u64 * 4;
        util::read_buffer(device, &self.staging, sums_bytes.div_ceil(8) * 8, |data| {
            data[..sums_bytes as usize]
                .chunks_exact(4)
                .map(|chunk| u32::from_ne_bytes(chunk.try_into().expect("4-byte sum")))
                .collect()
        })
    }
}
