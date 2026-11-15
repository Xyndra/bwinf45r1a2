use std::time::Instant;

use anyhow::{Context, Result, bail};
use image::image_dimensions;

use a2::flags::color::BinParams;
use a2::flags::{self, Flag};
use a2::gpu::Engine;

fn main() -> Result<()> {
    let start = Instant::now();
    let paths = flags::paths()?;
    if paths.is_empty() {
        bail!("no flag images found in {}", flags::FLAG_DIR);
    }

    let (width, height) = image_dimensions(&paths[0])
        .with_context(|| format!("failed to read dimensions of {}", paths[0].display()))?;
    let engine = Engine::new(width, height, paths.len() as u32, BinParams::default())?;
    let setup = start.elapsed().as_secs_f64();

    let mut flags = Vec::with_capacity(paths.len());
    for (index, path) in paths.iter().enumerate() {
        let (name, image) = flags::load(path, (width, height))?;
        let groups = engine
            .process(&image, index as u32)
            .with_context(|| format!("failed to process {name}"))?;

        let summary = groups
            .iter()
            .take(4)
            .map(|group| format!("{} ({:.1}%)", group.hex(), group.coverage * 100.0))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "[{:>3}/{:>3}] {}: {}",
            index + 1,
            paths.len(),
            name,
            summary
        );

        flags.push(Flag { name, groups });
    }

    let shape_sums = engine
        .compare_shape()
        .context("failed to compare shapes on the GPU")?;
    let pairs = flags::compare_all(&flags, &shape_sums, width, height)?;
    if let Some(pair) = pairs.first() {
        println!("{pair}");
    }

    println!(
        "\nProcessed {} flags in {:.2}s. ({:.2}s setup)",
        flags.len(),
        start.elapsed().as_secs_f64(),
        setup
    );

    Ok(())
}
