use glyph_core::engine::BackendError;
use glyph_core::ir::{Text, TextAlign, TextOrigin};

use super::{dots, error, hex_field, signed_dots, zpl_color};

pub(super) fn append(output: &mut String, text: &Text, density: f64) -> Result<(), BackendError> {
    let reverse = if zpl_color(&text.color)? == 'W' {
        "^FR"
    } else {
        ""
    };
    let x = dots(text.x, density)?;
    let y = dots(text.y, density)?;
    let size = dots(text.font_size, density)?.max(1);
    let width = dots(text.width, density)?.max(1);
    let value = hex_field(&text.value);
    let (origin, orientation, font_width, block) = if let Some(layout) = &text.layout {
        let origin = match layout.origin {
            TextOrigin::TopLeft => "^FO",
            TextOrigin::Baseline | TextOrigin::LastLineBaseline => "^FT",
        };
        let orientation = match layout.rotation_degrees {
            0 => 'N',
            90 => 'R',
            180 => 'I',
            270 => 'B',
            _ => return Err(error("ZPL text rotation must be a multiple of 90 degrees")),
        };
        let font_width = dots(layout.font_width.unwrap_or(text.font_size), density)?.max(1);
        let block = if let Some(block) = &layout.block {
            let spacing = signed_dots(block.line_spacing, density)?;
            let align = match block.align {
                TextAlign::Left => 'L',
                TextAlign::Center => 'C',
                TextAlign::Right => 'R',
                TextAlign::Justify => 'J',
            };
            format!("^FB{width},{},{spacing},{align},0", block.max_lines)
        } else {
            String::new()
        };
        (origin, orientation, font_width, block)
    } else {
        ("^FO", 'N', size, format!("^FB{width},1,0,L,0"))
    };
    output.push_str(&format!(
        "{origin}{x},{y}^A0{orientation},{size},{font_width}{block}{reverse}^FH_^FD{value}^FS\n"
    ));
    Ok(())
}
