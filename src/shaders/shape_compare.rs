use anyhow::Result;

use crate::flags::color::ROTATIONS;
use crate::gpu::{pass, util};

const COMPARE_TILE: u32 = 32;
const NORMALIZE_WORKGROUP: u32 = 64;

pass! {
    /// Computes normalized edge similarities for every unordered layer pair and rotation.
    pub ShapeComparePass {
        shader "shape_compare",
        args { width: u32, height: u32, layers: u32, edges: &wgpu::TextureView },
        let {
            pair_count = layers * (layers - 1) / 2,
            score_bytes = pair_count as u64 * ROTATIONS as u64 * 4,
        },
        params { width: u32, height: u32, layers: u32, pair_count: u32, },
        buffers {
            sums: storage copy_dst = score_bytes,
            totals: storage copy_dst = layers as u64 * 4,
            scores: storage copy_src = score_bytes,
            staging: readback = score_bytes.div_ceil(8) * 8,
        },
        clear { sums, totals, },
        bindings {
            1 texture_array edges,
            2 read_write sums,
            3 read_write totals,
            4 read_write scores,
        },
        steps {
            layer_totals = [width.div_ceil(COMPARE_TILE), height.div_ceil(COMPARE_TILE), layers],
            compare = [width.div_ceil(COMPARE_TILE), height.div_ceil(COMPARE_TILE), pair_count],
            normalize = [pair_count.div_ceil(NORMALIZE_WORKGROUP), 1, 1],
        },
    }
}

impl ShapeComparePass {
    pub fn encode_readback(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_buffer_to_buffer(
            &self.scores,
            0,
            &self.staging,
            0,
            self.params.pair_count as u64 * ROTATIONS as u64 * 4,
        );
    }

    pub fn read_scores(&self, device: &wgpu::Device) -> Result<Vec<[f32; ROTATIONS]>> {
        let bytes = self.params.pair_count as u64 * ROTATIONS as u64 * 4;
        util::read_buffer(device, &self.staging, bytes.div_ceil(8) * 8, |data| {
            data[..bytes as usize]
                .chunks_exact(4 * ROTATIONS)
                .map(|chunk| {
                    let mut scores = [0.0; ROTATIONS];
                    for (score, value) in scores.iter_mut().zip(chunk.chunks_exact(4)) {
                        *score = f32::from_ne_bytes(value.try_into().expect("4-byte score"));
                    }
                    scores
                })
                .collect()
        })
    }
}
