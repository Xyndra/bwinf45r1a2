use std::collections::HashMap;

use crate::Color;

/// All of (0.2, 0.2, 0.8, -0.8) result in 0.2
fn frac(x: f32) -> f32 {
    let r = x.rem_euclid(1.0);
    if r > 0.5 { 1.0 - r } else { r }
}

/// Similarity between two LCH colors normalized to [0, 1] for every value
pub fn similarity(a: &Color, b: &Color) -> f32 {
    let l_diff = a.0[0] - b.0[0];
    let c_diff = a.0[1] - b.0[1];
    let h_diff = frac(a.0[2] - b.0[2]);

    (l_diff * l_diff + c_diff * c_diff + h_diff * h_diff).sqrt()
}

pub fn similarity_sets(a: &HashMap<Color, usize>, b: &HashMap<Color, usize>) -> f32 {
    todo!()
}
