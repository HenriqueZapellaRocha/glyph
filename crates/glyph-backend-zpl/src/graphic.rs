use std::fmt::Write;

use glyph_core::engine::BackendError;
use glyph_core::ir::Image;
use image::ImageFormat;
use image::imageops::FilterType;

use super::{dots, error};

pub(super) fn append(
    output: &mut String,
    image: &Image,
    bytes: &[u8],
    density: f64,
) -> Result<(), BackendError> {
    let x = dots(image.x, density)?;
    let y = dots(image.y, density)?;
    let width = dots(image.width, density)?.max(1) as u32;
    let height = dots(image.height, density)?.max(1) as u32;
    let bytes_per_row = (width as usize).div_ceil(8);
    let total = bytes_per_row
        .checked_mul(height as usize)
        .ok_or_else(|| error("ZPL image is too large"))?;
    if total > 99_999 {
        return Err(error("ZPL image exceeds the ^GFA size limit"));
    }
    let decoded = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|reason| error(format!("invalid PNG image: {reason}")))?;
    let pixels = decoded
        .resize_exact(width, height, FilterType::Nearest)
        .to_rgba8();
    let mut bitmap = vec![0_u8; total];
    for (pixel_x, pixel_y, pixel) in pixels.enumerate_pixels() {
        let alpha = u32::from(pixel[3]);
        let gray =
            (u32::from(pixel[0]) * 299 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 114)
                / 1000;
        // ^GFA is one bit per pixel; transparent pixels are white paper.
        let blended = (gray * alpha + 255 * (255 - alpha)) / 255;
        if blended < 128 {
            let offset = pixel_y as usize * bytes_per_row + pixel_x as usize / 8;
            bitmap[offset] |= 0x80 >> (pixel_x % 8);
        }
    }
    write!(output, "^FO{x},{y}^GFA,{total},{total},{bytes_per_row},")
        .map_err(|_| error("could not write ZPL image header"))?;
    for byte in bitmap {
        write!(output, "{byte:02X}").map_err(|_| error("could not write ZPL image data"))?;
    }
    output.push_str("^FS\n");
    Ok(())
}
