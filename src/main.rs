use std::io::{Write, stdin, stdout};
use std::time::Instant;

use anyhow::{Context, Result, bail};
use image::image_dimensions;

use a2::flags::color::BinParams;
use a2::flags::{self, Flag, Pair};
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

        println!("[{:>3}/{:>3}] {}", index + 1, paths.len(), name);

        flags.push(Flag { name, groups });
    }

    let shape_scores = engine
        .compare_shape()
        .context("failed to compare shapes on the GPU")?;
    let mut pairs = flags::compare_all(&flags, &shape_scores)?;
    // Sort by similarity
    pairs.sort_by(|a, b| b.partial_cmp(a).expect("pairs contained NaN"));

    // top ten
    println!("Top 10:");
    pairs.iter().take(10).for_each(|p| println!("{}", p));
    println!();
    // most similar
    for country in ["Deutschland", "Costa Rica", "Peru", "Nepal"] {
        println!("5 ähnlichste zu {}:", country);
        pairs
            .iter()
            .filter(|p| p.left.name == country || p.right.name == country)
            .take(5)
            .for_each(|p| println!("{}", p));
        println!();
    }

    println!(
        "\n{} Flaggen in {:.2}s. ({:.2}s setup) verarbeitet",
        flags.len(),
        start.elapsed().as_secs_f64(),
        setup
    );

    loop {
        print!("Gib einen Flaggennamen ein (oder \"exit\" zum schließen): ");
        stdout().flush()?;
        let mut input = String::new();
        stdin()
            .read_line(&mut input)
            .expect("Eingabe konnte nicht eingelesen werden!");
        input = input.trim().to_string();
        if input == "exit" {
            break;
        } else {
            let top_5: Vec<&Pair> = pairs
                .iter()
                .filter(|p| p.left.name == input || p.right.name == input)
                .take(5)
                .collect();
            if top_5.len() < 5 {
                println!("Flagge {} existiert nicht", input)
            } else {
                println!("5 ähnlichste zu {}:", input);
                top_5.iter().for_each(|p| println!("{}", p));
            }
        }
    }

    Ok(())
}
