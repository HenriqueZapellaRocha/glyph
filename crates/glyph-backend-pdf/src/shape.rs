use glyph_core::engine::BackendError;
use glyph_core::ir::Rectangle;
use printpdf::{LinePoint, Op, PaintMode, Point, Polygon, PolygonRing, Rect, WindingOrder};

use super::mm;

pub(super) fn operation(
    rect: &Rectangle,
    page_height: f64,
    mode: PaintMode,
) -> Result<Op, BackendError> {
    if rect.corner_radius.is_some_and(|radius| radius > 0.0) {
        Ok(Op::DrawPolygon {
            polygon: rounded_rectangle(rect, page_height, mode)?,
        })
    } else {
        Ok(Op::DrawRectangle {
            rectangle: Rect {
                x: mm(rect.x)?.into(),
                y: mm(page_height - rect.y - rect.height)?.into(),
                width: mm(rect.width)?.into(),
                height: mm(rect.height)?.into(),
                mode: Some(mode),
                winding_order: Some(WindingOrder::NonZero),
            },
        })
    }
}

/// Approximate each circular corner with one cubic Bézier segment.
pub(super) fn rounded_rectangle(
    rect: &Rectangle,
    page_height: f64,
    mode: PaintMode,
) -> Result<Polygon, BackendError> {
    let x0 = rect.x;
    let x1 = rect.x + rect.width;
    let y0 = page_height - rect.y - rect.height;
    let y1 = y0 + rect.height;
    let r = rect.corner_radius.unwrap_or(0.0);
    let k = 0.552_284_749_830_793_6;
    let coordinates = [
        (x0 + r, y0, false),
        (x1 - r, y0, false),
        (x1 - r + k * r, y0, true),
        (x1, y0 + r - k * r, true),
        (x1, y0 + r, false),
        (x1, y1 - r, false),
        (x1, y1 - r + k * r, true),
        (x1 - r + k * r, y1, true),
        (x1 - r, y1, false),
        (x0 + r, y1, false),
        (x0 + r - k * r, y1, true),
        (x0, y1 - r + k * r, true),
        (x0, y1 - r, false),
        (x0, y0 + r, false),
        (x0, y0 + r - k * r, true),
        (x0 + r - k * r, y0, true),
        (x0 + r, y0, false),
    ];
    let points = coordinates
        .into_iter()
        .map(|(x, y, bezier)| {
            Ok(LinePoint {
                p: Point::new(mm(x)?, mm(y)?),
                bezier,
            })
        })
        .collect::<Result<Vec<_>, BackendError>>()?;
    Ok(Polygon {
        rings: vec![PolygonRing { points }],
        mode,
        winding_order: WindingOrder::NonZero,
    })
}
