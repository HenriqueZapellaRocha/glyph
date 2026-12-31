use glyph_core::engine::{Backend, BackendError, ValidatedDocument};
use glyph_core::ir::Object;
use printpdf::{
    Color, Line, LinePoint, Mm, Op, PaintMode, ParsedFont, PdfDocument, PdfPage,
    PdfParseErrorSeverity, PdfSaveOptions, Point, Pt, RawImage, Rgb, XObjectTransform,
};

mod shape;
mod text;

pub struct PdfBackend;

inventory::submit! {
    glyph_core::registry::BackendRegistration {
        format: "pdf",
        create: || Box::new(PdfBackend),
    }
}

impl Backend for PdfBackend {
    fn render(&self, scene: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
        let height = scene.document().canvas.height;
        let page_width = mm(scene.document().canvas.width)?;
        let page_height = mm(height)?;
        let mut pdf = PdfDocument::new("Glyph document");
        let mut ops = Vec::new();
        let condensed = if scene.document().objects.iter().any(|object| {
            matches!(object, Object::Text(text) if text.layout.as_ref().and_then(|layout| layout.font_face).is_some())
        }) {
            let font = ParsedFont::from_bytes(
                include_bytes!("../assets/ArchivoNarrow-Bold.ttf"),
                0,
                &mut Vec::new(),
            )
            .ok_or_else(|| error("cannot load bundled Archivo Narrow Bold font"))?;
            Some((pdf.add_font(&font), font))
        } else {
            None
        };

        for layer in scene.layers() {
            for object in scene.objects_in_layer(layer) {
                ops.push(Op::SaveGraphicsState);
                match object {
                    Object::Rectangle(rect) => {
                        if let Some(fill) = &rect.fill {
                            ops.push(Op::SetFillColor { col: color(fill)? });
                            ops.push(shape::operation(rect, height, PaintMode::Fill)?);
                        }
                        if let Some(stroke) = &rect.stroke {
                            if stroke.width >= rect.width.min(rect.height) {
                                ops.push(Op::SetFillColor {
                                    col: color(&stroke.color)?,
                                });
                                ops.push(shape::operation(rect, height, PaintMode::Fill)?);
                            } else {
                                let half = stroke.width / 2.0;
                                let mut outline = rect.clone();
                                outline.x += half;
                                outline.y += half;
                                outline.width -= stroke.width;
                                outline.height -= stroke.width;
                                outline.corner_radius =
                                    rect.corner_radius.map(|radius| (radius - half).max(0.0));
                                ops.push(Op::SetOutlineColor {
                                    col: color(&stroke.color)?,
                                });
                                ops.push(Op::SetOutlineThickness {
                                    pt: mm(stroke.width)?.into(),
                                });
                                ops.push(shape::operation(&outline, height, PaintMode::Stroke)?);
                            }
                        }
                    }
                    Object::Line(line) => {
                        ops.push(Op::SetOutlineColor {
                            col: color(&line.stroke.color)?,
                        });
                        ops.push(Op::SetOutlineThickness {
                            pt: mm(line.stroke.width)?.into(),
                        });
                        ops.push(Op::DrawLine {
                            line: Line {
                                points: vec![
                                    LinePoint {
                                        p: Point::new(mm(line.x1)?, mm(height - line.y1)?),
                                        bezier: false,
                                    },
                                    LinePoint {
                                        p: Point::new(mm(line.x2)?, mm(height - line.y2)?),
                                        bezier: false,
                                    },
                                ],
                                is_closed: false,
                            },
                        });
                    }
                    Object::Text(text) => {
                        text::append_text_ops(&mut ops, text, height, condensed.as_ref())?;
                    }
                    Object::Image(image) => {
                        let bytes = scene
                            .image_bytes(image)
                            .ok_or_else(|| error("image asset is missing"))?;
                        let mut warnings = Vec::new();
                        let decoded = RawImage::decode_from_bytes(bytes, &mut warnings)
                            .map_err(|reason| error(format!("invalid PNG image: {reason}")))?;
                        if warnings
                            .iter()
                            .any(|warning| warning.severity != PdfParseErrorSeverity::Info)
                        {
                            return Err(error(format!("PNG image warnings: {warnings:?}")));
                        }
                        let target_width: Pt = mm(image.width)?.into();
                        let target_height: Pt = mm(image.height)?.into();
                        let transform = XObjectTransform {
                            translate_x: Some(mm(image.x)?.into()),
                            translate_y: Some(mm(height - image.y - image.height)?.into()),
                            dpi: Some(72.0),
                            scale_x: Some(target_width.0 / decoded.width as f32),
                            scale_y: Some(target_height.0 / decoded.height as f32),
                            ..Default::default()
                        };
                        let id = pdf.add_image(&decoded);
                        ops.push(Op::UseXobject { id, transform });
                    }
                    Object::Barcode(_) => {
                        return Err(error("barcodes are not supported in PDF yet"));
                    }
                }
                ops.push(Op::RestoreGraphicsState);
            }
        }

        let page = PdfPage::new(page_width, page_height, ops);
        let mut warnings = Vec::new();
        let bytes = pdf
            .with_pages(vec![page])
            .save(&PdfSaveOptions::default(), &mut warnings);
        if warnings
            .iter()
            .any(|warning| warning.severity != PdfParseErrorSeverity::Info)
        {
            return Err(error(format!("PDF generation warnings: {warnings:?}")));
        }
        Ok(bytes)
    }
}

fn mm(value: f64) -> Result<Mm, BackendError> {
    let value = value as f32;
    if !value.is_finite() {
        return Err(error("PDF coordinate is outside the supported range"));
    }
    Ok(Mm(value))
}

fn color(value: &str) -> Result<Color, BackendError> {
    let hex = value
        .strip_prefix('#')
        .filter(|hex| hex.len() == 6)
        .ok_or_else(|| error("PDF colors must use #RRGGBB"))?;
    let channel = |range| {
        let digits = hex.get(range).ok_or_else(|| error("invalid color"))?;
        u8::from_str_radix(digits, 16).map_err(|_| error("invalid color"))
    };
    Ok(Color::Rgb(Rgb::new(
        f32::from(channel(0..2)?) / 255.0,
        f32::from(channel(2..4)?) / 255.0,
        f32::from(channel(4..6)?) / 255.0,
        None,
    )))
}

fn error(message: impl Into<String>) -> BackendError {
    BackendError {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests;
