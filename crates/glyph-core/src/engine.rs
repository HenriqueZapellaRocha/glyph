//! Validation and dispatch for a backend supplied by the caller.

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt;

use crate::ir::{Document, Image, Layer, Object, Stroke};
use crate::text;

/// PNG image data indexed by the IDs used in `Image::asset`.
pub type ImageAssets = HashMap<String, Vec<u8>>;

const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

pub trait Backend {
    fn render(&self, document: &ValidatedDocument) -> Result<Vec<u8>, BackendError>;
}

/// A Glyph document whose shared invariants have been checked.
pub struct ValidatedDocument<'a> {
    document: Document,
    images: &'a ImageAssets,
}

impl<'a> ValidatedDocument<'a> {
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Iterates in the drawing order established by the IR.
    pub fn layers(&self) -> impl Iterator<Item = &Layer> {
        self.document.layers.iter()
    }

    /// Preserves the order of objects within the selected layer.
    pub fn objects_in_layer<'b>(&'b self, layer: &'b Layer) -> impl Iterator<Item = &'b Object> {
        self.document
            .objects
            .iter()
            .filter(move |object| object.layer() == layer.id)
    }

    /// Returns the PNG bytes for an image in this document.
    pub fn image_bytes(&self, image: &Image) -> Option<&[u8]> {
        self.images.get(&image.asset).map(Vec::as_slice)
    }
}

pub struct Engine;

impl Engine {
    /// Checks the document and adds the line breaks that its text needs to fit.
    pub fn validate<'a>(
        &self,
        mut document: Document,
        images: &'a ImageAssets,
    ) -> Result<ValidatedDocument<'a>, ValidationError> {
        validate_document(&document, images)?;
        wrap_text(&mut document)?;
        Ok(ValidatedDocument { document, images })
    }

    pub fn compile(
        &self,
        document: Document,
        images: &ImageAssets,
        backend: &dyn Backend,
    ) -> Result<Vec<u8>, GlyphError> {
        let document = self
            .validate(document, images)
            .map_err(GlyphError::Validation)?;
        backend.render(&document).map_err(GlyphError::Backend)
    }
}

#[derive(Debug)]
pub struct ValidationError {
    pub path: String,
    pub message: &'static str,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.path, self.message)
    }
}

impl Error for ValidationError {}

#[derive(Debug)]
pub struct BackendError {
    pub message: String,
}

impl fmt::Display for BackendError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for BackendError {}

#[derive(Debug)]
pub enum GlyphError {
    Validation(ValidationError),
    Backend(BackendError),
}

impl fmt::Display for GlyphError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(formatter, "invalid Glyph document: {error}"),
            Self::Backend(error) => write!(formatter, "backend failed: {error}"),
        }
    }
}

impl Error for GlyphError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Validation(error) => Some(error),
            Self::Backend(error) => Some(error),
        }
    }
}

fn invalid(path: impl Into<String>, message: &'static str) -> ValidationError {
    ValidationError {
        path: path.into(),
        message,
    }
}

fn positive(value: f64, path: impl Into<String>) -> Result<(), ValidationError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(invalid(path, "must be a finite number greater than zero"));
    }
    Ok(())
}

fn finite(value: f64, path: impl Into<String>) -> Result<(), ValidationError> {
    if !value.is_finite() {
        return Err(invalid(path, "must be a finite number"));
    }
    Ok(())
}

fn bounds(x: f64, y: f64, width: f64, height: f64, path: &str) -> Result<(), ValidationError> {
    finite(x, format!("{path}.x"))?;
    finite(y, format!("{path}.y"))?;
    positive(width, format!("{path}.width"))?;
    positive(height, format!("{path}.height"))
}

fn stroke(stroke: &Stroke, path: &str) -> Result<(), ValidationError> {
    positive(stroke.width, format!("{path}.width"))?;
    if stroke.color.trim().is_empty() {
        return Err(invalid(format!("{path}.color"), "must not be empty"));
    }
    Ok(())
}

fn wrap_text(document: &mut Document) -> Result<(), ValidationError> {
    for (index, object) in document.objects.iter_mut().enumerate() {
        if let Object::Text(text) = object
            && let Some(value) = text::wrap(text)
                .map_err(|message| invalid(format!("objects[{index}].value"), message))?
        {
            text.value = value;
        }
    }
    Ok(())
}

