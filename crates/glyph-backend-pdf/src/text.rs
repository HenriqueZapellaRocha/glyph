use glyph_core::engine::BackendError;
use glyph_core::ir::{Text, TextAlign, TextFont, TextOrigin};
use printpdf::{
    BuiltinFont, FontId, Op, ParsedFont, PdfFontHandle, Point, Pt, TextItem, TextMatrix,
};

use super::{color, error, mm};

pub(super) fn append_text_ops(
    ops: &mut Vec<Op>,
    text: &Text,
    page_height: f64,
    condensed: Option<&(FontId, ParsedFont)>,
) -> Result<(), BackendError> {
    ops.push(Op::SetFillColor {
        col: color(&text.color)?,
    });
    ops.push(Op::StartTextSection);
    let font_size: Pt = mm(text.font_size)?.into();
    let uses_condensed = matches!(
        text.layout.as_ref().and_then(|layout| layout.font_face),
        Some(TextFont::SansBoldCondensed)
    );
    let font_handle = if uses_condensed {
        PdfFontHandle::External(
            condensed
                .ok_or_else(|| error("condensed PDF font was not loaded"))?
                .0
                .clone(),
        )
    } else {
        PdfFontHandle::Builtin(BuiltinFont::Helvetica)
    };
    ops.push(Op::SetFont {
        font: font_handle,
        size: font_size,
    });

    if let Some(layout) = &text.layout {
        // Glyph rotations are clockwise on a top-left canvas; PDF uses counter-clockwise angles.
        let angle = (360 - layout.rotation_degrees as u32) % 360;
        let angle = angle as f32;
        let radians = angle.to_radians();
        let (direction_x, direction_y) = (radians.cos(), radians.sin());
        let mut anchor_x: Pt = mm(text.x)?.into();
        let mut anchor_y: Pt = mm(page_height - text.y)?.into();
        if matches!(layout.origin, TextOrigin::TopLeft) {
            // ZPL font 0 places its baseline at 3/4 of the character-cell height.
            let offset = if uses_condensed {
                text.font_size * 0.75
            } else {
                text.font_size
            };
            let offset: Pt = mm(offset)?.into();
            anchor_x.0 += direction_y * offset.0;
            anchor_y.0 -= direction_x * offset.0;
        }
        let horizontal_scale = layout.font_width.unwrap_or(text.font_size) / text.font_size;
        if layout.font_width.is_some() {
            ops.push(Op::SetHorizontalScaling {
                percent: (horizontal_scale * 100.0) as f32,
            });
        }
        let lines: Vec<&str> = text.value.trim_end_matches('\n').split('\n').collect();
        if let Some(block) = &layout.block {
            if lines.len() > usize::from(block.max_lines) {
                return Err(error("PDF text exceeds block max_lines"));
            }
            if matches!(block.align, TextAlign::Justify) {
                return Err(error("PDF justified text is not supported yet"));
            }
        }
        let regular_font = if uses_condensed {
            None
        } else {
            Some(
                BuiltinFont::Helvetica
                    .get_parsed_font()
                    .ok_or_else(|| error("PDF font metrics are unavailable"))?,
            )
        };
        let font = if uses_condensed {
            &condensed
                .ok_or_else(|| error("condensed PDF font was not loaded"))?
                .1
        } else {
            regular_font
                .as_ref()
                .ok_or_else(|| error("PDF font metrics are unavailable"))?
        };
        let line_step: Pt =
            mm(text.font_size + layout.block.as_ref().map_or(0.0, |b| b.line_spacing))?.into();
        let block_width: Pt = mm(text.width)?.into();
        // LastLineBaseline anchors the last reserved line, including empty lines in the block.
        let first_line = if matches!(layout.origin, TextOrigin::LastLineBaseline) {
            1 - i32::from(layout.block.as_ref().map_or(1, |block| block.max_lines))
        } else {
            0
        };
        for (index, line) in lines.iter().enumerate() {
            let mut units = 0u32;
            for character in line.chars() {
                let glyph = font
                    .codepoint_to_glyph
                    .get(&(character as u32))
                    .ok_or_else(|| {
                        error(format!("PDF font cannot encode character {character:?}"))
                    })?;
                units += u32::from(*font.glyph_widths.get(glyph).ok_or_else(|| {
                    error(format!("PDF font has no width for character {character:?}"))
                })?);
            }
            let line_width =
                units as f32 / f32::from(font.units_per_em) * font_size.0 * horizontal_scale as f32;
            let align_offset = layout.block.as_ref().map_or(0.0, |block| {
                let available = (block_width.0 - line_width).max(0.0);
                match block.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => available / 2.0,
                    TextAlign::Right => available,
                    TextAlign::Justify => 0.0,
                }
            });
            let line_offset = (index as f32 + first_line as f32) * line_step.0;
            let x = anchor_x.0 + direction_x * align_offset + direction_y * line_offset;
            let y = anchor_y.0 + direction_y * align_offset - direction_x * line_offset;
            ops.push(Op::SetTextMatrix {
                matrix: TextMatrix::TranslateRotate(Pt(x), Pt(y), angle),
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text((*line).to_owned())],
            });
        }
    } else {
        ops.push(Op::SetTextCursor {
            pos: Point::new(mm(text.x)?, mm(page_height - text.y - text.font_size)?),
        });
        ops.push(Op::ShowText {
            items: vec![TextItem::Text(text.value.clone())],
        });
    }
    ops.push(Op::EndTextSection);
    Ok(())
}
