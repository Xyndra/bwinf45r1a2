use image::{ImageBuffer, Rgba};
use palette::{IntoColor as _, Oklch, Srgb};

pub(crate) fn to_lch(img: ImageBuffer<Rgba<u8>, Vec<u8>>) -> Vec<[f32; 3]> {
    let (width, height) = img.dimensions();

    // LCH-Werte: L in [0, 100], C und H typischerweise unbeschränkt
    let mut lch_pixels = Vec::with_capacity((width * height) as usize);

    for pixel in img.pixels() {
        let [r, g, b, a] = pixel.0;
        if a == 0 {
            continue;
        }

        let srgb = Srgb::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);

        let lch: Oklch = srgb.into_color();

        lch_pixels.push([lch.l, lch.chroma, lch.hue.into_positive_degrees() / 360.0]);
    }

    lch_pixels
}
