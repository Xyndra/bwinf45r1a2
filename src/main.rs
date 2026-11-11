use std::hash::Hash;
use std::{collections::HashMap, fs, path::PathBuf};

mod lch_similarity;
mod to_lch;
use anyhow::Result;
use image::ImageReader;

use crate::lch_similarity::similarity_sets;

#[derive(Debug, PartialEq)]
struct Color([f32; 3]);
impl Eq for Color {}
impl Hash for Color {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0[0].to_bits().hash(state);
        self.0[1].to_bits().hash(state);
        self.0[2].to_bits().hash(state);
    }
}

fn main() -> Result<()> {
    let flags: Vec<PathBuf> = fs::read_dir("./Flaggen_neu")?
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .collect();
    let mut colors: Vec<(String, HashMap<Color, usize>)> = vec![];
    for flag in flags {
        let img = ImageReader::open(&flag)?.decode()?.to_rgba8();
        let mut color_set: HashMap<Color, usize> = HashMap::new();
        fn add_or_inc(color: Color, color_set: &mut HashMap<Color, usize>) {
            if color_set.contains_key(&color) {
                *color_set.get_mut(&color).unwrap() += 1;
            } else {
                color_set.insert(color, 1);
            }
        }
        to_lch::to_lch(img).iter().for_each(|c| {
            add_or_inc(Color(*c), &mut color_set);
        });
        colors.push((flag.to_str().unwrap().to_string(), color_set));
    }
    let mut closeness: HashMap<String, Vec<(String, f32)>> = HashMap::new();
    for (name, _) in &colors {
        closeness.insert(name.clone(), vec![]);
    }

    let color_iter = colors.iter();
    for (i, (name, colorset)) in color_iter.enumerate() {
        for (name2, colorset2) in &colors[i..] {
            let similarity = similarity_sets(colorset, colorset2);
            closeness
                .get_mut(name)
                .unwrap()
                .push((name2.clone(), similarity));
            closeness
                .get_mut(name2)
                .unwrap()
                .push((name.clone(), similarity));
        }
    }
    for (_, others) in closeness.iter_mut() {
        others.sort_unstable_by(|o1, o2| o1.1.total_cmp(&o2.1));
    }
    println!("Hello, world!");
    Ok(())
}
