use std::cmp::Ordering;
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use image::{ImageReader, RgbaImage};

use super::color::{self, ColorGroup, ROTATIONS};

pub const FLAG_DIR: &str = "Flaggen_neu";

const EDGE_SHAPE_WEIGHT: f32 = 0.7;
const FOCAL_WEIGHT: f32 = 0.05;
const SPREAD_WEIGHT: f32 = 0.25;

#[derive(PartialEq, PartialOrd)]
pub struct Flag {
    pub name: String,
    pub groups: Vec<ColorGroup>,
}

#[derive(PartialEq)]
pub struct Pair<'a> {
    pub left: &'a Flag,
    pub right: &'a Flag,
    pub color: f32,
    pub shape: f32,
}

impl Display for Pair<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} <- ({:.2}, {:.2}) -> {}",
            self.left.name, self.color, self.shape, self.right.name
        )
    }
}

impl PartialOrd for Pair<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let a = self.color + self.shape;
        let b = other.color + other.shape;

        match a.partial_cmp(&b) {
            Some(core::cmp::Ordering::Equal) => {}
            ord => return ord,
        }
        match self.left.partial_cmp(other.left) {
            Some(core::cmp::Ordering::Equal) => {}
            ord => return ord,
        }
        self.right.partial_cmp(other.right)
    }
}

pub fn paths() -> Result<Vec<PathBuf>> {
    let mut paths = fs::read_dir(FLAG_DIR)
        .with_context(|| format!("failed to read {FLAG_DIR}"))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("png"))
        })
        .collect::<Vec<_>>();
    paths.sort();
    Ok(paths)
}

pub fn load(path: &Path, expected: (u32, u32)) -> Result<(String, RgbaImage)> {
    let name = path
        .file_prefix()
        .map(|name| name.to_string_lossy().into_owned())
        .context("could not get file name")?;
    let image = ImageReader::open(path)
        .with_context(|| format!("failed to open {}", path.display()))?
        .decode()
        .with_context(|| format!("failed to decode {}", path.display()))?
        .to_rgba8();
    if image.dimensions() != expected {
        bail!("image dimensions of {name} are different from the others");
    }
    Ok((name, image))
}

pub fn compare_all<'a>(
    flags: &'a [Flag],
    shape_scores: &[[f32; ROTATIONS]],
) -> Result<Vec<Pair<'a>>> {
    let expected = flags.len() * flags.len().saturating_sub(1) / 2;
    if shape_scores.len() != expected {
        bail!(
            "expected {expected} shape scores, but got {}",
            shape_scores.len()
        );
    }

    let mut pairs = Vec::with_capacity(expected);
    let mut scores = shape_scores.iter();
    for left in 0..flags.len() {
        for right in (left + 1)..flags.len() {
            let edge_scores = scores.next().expect("shape score count was validated");
            let similarity = color::similarity(&flags[left].groups, &flags[right].groups);

            let mut best_rotation = 0;
            let mut best = f32::NEG_INFINITY;
            for (rotation, &edge) in edge_scores.iter().enumerate() {
                let score = EDGE_SHAPE_WEIGHT * edge + FOCAL_WEIGHT * similarity.focal[rotation];
                if score > best {
                    best = score;
                    best_rotation = rotation;
                }
            }

            let shape = EDGE_SHAPE_WEIGHT * edge_scores[best_rotation]
                + FOCAL_WEIGHT * similarity.focal[best_rotation]
                + SPREAD_WEIGHT * similarity.spread;
            pairs.push(Pair {
                left: &flags[left],
                right: &flags[right],
                color: similarity.color,
                shape,
            });
        }
    }
    Ok(pairs)
}
