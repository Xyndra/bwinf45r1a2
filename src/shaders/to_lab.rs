use anyhow::Result;
use image::RgbaImage;

use crate::flags::color::{BinParams, ColorGroup, MAX_GPU_GROUPS, MAX_GROUPS, MIN_GROUP_COVERAGE};
use crate::gpu::{pass, util};

const WORKGROUP_SIZE: u32 = 8;
const COMPACT_WORKGROUP_SIZE: u32 = 64;
const CELL_SIZE: u64 = size_of::<[u32; 7]>() as u64;
const GROUP_SIZE: u64 = size_of::<ColorGroup>() as u64;
const GROUPS_OFFSET: u64 = 8;
const GROUPS_BYTES: u64 = MAX_GPU_GROUPS as u64 * GROUP_SIZE;
const READBACK_BYTES: u64 = (GROUPS_OFFSET + GROUPS_BYTES).div_ceil(8) * 8;

pass! {
    /// Color grouping: accumulate sRGB bins, then convert their means to Oklab.
    pub ColorPass {
        shader "to_lab",
        args { width: u32, height: u32, bins: BinParams, input: &wgpu::TextureView },
        let { cell_count = bins.r_bins * bins.g_bins * bins.b_bins, },
        params {
            width: u32,
            height: u32,
            r_bins: u32 = bins.r_bins,
            g_bins: u32 = bins.g_bins,
            b_bins: u32 = bins.b_bins,
            max_groups: u32 = MAX_GPU_GROUPS as u32,
            min_coverage: f32 = MIN_GROUP_COVERAGE,
            origin_x: f32 = 0.0,
            origin_y: f32 = 0.0,
            scale_x: f32 = 1.0,
            scale_y: f32 = 1.0,
        },
        buffers {
            cells: storage copy_dst = cell_count as u64 * CELL_SIZE,
            total: storage copy_dst = 4,
            group_count: storage copy_dst copy_src = 4,
            groups: storage copy_src = GROUPS_BYTES,
            bin_indices: storage = width as u64 * height as u64 * 4,
            staging: readback = READBACK_BYTES,
        },
        clear { cells, total, group_count, },
        bindings {
            1 texture input,
            2 read_write cells,
            3 read_write total,
            4 read_write group_count,
            5 read_write groups,
            6 read_write bin_indices,
        },
        steps {
            accumulate = [width.div_ceil(WORKGROUP_SIZE), height.div_ceil(WORKGROUP_SIZE), 1],
            spread = [width.div_ceil(WORKGROUP_SIZE), height.div_ceil(WORKGROUP_SIZE), 1],
            compact = [cell_count.div_ceil(COMPACT_WORKGROUP_SIZE), 1, 1],
        },
    }
}

impl ColorPass {
    pub fn set_bounds(&self, queue: &wgpu::Queue, image: &RgbaImage) {
        let (x0, y0, x1, y1) = util::opaque_bounds(image);
        let mut params = self.params;
        params.origin_x = x0 as f32;
        params.origin_y = y0 as f32;
        params.scale_x = (x1 - x0 - 1).max(1) as f32;
        params.scale_y = (y1 - y0 - 1).max(1) as f32;
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&params));
    }

    pub fn encode_readback(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_buffer_to_buffer(&self.group_count, 0, &self.staging, 0, 4);
        encoder.copy_buffer_to_buffer(&self.groups, 0, &self.staging, GROUPS_OFFSET, GROUPS_BYTES);
    }

    pub fn read_groups(&self, device: &wgpu::Device) -> Result<Vec<ColorGroup>> {
        let mut groups = util::read_buffer(device, &self.staging, READBACK_BYTES, |data| {
            let count = u32::from_ne_bytes(data[0..4].try_into().expect("4-byte group count"))
                .min(MAX_GPU_GROUPS as u32) as usize;
            let end = GROUPS_OFFSET as usize + count * GROUP_SIZE as usize;
            bytemuck::cast_slice::<u8, ColorGroup>(&data[GROUPS_OFFSET as usize..end]).to_vec()
        })?;

        groups.sort_unstable_by(|left, right| right.coverage.total_cmp(&left.coverage));
        groups.truncate(MAX_GROUPS);
        Ok(groups)
    }
}
