//! Line breaks for text that carries its letter widths.

use crate::ir::{Text, TextAlign};

/// Absorbs floating-point error when a line is exactly as wide as the text.
const TOLERANCE_MM: f64 = 1e-6;

/// Returns the value of `text` with the line breaks it needs to fit its width.
///
/// Returns `None`, without checking anything, when the document omits the letter widths or the
/// block: fitting the text is then up to the frontend. Justified text is also left alone, because
/// only the backend can spread its words.
pub(crate) fn wrap(text: &Text) -> Result<Option<String>, &'static str> {
    let Some(layout) = &text.layout else {
        return Ok(None);
    };
    let (Some(letter_widths), Some(block)) = (&layout.letter_widths, &layout.block) else {
        return Ok(None);
    };
    if matches!(block.align, TextAlign::Justify) {
        return Ok(None);
    }

    let fits = |line: &str| {
        let mut width = 0.0;
        for character in line.chars() {
            width += letter_widths
                .get(&character)
                .ok_or("has a character missing from letterWidths")?;
        }
        Ok(width <= text.width + TOLERANCE_MM)
    };

    let mut lines = Vec::new();
    for paragraph in text.value.trim_end_matches('\n').split('\n') {
        wrap_paragraph(paragraph, fits, &mut lines)?;
    }
    if lines.len() > usize::from(block.max_lines) {
        return Err("needs more lines than maxLines");
    }
    Ok(Some(lines.join("\n")))
}

fn wrap_paragraph<'a>(
    paragraph: &'a str,
    fits: impl Fn(&str) -> Result<bool, &'static str>,
    lines: &mut Vec<&'a str>,
) -> Result<(), &'static str> {
    if fits(paragraph)? {
        lines.push(paragraph);
        return Ok(());
    }

    let paragraph = paragraph.trim_matches(' ');
    let mut line_start = 0;
    let mut line_end = 0;
    let mut word_start = 0;
    for word in paragraph.split(' ') {
        let word_end = word_start + word.len();
        // Repeated spaces produce empty words.
        if !word.is_empty() {
            if !fits(&paragraph[line_start..word_end])? {
                if !fits(word)? {
                    return Err("has a word wider than the text width");
                }
                lines.push(&paragraph[line_start..line_end]);
                line_start = word_start;
            }
            line_end = word_end;
        }
        word_start = word_end + 1;
    }
    lines.push(&paragraph[line_start..]);
    Ok(())
}
