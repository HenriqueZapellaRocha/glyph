//! Line breaks for text that carries its letter widths.

use crate::ir::{Text, TextAlign};

/// Absorbs floating-point error when a line is exactly as wide as the text.
const TOLERANCE_MM: f64 = 1e-6;

/// Adds to `text` the line breaks it needs to fit its width.
///
/// Does nothing when the document omits the letter widths or the block: fitting the text is then
/// up to the frontend. Justified text is also left alone, because only the backend can spread its
/// words.
pub(crate) fn wrap(text: &mut Text) -> Result<(), &'static str> {
    let Some(layout) = &text.layout else {
        return Ok(());
    };
    let (Some(letter_widths), Some(block)) = (&layout.letter_widths, &layout.block) else {
        return Ok(());
    };
    if matches!(block.align, TextAlign::Justify) {
        return Ok(());
    }

    let value = text.value.trim_end_matches('\n');
    if value
        .chars()
        .any(|character| character != '\n' && !letter_widths.contains_key(&character))
    {
        return Err("has a character missing from letterWidths");
    }
    let fits = |line: &str| {
        let width: f64 = line
            .chars()
            .map(|character| letter_widths[&character])
            .sum();
        width <= text.width + TOLERANCE_MM
    };

    let mut lines = Vec::new();
    for paragraph in value.split('\n') {
        if fits(paragraph) {
            lines.push(paragraph);
            continue;
        }
        let mut rest = paragraph.trim_matches(' ');
        while !fits(rest) {
            let line = rest
                .match_indices(' ')
                .map(|(space, _)| rest[..space].trim_end_matches(' '))
                .take_while(|line| fits(line))
                .last()
                .ok_or("has a word wider than the text width")?;
            lines.push(line);
            rest = rest[line.len()..].trim_start_matches(' ');
        }
        lines.push(rest);
    }
    if lines.len() > usize::from(block.max_lines) {
        return Err("needs more lines than maxLines");
    }
    text.value = lines.join("\n");
    Ok(())
}
