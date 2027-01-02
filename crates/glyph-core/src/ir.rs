//! Representation exchanged between Glyph frontends and backends.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub canvas: Canvas,
    /// Drawing order, from back to front.
    pub layers: Vec<Layer>,
    /// Objects within a layer are drawn in their order in this list.
    pub objects: Vec<Object>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Canvas {
    pub width: f64,
    pub height: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Unit {
    #[serde(rename = "mm")]
    Millimeter,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Layer {
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Object {
    Rectangle(Rectangle),
    Text(Text),
    Image(Image),
    Line(Line),
    Barcode(Barcode),
}

impl Object {
    pub fn layer(&self) -> &str {
        match self {
            Self::Rectangle(value) => &value.layer,
            Self::Text(value) => &value.layer,
            Self::Image(value) => &value.layer,
            Self::Line(value) => &value.layer,
            Self::Barcode(value) => &value.layer,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rectangle {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Radius of each corner in millimeters.
    #[serde(
        default,
        rename = "cornerRadius",
        skip_serializing_if = "Option::is_none"
    )]
    pub corner_radius: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<Stroke>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stroke {
    pub color: String,
    pub width: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Text {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub value: String,
    pub font_size: f64,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<TextLayout>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextLayout {
    pub origin: TextOrigin,
    /// Clockwise rotation relative to the top edge of the canvas.
    pub rotation_degrees: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_face: Option<TextFont>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_width: Option<f64>,
    /// Width in millimeters of each character in the value, measured by the frontend.
    ///
    /// With it, the engine breaks the lines of `block` and rejects text that does not fit.
    /// Without it, the engine does not check whether the text fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_widths: Option<BTreeMap<char, f64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub block: Option<TextBlock>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextFont {
    SansBoldCondensed,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOrigin {
    TopLeft,
    Baseline,
    /// Baseline of the last line reserved by a text block.
    LastLineBaseline,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBlock {
    pub max_lines: u16,
    pub line_spacing: f64,
    pub align: TextAlign,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Image {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Identifier of PNG bytes supplied separately to the engine.
    pub asset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    pub layer: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub stroke: Stroke,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Barcode {
    pub layer: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub format: BarcodeFormat,
    pub value: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarcodeFormat {
    Code128,
    Ean13,
    Qr,
}

#[cfg(test)]
mod tests;
