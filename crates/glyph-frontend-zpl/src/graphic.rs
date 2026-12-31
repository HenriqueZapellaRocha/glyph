use super::{ZplError, error};

pub(super) struct Graphic {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

pub(super) fn decode(argument: &str) -> Result<Graphic, ZplError> {
    let raw = argument
        .trim()
        .strip_prefix("A,")
        .ok_or_else(|| error("only uncompressed ^GFA graphics are supported"))?;
    let values: Vec<_> = raw.splitn(4, ',').collect();
    let [total, used, bytes_per_row, hex] = values.as_slice() else {
        return Err(error(
            "^GFA requires total, used, bytes_per_row and bitmap data",
        ));
    };
    let total = total
        .parse::<usize>()
        .map_err(|_| error("invalid ^GFA total"))?;
    let used = used
        .parse::<usize>()
        .map_err(|_| error("invalid ^GFA used bytes"))?;
    let bytes_per_row = bytes_per_row
        .parse::<usize>()
        .map_err(|_| error("invalid ^GFA bytes per row"))?;
    if total == 0
        || total > 99_999
        || total != used
        || bytes_per_row == 0
        || total % bytes_per_row != 0
    {
        return Err(error("unsupported ^GFA bitmap dimensions or compression"));
    }
    let width = u32::try_from(
        bytes_per_row
            .checked_mul(8)
            .ok_or_else(|| error("^GFA is too wide"))?,
    )
    .map_err(|_| error("^GFA is too wide"))?;
    let height = u32::try_from(total / bytes_per_row).map_err(|_| error("^GFA is too tall"))?;
    let hex = hex.trim();
    if hex.len() != total * 2 {
        return Err(error("^GFA bitmap length does not match its header"));
    }
    let mut rgba = Vec::with_capacity(total * 8 * 4);
    for pair in hex.as_bytes().as_chunks::<2>().0 {
        let digits = std::str::from_utf8(pair).map_err(|_| error("invalid ^GFA hex data"))?;
        let byte = u8::from_str_radix(digits, 16).map_err(|_| error("invalid ^GFA hex data"))?;
        for bit in 0..8 {
            // A zero bit leaves the label untouched, so keep that PNG pixel transparent.
            let alpha = if byte & (0x80 >> bit) == 0 { 0 } else { 255 };
            rgba.extend_from_slice(&[0, 0, 0, alpha]);
        }
    }
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|reason| error(format!("cannot encode ^GFA as PNG: {reason}")))?;
        writer
            .write_image_data(&rgba)
            .map_err(|reason| error(format!("cannot encode ^GFA as PNG: {reason}")))?;
    }
    Ok(Graphic {
        width,
        height,
        png: png_bytes,
    })
}
