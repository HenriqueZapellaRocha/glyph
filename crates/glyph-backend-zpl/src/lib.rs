use glyph_core::engine::{Backend, BackendError, ValidatedDocument};
use glyph_core::ir::Object;

mod graphic;
mod text;

/// ZPL output for a printer with the configured horizontal and vertical density.
pub struct ZplBackend {
    pub dots_per_mm: f64,
}

inventory::submit! {
    glyph_core::registry::BackendRegistration {
        format: "zpl",
        create: || Box::new(ZplBackend { dots_per_mm: 8.0 }),
    }
}

impl Backend for ZplBackend {
    fn render(&self, scene: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
        if !self.dots_per_mm.is_finite() || self.dots_per_mm <= 0.0 {
            return Err(error("dots_per_mm must be positive and finite"));
        }

        let page_width = dots(scene.document().canvas.width, self.dots_per_mm)?.max(1);
        let page_height = dots(scene.document().canvas.height, self.dots_per_mm)?.max(1);
        let mut output = format!("^XA\n^CI28\n^PW{page_width}\n^LL{page_height}\n");
        for layer in scene.layers() {
            for object in scene.objects_in_layer(layer) {
                match object {
                    Object::Rectangle(rect) => {
                        let x = dots(rect.x, self.dots_per_mm)?;
                        let y = dots(rect.y, self.dots_per_mm)?;
                        let width = dots(rect.width, self.dots_per_mm)?.max(1);
                        let height = dots(rect.height, self.dots_per_mm)?.max(1);
                        let rounding = rect.corner_radius.map_or(String::new(), |radius| {
                            let eighths =
                                (radius * 16.0 / rect.width.min(rect.height)).round() as u8;
                            format!(",{eighths}")
                        });
                        if let Some(fill) = &rect.fill {
                            let color = zpl_color(fill)?;
                            output.push_str(&format!(
                                "^FO{x},{y}^GB{width},{height},{},{color}{rounding}^FS\n",
                                width.min(height)
                            ));
                        }
                        if let Some(stroke) = &rect.stroke {
                            let thickness = dots(stroke.width, self.dots_per_mm)?.max(1);
                            let color = zpl_color(&stroke.color)?;
                            output.push_str(&format!(
                                "^FO{x},{y}^GB{width},{height},{thickness},{color}{rounding}^FS\n"
                            ));
                        }
                    }
                    Object::Line(line) => {
                        if line.x1 != line.x2 && line.y1 != line.y2 {
                            return Err(error("diagonal lines are not supported in ZPL yet"));
                        }
                        let x = dots(line.x1.min(line.x2), self.dots_per_mm)?;
                        let y = dots(line.y1.min(line.y2), self.dots_per_mm)?;
                        let thickness = dots(line.stroke.width, self.dots_per_mm)?.max(1);
                        let width =
                            dots((line.x2 - line.x1).abs(), self.dots_per_mm)?.max(thickness);
                        let height =
                            dots((line.y2 - line.y1).abs(), self.dots_per_mm)?.max(thickness);
                        let color = zpl_color(&line.stroke.color)?;
                        output.push_str(&format!(
                            "^FO{x},{y}^GB{width},{height},{thickness},{color}^FS\n"
                        ));
                    }
                    Object::Text(text) => {
                        text::append(&mut output, text, self.dots_per_mm)?;
                    }
                    Object::Image(image) => {
                        let bytes = scene
                            .image_bytes(image)
                            .ok_or_else(|| error("image asset is missing"))?;
                        graphic::append(&mut output, image, bytes, self.dots_per_mm)?;
                    }
                    Object::Barcode(_) => {
                        return Err(error("barcodes are not supported in ZPL yet"));
                    }
                }
            }
        }
        output.push_str("^XZ\n");
        Ok(output.into_bytes())
    }
}

fn dots(value: f64, density: f64) -> Result<i32, BackendError> {
    let converted = (value * density).round();
    if !(0.0..=i32::MAX as f64).contains(&converted) {
        return Err(error("ZPL coordinate is outside the printer range"));
    }
    Ok(converted as i32)
}

fn signed_dots(value: f64, density: f64) -> Result<i32, BackendError> {
    let converted = (value * density).round();
    if !converted.is_finite() || converted < i32::MIN as f64 || converted > i32::MAX as f64 {
        return Err(error("ZPL text spacing is outside the printer range"));
    }
    Ok(converted as i32)
}

fn zpl_color(color: &str) -> Result<char, BackendError> {
    match color {
        "#000000" => Ok('B'),
        "#FFFFFF" => Ok('W'),
        _ => Err(error("ZPL currently supports only #000000 and #FFFFFF")),
    }
}

fn hex_field(value: &str) -> String {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        if byte == b'\n' {
            encoded.push_str("\\&");
        } else {
            let _ = write!(encoded, "_{byte:02X}");
        }
    }
    encoded
}

fn error(message: impl Into<String>) -> BackendError {
    BackendError {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests;
