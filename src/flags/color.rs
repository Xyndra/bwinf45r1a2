use bytemuck::{Pod, Zeroable};
use palette::{IntoColor, Oklab, Srgb};

pub const MAX_GROUPS: usize = 8;
pub const MAX_GPU_GROUPS: usize = 32;
pub const MIN_GROUP_COVERAGE: f32 = 0.002;

const FOCAL_WEIGHT: f32 = 0.25;
const DARK_LIGHTNESS: f32 = 0.15;
const MAX_CANDIDATES: usize = MAX_GROUPS * MAX_GROUPS;

#[derive(Clone, Copy, Debug)]
pub struct BinParams {
    pub l_bins: u32,
    pub c_bins: u32,
    pub h_bins: u32,
}

impl Default for BinParams {
    fn default() -> Self {
        Self {
            l_bins: 8,
            c_bins: 5,
            h_bins: 12,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ColorGroup {
    pub lab: [f32; 3],
    pub coverage: f32,
    pub focal: [f32; 2],
}

impl ColorGroup {
    pub fn hex(self) -> String {
        let srgb: Srgb<f32> = Oklab::new(self.lab[0], self.lab[1], self.lab[2]).into_color();
        let r = (srgb.red.clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (srgb.green.clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (srgb.blue.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

fn distances(a: &ColorGroup, b: &ColorGroup) -> (f32, f32) {
    let lab_distance = if a.lab[0] < DARK_LIGHTNESS && b.lab[0] < DARK_LIGHTNESS {
        0.0
    } else {
        let dl = a.lab[0] - b.lab[0];
        let da = a.lab[1] - b.lab[1];
        let db = a.lab[2] - b.lab[2];
        (dl * dl + da * da + db * db).sqrt()
    };
    let dx = a.focal[0] - b.focal[0];
    let dy = a.focal[1] - b.focal[1];
    let focal_distance = (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2;
    (lab_distance, focal_distance)
}

pub fn similarity(a: &[ColorGroup], b: &[ColorGroup]) -> f32 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    let mut candidates = [(0.0f32, 0.0f32, 0usize, 0usize); MAX_CANDIDATES];
    let mut candidate_count = 0;
    for (i, left) in a.iter().take(MAX_GROUPS).enumerate() {
        for (j, right) in b.iter().take(MAX_GROUPS).enumerate() {
            let (lab_distance, focal_distance) = distances(left, right);
            candidates[candidate_count] = (lab_distance, focal_distance, i, j);
            candidate_count += 1;
        }
    }

    let candidates = &mut candidates[..candidate_count];
    candidates.sort_unstable_by(|left, right| {
        left.0
            .total_cmp(&right.0)
            .then_with(|| left.1.total_cmp(&right.1))
    });

    let mut used_a = [false; MAX_GROUPS];
    let mut used_b = [false; MAX_GROUPS];
    let mut matched = 0.0;
    for &(color_distance, focal_dist, i, j) in candidates.iter() {
        if used_a[i] || used_b[j] {
            continue;
        }
        used_a[i] = true;
        used_b[j] = true;

        let color_closeness = 1.0 - color_distance.clamp(0.0, 1.0);
        let focal_closeness = 1.0 - FOCAL_WEIGHT * focal_dist.clamp(0.0, 1.0);
        let weight = a[i].coverage.min(b[j].coverage);
        matched += weight * color_closeness * focal_closeness;
    }

    let total_a: f32 = a.iter().map(|group| group.coverage).sum();
    let total_b: f32 = b.iter().map(|group| group.coverage).sum();
    (matched / total_a.max(total_b).max(f32::EPSILON)).clamp(0.0, 1.0)
}
