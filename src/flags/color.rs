use bytemuck::{Pod, Zeroable};
use palette::{IntoColor, Oklab, Srgb};

pub const MAX_GROUPS: usize = 8;
pub const MAX_GPU_GROUPS: usize = 32;
pub const MIN_GROUP_COVERAGE: f32 = 0.002;
pub const ROTATIONS: usize = 4;

const SPREAD_RANGE: f32 = 0.5;
const DARK_LIGHTNESS: f32 = 0.15;
const LIGHTNESS_WEIGHT: f32 = 0.25;
const ACHROMATIC_CHROMA: f32 = 0.04;
const MAX_CANDIDATES: usize = MAX_GROUPS * MAX_GROUPS;

#[derive(Clone, Copy, Debug)]
pub struct BinParams {
    pub r_bins: u32,
    pub g_bins: u32,
    pub b_bins: u32,
}

impl Default for BinParams {
    fn default() -> Self {
        Self {
            r_bins: 8,
            g_bins: 8,
            b_bins: 8,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq, PartialOrd)]
pub struct ColorGroup {
    pub lab: [f32; 3],
    pub coverage: f32,
    pub focal: [f32; 2],
    pub spread: f32,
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

fn distances(a: &ColorGroup, b: &ColorGroup) -> (f32, f32, f32) {
    let lab_distance = if a.lab[0] < DARK_LIGHTNESS && b.lab[0] < DARK_LIGHTNESS {
        0.0
    } else {
        let chroma = a.lab[1].hypot(a.lab[2]).min(b.lab[1].hypot(b.lab[2]));
        let lightness_weight = if chroma < ACHROMATIC_CHROMA {
            1.0
        } else {
            LIGHTNESS_WEIGHT
        };
        let dl = (a.lab[0] - b.lab[0]) * lightness_weight;
        let da = a.lab[1] - b.lab[1];
        let db = a.lab[2] - b.lab[2];
        (dl * dl + da * da + db * db).sqrt()
    };
    let dx = a.focal[0] - b.focal[0];
    let dy = a.focal[1] - b.focal[1];
    let focal_distance = (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2;
    let spread_distance = (a.spread - b.spread).abs();
    (lab_distance, focal_distance, spread_distance)
}

fn rotate_focal(focal: [f32; 2], rotation: usize) -> [f32; 2] {
    let [x, y] = focal;
    match rotation {
        1 => [y, 1.0 - x],
        2 => [1.0 - x, 1.0 - y],
        3 => [1.0 - y, x],
        _ => focal,
    }
}

pub struct Similarity {
    pub color: f32,
    pub focal: [f32; ROTATIONS],
    pub spread: f32,
}

pub fn similarity(a: &[ColorGroup], b: &[ColorGroup]) -> Similarity {
    if a.is_empty() && b.is_empty() {
        return Similarity {
            color: 1.0,
            focal: [1.0; ROTATIONS],
            spread: 1.0,
        };
    }
    if a.is_empty() || b.is_empty() {
        return Similarity {
            color: 0.0,
            focal: [0.0; ROTATIONS],
            spread: 0.0,
        };
    }

    let mut candidates = [(0.0f32, 0.0f32, 0.0f32, 0usize, 0usize); MAX_CANDIDATES];
    let mut candidate_count = 0;
    for (i, left) in a.iter().take(MAX_GROUPS).enumerate() {
        for (j, right) in b.iter().take(MAX_GROUPS).enumerate() {
            let (lab_distance, focal_distance, spread_distance) = distances(left, right);
            candidates[candidate_count] = (lab_distance, focal_distance, spread_distance, i, j);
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
    let mut matched_color = 0.0;
    let mut matched_focal = [0.0; ROTATIONS];
    let mut matched_spread = 0.0;
    let mut matched_weight = 0.0;
    for &(color_distance, _, spread_dist, i, j) in candidates.iter() {
        if used_a[i] || used_b[j] {
            continue;
        }
        used_a[i] = true;
        used_b[j] = true;

        let weight = a[i].coverage.min(b[j].coverage);
        matched_color += weight * (1.0 - color_distance.clamp(0.0, 1.0));
        for (rotation, matched) in matched_focal.iter_mut().enumerate() {
            let [focal_x, focal_y] = rotate_focal(a[i].focal, rotation);
            let dx = focal_x - b[j].focal[0];
            let dy = focal_y - b[j].focal[1];
            let distance = (dx * dx + dy * dy).sqrt() / std::f32::consts::SQRT_2;
            *matched += weight * (1.0 - distance.clamp(0.0, 1.0));
        }
        matched_spread += weight * (1.0 - (spread_dist / SPREAD_RANGE).clamp(0.0, 1.0));
        matched_weight += weight;
    }

    let total_a: f32 = a.iter().map(|group| group.coverage).sum();
    let total_b: f32 = b.iter().map(|group| group.coverage).sum();
    let total = total_a.max(total_b).max(f32::EPSILON);
    let matched_weight = matched_weight.max(f32::EPSILON);
    let focal =
        std::array::from_fn(|rotation| (matched_focal[rotation] / matched_weight).clamp(0.0, 1.0));
    Similarity {
        color: (matched_color / total).clamp(0.0, 1.0),
        focal,
        spread: (matched_spread / matched_weight).clamp(0.0, 1.0),
    }
}
