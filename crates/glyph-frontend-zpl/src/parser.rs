use glyph_core::engine::ImageAssets;
use glyph_core::ir::{Canvas, Document, Layer, TextAlign, TextOrigin, Unit};

use super::field::{BlockSpec, Content, Field, FontSpec};
use super::graphic;
use super::{LAYER, ZplError, error};

pub(super) fn parse(input: &str, density: f64) -> Result<(Document, ImageAssets), ZplError> {
    let mut cursor = 0;
    let mut started = false;
    let mut finished = false;
    let mut page_width = None;
    let mut page_height = None;
    let mut default_rotation = 0;
    let mut field: Option<Field> = None;
    let mut objects = Vec::new();
    let mut images = ImageAssets::new();

    while let Some((command, argument)) = next_command(input, &mut cursor)? {
        if command == "XA" && !started {
            started = true;
            continue;
        }
        if !started || finished {
            return Err(error("ZPL must contain exactly one ^XA ... ^XZ label"));
        }
        match command {
            "XZ" => {
                if field.is_some() {
                    return Err(error("^XZ found before ^FS"));
                }
                finished = true;
            }
            "CI" if argument.trim() == "28" => {}
            "PW" => {
                if page_width.replace(positive(argument, "^PW")?).is_some() {
                    return Err(error("duplicate ^PW"));
                }
            }
            "LL" => {
                if page_height.replace(positive(argument, "^LL")?).is_some() {
                    return Err(error("duplicate ^LL"));
                }
            }
            "MM" if argument.trim() == "T" => {}
            "MT" if matches!(argument.trim(), "T" | "D") => {}
            "PR" if (1..=14)
                .contains(&positive(argument.split(',').next().unwrap_or(""), "^PR")?) => {}
            "PQ" if argument.trim().split(',').next() == Some("1") => {}
            "LH" if csv::<2>(argument, "^LH")? == ["0", "0"] => {}
            "LT" | "LS" if argument.trim() == "0" => {}
            "FW" => {
                let values: Vec<_> = argument.trim().split(',').map(str::trim).collect();
                let [orientation, rest @ ..] = values.as_slice() else {
                    return Err(error("^FW requires an orientation"));
                };
                if rest.len() > 1
                    || rest
                        .first()
                        .is_some_and(|value| !matches!(*value, "" | "0"))
                {
                    return Err(error("^FW justification is not supported"));
                }
                default_rotation = rotation(orientation, "^FW")?;
            }
            "FX" => {}
            "FO" | "FT" => {
                if field.is_some() {
                    return Err(error(format!("^{command} found before ^FS")));
                }
                let [x, y] = csv::<2>(argument, command)?;
                let origin = if command == "FO" {
                    TextOrigin::TopLeft
                } else {
                    TextOrigin::Baseline
                };
                field = Some(Field::new(number(x, command)?, number(y, command)?, origin));
            }
            "GB" => {
                let values: Vec<_> = argument.trim().split(',').map(str::trim).collect();
                let [width, height, thickness, rest @ ..] = values.as_slice() else {
                    return Err(error("^GB requires width, height and thickness"));
                };
                if rest.len() > 2 {
                    return Err(error("^GB has too many arguments"));
                }
                let color = match rest.first().copied().unwrap_or("B") {
                    "B" => "#000000",
                    "W" => "#FFFFFF",
                    _ => return Err(error("^GB color must be B or W")),
                };
                let rounding = rest
                    .get(1)
                    .copied()
                    .unwrap_or("0")
                    .parse::<u8>()
                    .map_err(|_| error("^GB rounding must be between 0 and 8"))?;
                if rounding > 8 {
                    return Err(error("^GB rounding must be between 0 and 8"));
                }
                current(&mut field, command)?.set_content(Content::Box {
                    width: positive(width, "^GB width")?,
                    height: positive(height, "^GB height")?,
                    thickness: positive(thickness, "^GB thickness")?,
                    color,
                    rounding,
                })?;
            }
            "A0" => {
                let [orientation, height, width] = csv::<3>(argument, "^A0")?;
                let rotation = if orientation.is_empty() {
                    default_rotation
                } else {
                    rotation(orientation, "^A0")?
                };
                current(&mut field, command)?.font = Some(FontSpec {
                    rotation,
                    height: positive(height, "^A0 height")?,
                    width: positive(width, "^A0 width")?,
                });
            }
            "FB" => {
                let values: Vec<_> = argument.trim().split(',').map(str::trim).collect();
                let [width, max_lines, spacing, align, rest @ ..] = values.as_slice() else {
                    return Err(error(
                        "^FB requires width, max lines, spacing and alignment",
                    ));
                };
                if rest.len() > 1
                    || rest
                        .first()
                        .is_some_and(|value| !matches!(*value, "" | "0"))
                {
                    return Err(error("^FB hanging indent is not supported"));
                }
                let align = match *align {
                    "L" => TextAlign::Left,
                    "C" => TextAlign::Center,
                    "R" => TextAlign::Right,
                    "J" => TextAlign::Justify,
                    _ => return Err(error("^FB alignment must be L, C, R or J")),
                };
                let max_lines = u16::try_from(positive(max_lines, "^FB max lines")?)
                    .map_err(|_| error("^FB max lines is too large"))?;
                current(&mut field, command)?.block = Some(BlockSpec {
                    width: positive(width, "^FB width")?,
                    max_lines,
                    spacing: spacing.parse().map_err(|_| error("invalid ^FB spacing"))?,
                    align,
                });
            }
            "FR" => current(&mut field, command)?.reverse = true,
            "FH" => {
                if argument.trim() != "_" {
                    return Err(error("only ^FH_ is supported"));
                }
                current(&mut field, command)?.hex_escape = true;
            }
            "FD" => {
                let field = current(&mut field, command)?;
                field.set_content(Content::Text(decode_text(argument, field.hex_escape)?))?;
            }
            "GF" => current(&mut field, command)?
                .set_content(Content::Graphic(graphic::decode(argument)?))?,
            "FS" => {
                let completed = field.take().ok_or_else(|| error("^FS has no open field"))?;
                let object = completed.into_object(density, &mut images, &objects)?;
                objects.push(object);
            }
            _ => return Err(error(format!("unsupported ZPL command ^{command}"))),
        }
    }
    if !started || !finished {
        return Err(error("ZPL must contain ^XA and ^XZ"));
    }
    let width = page_width.ok_or_else(|| error("ZPL is missing ^PW"))?;
    let height = page_height.ok_or_else(|| error("ZPL is missing ^LL"))?;
    Ok((
        Document {
            version: 2,
            canvas: Canvas {
                width: f64::from(width) / density,
                height: f64::from(height) / density,
                unit: Unit::Millimeter,
            },
            layers: vec![Layer {
                id: LAYER.to_owned(),
            }],
            objects,
        },
        images,
    ))
}