fn validate_document(document: &Document, images: &ImageAssets) -> Result<(), ValidationError> {
    if document.version != 2 {
        return Err(invalid("version", "unsupported Glyph IR version"));
    }
    positive(document.canvas.width, "canvas.width")?;
    positive(document.canvas.height, "canvas.height")?;

    let mut layer_ids = HashSet::new();
    for (index, layer) in document.layers.iter().enumerate() {
        let path = format!("layers[{index}].id");
        if layer.id.trim().is_empty() {
            return Err(invalid(path, "must not be empty"));
        }
        if !layer_ids.insert(layer.id.as_str()) {
            return Err(invalid(path, "duplicate layer identifier"));
        }
    }

    for (index, object) in document.objects.iter().enumerate() {
        let path = format!("objects[{index}]");
        match object {
            Object::Rectangle(value) => {
                bounds(value.x, value.y, value.width, value.height, &path)?;
                if let Some(radius) = value.corner_radius
                    && (!radius.is_finite()
                        || radius < 0.0
                        || radius > value.width.min(value.height) / 2.0)
                {
                    return Err(invalid(
                        format!("{path}.cornerRadius"),
                        "must be finite and between zero and half the shorter side",
                    ));
                }
                if value
                    .fill
                    .as_ref()
                    .is_some_and(|fill| fill.trim().is_empty())
                {
                    return Err(invalid(format!("{path}.fill"), "must not be empty"));
                }
                if let Some(stroke_value) = &value.stroke {
                    stroke(stroke_value, &format!("{path}.stroke"))?;
                }
            }
            Object::Text(value) => {
                bounds(value.x, value.y, value.width, value.height, &path)?;
                positive(value.font_size, format!("{path}.fontSize"))?;
                if value.color.trim().is_empty() {
                    return Err(invalid(format!("{path}.color"), "must not be empty"));
                }
                if let Some(layout) = &value.layout {
                    if !matches!(layout.rotation_degrees, 0 | 90 | 180 | 270) {
                        return Err(invalid(
                            format!("{path}.layout.rotationDegrees"),
                            "must be 0, 90, 180 or 270",
                        ));
                    }
                    if let Some(font_width) = layout.font_width {
                        positive(font_width, format!("{path}.layout.fontWidth"))?;
                    }
                    if let Some(widths) = &layout.letter_widths
                        && widths
                            .values()
                            .any(|width| !width.is_finite() || *width < 0.0)
                    {
                        return Err(invalid(
                            format!("{path}.layout.letterWidths"),
                            "must be finite numbers greater than or equal to zero",
                        ));
                    }
                    if let Some(block) = &layout.block {
                        if block.max_lines == 0 {
                            return Err(invalid(
                                format!("{path}.layout.block.maxLines"),
                                "must be greater than zero",
                            ));
                        }
                        finite(
                            block.line_spacing,
                            format!("{path}.layout.block.lineSpacing"),
                        )?;
                    }
                }
            }
            Object::Image(value) => {
                bounds(value.x, value.y, value.width, value.height, &path)?;
                if value.asset.trim().is_empty() {
                    return Err(invalid(format!("{path}.asset"), "must not be empty"));
                }
                let bytes = images.get(&value.asset).ok_or_else(|| {
                    invalid(format!("{path}.asset"), "image asset was not provided")
                })?;
                if !bytes.starts_with(PNG_SIGNATURE) {
                    return Err(invalid(format!("{path}.asset"), "image must be a PNG"));
                }
            }
            Object::Line(value) => {
                finite(value.x1, format!("{path}.x1"))?;
                finite(value.y1, format!("{path}.y1"))?;
                finite(value.x2, format!("{path}.x2"))?;
                finite(value.y2, format!("{path}.y2"))?;
                stroke(&value.stroke, &format!("{path}.stroke"))?;
            }
            Object::Barcode(value) => {
                bounds(value.x, value.y, value.width, value.height, &path)?;
                if value.value.is_empty() {
                    return Err(invalid(format!("{path}.value"), "must not be empty"));
                }
            }
        }
        if !layer_ids.contains(object.layer()) {
            return Err(invalid(format!("{path}.layer"), "unknown layer"));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests;
