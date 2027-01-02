use glyph_core::engine::ImageAssets;
use glyph_core::ir::{
    Image, Object, Rectangle, Stroke, Text, TextAlign, TextBlock, TextFont, TextLayout, TextOrigin,
};

use super::graphic::Graphic;
use super::{LAYER, ZplError, error};

pub(super) struct FontSpec {
    pub(super) rotation: u16,
    pub(super) height: u32,
    pub(super) width: u32,
}

pub(super) struct BlockSpec {
    pub(super) width: u32,
    pub(super) max_lines: u16,
    pub(super) spacing: i32,
    pub(super) align: TextAlign,
}

pub(super) enum Content {
    Box {
        width: u32,
        height: u32,
        thickness: u32,
        color: &'static str,
        rounding: u8,
    },
    Text(String),
    Graphic(Graphic),
}

pub(super) struct Field {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) origin: TextOrigin,
    pub(super) font: Option<FontSpec>,
    pub(super) block: Option<BlockSpec>,
    pub(super) reverse: bool,
    pub(super) hex_escape: bool,
    pub(super) content: Option<Content>,
}

impl Field {
    pub(super) fn new(x: u32, y: u32, origin: TextOrigin) -> Self {
        Self {
            x,
            y,
            origin,
            font: None,
            block: None,
            reverse: false,
            hex_escape: false,
            content: None,
        }
    }

    pub(super) fn set_content(&mut self, content: Content) -> Result<(), ZplError> {
        if self.content.is_some() {
            return Err(error("a ZPL field contains more than one drawable command"));
        }
        self.content = Some(content);
        Ok(())
    }

    pub(super) fn into_object(
        self,
        density: f64,
        images: &mut ImageAssets,
        previous: &[Object],
    ) -> Result<Object, ZplError> {
        let x = f64::from(self.x) / density;
        let y = f64::from(self.y) / density;
        match self
            .content
            .ok_or_else(|| error("ZPL field has no drawable command"))?
        {
            Content::Box {
                width,
                height,
                thickness,
                color,
                rounding,
            } => {
                if self.reverse || self.font.is_some() || self.block.is_some() {
                    return Err(error("unsupported commands in ^GB field"));
                }
                let filled = thickness >= width.min(height);
                Ok(Object::Rectangle(Rectangle {
                    layer: LAYER.to_owned(),
                    x,
                    y,
                    width: f64::from(width) / density,
                    height: f64::from(height) / density,
                    corner_radius: (rounding > 0).then(|| {
                        f64::from(rounding) / 8.0 * f64::from(width.min(height)) / (2.0 * density)
                    }),
                    fill: filled.then(|| color.to_owned()),
                    stroke: (!filled).then(|| Stroke {
                        color: color.to_owned(),
                        width: f64::from(thickness) / density,
                    }),
                }))
            }
            Content::Text(value) => {
                let font = self
                    .font
                    .ok_or_else(|| error("^FD requires ^A0 in this frontend"))?;
                let width = if let Some(block) = &self.block {
                    block.width
                } else {
                    let longest = value
                        .split('\n')
                        .map(str::chars)
                        .map(Iterator::count)
                        .max()
                        .unwrap_or(0);
                    u32::try_from(longest.max(1))
                        .ok()
                        .and_then(|count| count.checked_mul(font.width))
                        .ok_or_else(|| error("ZPL text is too wide"))?
                };
                // ^FT with ^FB anchors the last reserved line in the ZPL output we support.
                let origin = if matches!(self.origin, TextOrigin::Baseline) && self.block.is_some()
                {
                    TextOrigin::LastLineBaseline
                } else {
                    self.origin
                };
                if self.reverse {
                    let text_width = f64::from(width) / density;
                    let text_height = f64::from(font.height) / density;
                    // ^FR reverses against existing ink. This IR can model the common
                    // white-on-black case only when a preceding box covers the whole field.
                    let covered = matches!(origin, TextOrigin::TopLeft)
                        && font.rotation == 0
                        && previous.iter().any(|object| {
                            matches!(object, Object::Rectangle(rect)
                                if rect.fill.as_deref() == Some("#000000")
                                    && rect.x <= x
                                    && rect.y <= y
                                    && rect.x + rect.width >= x + text_width
                                    && rect.y + rect.height >= y + text_height
                                    && rect.corner_radius.is_none_or(|radius|
                                        (x >= rect.x + radius && x + text_width <= rect.x + rect.width - radius)
                                        || (y >= rect.y + radius && y + text_height <= rect.y + rect.height - radius)))
                        });
                    if !covered {
                        return Err(error(
                            "^FR requires a preceding black rectangle covering unrotated top-left text",
                        ));
                    }
                }
                Ok(Object::Text(Text {
                    layer: LAYER.to_owned(),
                    x,
                    y,
                    width: f64::from(width) / density,
                    height: f64::from(font.height) / density,
                    value,
                    font_size: f64::from(font.height) / density,
                    color: if self.reverse { "#FFFFFF" } else { "#000000" }.to_owned(),
                    layout: Some(TextLayout {
                        origin,
                        rotation_degrees: font.rotation,
                        // ZPL font 0 is closest to the condensed face available in the IR.
                        font_face: Some(TextFont::SansBoldCondensed),
                        font_width: (font.width != font.height)
                            .then_some(f64::from(font.width) / density),
                        letter_widths: None,
                        block: self.block.map(|block| TextBlock {
                            max_lines: block.max_lines,
                            line_spacing: f64::from(block.spacing) / density,
                            align: block.align,
                        }),
                    }),
                }))
            }
            Content::Graphic(graphic) => {
                if self.reverse || self.font.is_some() || self.block.is_some() {
                    return Err(error("unsupported commands in ^GFA field"));
                }
                let asset = format!("zpl-image-{}", images.len() + 1);
                let image = Image {
                    layer: LAYER.to_owned(),
                    x,
                    y,
                    width: f64::from(graphic.width) / density,
                    height: f64::from(graphic.height) / density,
                    asset: asset.clone(),
                };
                images.insert(asset, graphic.png);
                Ok(Object::Image(image))
            }
        }
    }
}