fn next_command<'a>(
    input: &'a str,
    cursor: &mut usize,
) -> Result<Option<(&'a str, &'a str)>, ZplError> {
    let bytes = input.as_bytes();
    while *cursor < bytes.len() && bytes[*cursor].is_ascii_whitespace() {
        *cursor += 1;
    }
    if *cursor == bytes.len() {
        return Ok(None);
    }
    let start = *cursor;
    if bytes.get(start) != Some(&b'^')
        || !bytes.get(start + 1).is_some_and(u8::is_ascii_uppercase)
        || !bytes
            .get(start + 2)
            .is_some_and(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    {
        return Err(error(format!("invalid ZPL command at byte {start}")));
    }
    let command = &input[start + 1..start + 3];
    if command == "FX" {
        let end = input[start + 3..]
            .find('^')
            .map(|index| start + 3 + index)
            .unwrap_or(input.len());
        // ^FS is conventional after ^FX, but another command also ends the comment.
        *cursor = if input[end..].starts_with("^FS") {
            end + 3
        } else {
            end
        };
        return Ok(Some((command, "")));
    }
    let end = input[start + 3..]
        .find('^')
        .map(|index| start + 3 + index)
        .unwrap_or(input.len());
    *cursor = end;
    Ok(Some((command, &input[start + 3..end])))
}

fn current<'a>(field: &'a mut Option<Field>, command: &str) -> Result<&'a mut Field, ZplError> {
    field
        .as_mut()
        .ok_or_else(|| error(format!("^{command} requires ^FO or ^FT")))
}

fn csv<'a, const N: usize>(argument: &'a str, command: &str) -> Result<[&'a str; N], ZplError> {
    argument
        .trim()
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| error(format!("^{command} requires {N} arguments")))
}

fn number(value: &str, command: &str) -> Result<u32, ZplError> {
    value
        .trim()
        .parse()
        .map_err(|_| error(format!("invalid {command} number")))
}

fn positive(value: &str, command: &str) -> Result<u32, ZplError> {
    let value = number(value, command)?;
    if value == 0 {
        return Err(error(format!("{command} must be positive")));
    }
    Ok(value)
}

fn rotation(value: &str, command: &str) -> Result<u16, ZplError> {
    match value {
        "N" => Ok(0),
        "R" => Ok(90),
        "I" => Ok(180),
        "B" => Ok(270),
        _ => Err(error(format!("{command} orientation must be N, R, I or B"))),
    }
}

fn decode_text(raw: &str, hex_escape: bool) -> Result<String, ZplError> {
    let source = raw.as_bytes();
    let mut decoded = Vec::with_capacity(source.len());
    let mut index = 0;
    while index < source.len() {
        if hex_escape && source[index] == b'_' {
            let pair = source
                .get(index + 1..index + 3)
                .ok_or_else(|| error("incomplete ^FH escape"))?;
            let digits = std::str::from_utf8(pair).map_err(|_| error("invalid ^FH escape"))?;
            decoded.push(u8::from_str_radix(digits, 16).map_err(|_| error("invalid ^FH escape"))?);
            index += 3;
        } else if source[index..].starts_with(b"\\&") {
            decoded.push(b'\n');
            index += 2;
        } else {
            decoded.push(source[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| error("^FD is not valid UTF-8"))
}
