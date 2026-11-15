use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use image::{ImageReader, RgbaImage};

use super::color::{self, ColorGroup};

pub const FLAG_DIR: &str = "Flaggen_neu";

pub struct Flag {
    pub name: String,
    pub groups: Vec<ColorGroup>,
}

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
        .file_name()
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
    shape_sums: &[u32],
    width: u32,
    height: u32,
) -> Result<Vec<Pair<'a>>> {
    let expected = flags.len() * flags.len().saturating_sub(1) / 2;
    if shape_sums.len() != expected {
        bail!(
            "expected {expected} shape sums, but got {}",
            shape_sums.len()
        );
    }

    let pixel_max = width as u64 * height as u64 * 255;
    let mut pairs = Vec::with_capacity(expected);
    let mut sums = shape_sums.iter();
    for left in 0..flags.len() {
        for right in (left + 1)..flags.len() {
            let difference = *sums.next().expect("shape sum count was validated");
            pairs.push(Pair {
                left: &flags[left],
                right: &flags[right],
                color: color::similarity(&flags[left].groups, &flags[right].groups),
                shape: 1.0 - difference as f32 / pixel_max as f32,
            });
        }
    }
    Ok(pairs)
}
