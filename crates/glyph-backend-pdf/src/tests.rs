use super::*;
use glyph_core::engine::{Engine, ImageAssets};
use glyph_core::ir::{
    Barcode, BarcodeFormat, Canvas, Document, Image, Layer, Line as GlyphLine, Rectangle, Stroke,
    Text, TextAlign, TextBlock, TextFont, TextLayout, TextOrigin, Unit,
};
use printpdf::PdfFontHandle;

fn document(objects: Vec<Object>) -> Document {
    Document {
        version: 2,
        canvas: Canvas {
            width: 100.0,
            height: 50.0,
            unit: Unit::Millimeter,
        },
        layers: vec![Layer { id: "main".into() }],
        objects,
    }
}

fn render(objects: Vec<Object>, images: &ImageAssets) -> Result<Vec<u8>, String> {
    Engine
        .compile(document(objects), images, &PdfBackend)
        .map_err(|error| error.to_string())
}

#[test]
fn generates_parseable_pdf_with_shapes_and_text() {
    let objects = vec![
        Object::Rectangle(Rectangle {
            layer: "main".into(),
            x: 1.0,
            y: 2.0,
            width: 20.0,
            height: 10.0,
            corner_radius: None,
            fill: Some("#FFFFFF".into()),
            stroke: Some(Stroke {
                color: "#000000".into(),
                width: 0.5,
            }),
        }),
        Object::Line(GlyphLine {
            layer: "main".into(),
            x1: 1.0,
            y1: 20.0,
            x2: 30.0,
            y2: 25.0,
            stroke: Stroke {
                color: "#000000".into(),
                width: 0.5,
            },
        }),
        Object::Text(Text {
            layer: "main".into(),
            x: 5.0,
            y: 5.0,
            width: 40.0,
            height: 8.0,
            value: "Product 123".into(),
            font_size: 5.0,
            color: "#000000".into(),
            layout: None,
        }),
    ];
    let bytes = render(objects, &ImageAssets::new()).expect("PDF output");
    assert!(bytes.starts_with(b"%PDF-"));

    let mut warnings = Vec::new();
    let pdf = PdfDocument::parse(&bytes, &printpdf::PdfParseOptions::default(), &mut warnings)
        .expect("parse generated PDF");
    assert_eq!(pdf.page_count(), 1);
    assert!(
        pdf.extract_text()
            .iter()
            .flatten()
            .any(|text| text.contains("Product 123"))
    );
    assert!(pdf.pages[0].ops.iter().any(|op| {
        matches!(op, Op::DrawPolygon { polygon } if polygon.mode == PaintMode::Fill
        && polygon.rings.first().is_some_and(|ring| {
            ring.points.len() == 4
                && (ring.points[0].p.x.0 - 2.8346).abs() < 0.01
                && (ring.points[0].p.y.0 - 107.7165).abs() < 0.01
        }))
    }));
    assert!(pdf.pages[0].ops.iter().any(|op| {
        matches!(op, Op::DrawPolygon { polygon } if polygon.mode == PaintMode::Stroke
        && polygon.rings.first().is_some_and(|ring| {
            (ring.points[0].p.x.0 - Mm(1.25).into_pt().0).abs() < 0.01
        }))
    }));
    assert!(
        pdf.pages[0]
            .ops
            .iter()
            .any(|op| matches!(op, Op::DrawLine { .. }))
    );
}

#[test]
fn border_on_page_edges_keeps_its_full_thickness_inside_the_page() {
    let bytes = render(
        vec![Object::Rectangle(Rectangle {
            layer: "main".into(),
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
            corner_radius: None,
            fill: None,
            stroke: Some(Stroke {
                color: "#000000".into(),
                width: 0.25,
            }),
        })],
        &ImageAssets::new(),
    )
    .expect("border PDF");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse border PDF");
    let polygon = pdf.pages[0]
        .ops
        .iter()
        .find_map(|op| match op {
            Op::DrawPolygon { polygon } if polygon.mode == PaintMode::Stroke => Some(polygon),
            _ => None,
        })
        .expect("stroked rectangle");
    let xs: Vec<_> = polygon.rings[0]
        .points
        .iter()
        .map(|point| point.p.x.0)
        .collect();
    let left = Mm(0.125).into_pt().0;
    let right = Mm(99.875).into_pt().0;
    assert!(xs.iter().any(|x| (x - left).abs() < 0.01));
    assert!(xs.iter().any(|x| (x - right).abs() < 0.01));
}

#[test]
fn draws_rounded_rectangle_with_bezier_corners() {
    let rect = Rectangle {
        layer: "main".into(),
        x: 1.0,
        y: 2.0,
        width: 40.0,
        height: 10.0,
        corner_radius: Some(5.0),
        fill: Some("#000000".into()),
        stroke: None,
    };
    let shape = shape::rounded_rectangle(&rect, 50.0, PaintMode::Fill).expect("Bezier geometry");
    assert_eq!(
        shape.rings[0]
            .points
            .iter()
            .filter(|point| point.bezier)
            .count(),
        8
    );
    let bytes = render(vec![Object::Rectangle(rect)], &ImageAssets::new()).expect("rounded PDF");
    let mut warnings = Vec::new();
    let pdf = PdfDocument::parse(&bytes, &printpdf::PdfParseOptions::default(), &mut warnings)
        .expect("parse rounded PDF");
    assert!(
        pdf.pages[0]
            .ops
            .iter()
            .any(|op| matches!(op, Op::DrawPolygon { polygon }
        if polygon.mode == PaintMode::Fill
        && polygon.rings[0].points.iter().filter(|point| point.bezier).count() == 8))
    );
}

fn png_image() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(&[255, 0, 0]).expect("PNG pixel");
    }
    bytes
}

#[test]
fn embeds_valid_png_and_rejects_corrupt_png() {
    let image = Object::Image(Image {
        layer: "main".into(),
        x: 5.0,
        y: 6.0,
        width: 15.0,
        height: 12.0,
        asset: "logo".into(),
    });
    let mut images = ImageAssets::new();
    images.insert("logo".into(), png_image());
    let bytes = render(vec![image.clone()], &images).expect("PDF with image");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse PDF with image");
    assert!(
        pdf.pages[0]
            .ops
            .iter()
            .any(|op| matches!(op, Op::UseXobject { .. }))
    );

    images.insert("logo".into(), b"\x89PNG\r\n\x1a\nbroken".to_vec());
    assert!(
        render(vec![image], &images)
            .unwrap_err()
            .contains("invalid PNG")
    );
}

#[test]
fn unsupported_barcode_and_invalid_colors_are_reported() {
    let barcode = Object::Barcode(Barcode {
        layer: "main".into(),
        x: 0.0,
        y: 0.0,
        width: 20.0,
        height: 10.0,
        format: BarcodeFormat::Qr,
        value: "value".into(),
    });
    assert!(
        render(vec![barcode], &ImageAssets::new())
            .unwrap_err()
            .contains("barcodes")
    );

    let rectangle = Object::Rectangle(Rectangle {
        layer: "main".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
        corner_radius: None,
        fill: Some("ééé".into()),
        stroke: None,
    });
    assert!(
        render(vec![rectangle], &ImageAssets::new())
            .unwrap_err()
            .contains("color")
    );
}

#[test]
fn rotated_text_keeps_baseline_direction_and_width_scale() {
    let text = Object::Text(Text {
        layer: "main".into(),
        x: 5.0,
        y: 10.0,
        width: 20.0,
        height: 8.0,
        value: "AB".into(),
        font_size: 5.0,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::Baseline,
            rotation_degrees: 270,
            font_face: None,
            font_width: Some(4.0),
            letter_widths: None,
            block: Some(TextBlock {
                max_lines: 1,
                line_spacing: 0.0,
                align: TextAlign::Center,
            }),
        }),
    });
    let bytes = render(vec![text], &ImageAssets::new()).expect("rotated PDF");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse rotated PDF");
    assert!(
        pdf.extract_text()
            .iter()
            .flatten()
            .any(|value| value.contains("AB"))
    );
    let matrix = pdf.pages[0]
        .ops
        .iter()
        .find_map(|op| {
            if let Op::SetTextMatrix { matrix } = op {
                Some(matrix.as_array())
            } else {
                None
            }
        })
        .expect("text matrix");
    assert!(matrix[0].abs() < 0.01);
    assert!((matrix[1] - 1.0).abs() < 0.01);
    assert!((matrix[2] + 1.0).abs() < 0.01);
    assert!(matrix[3].abs() < 0.01);
    assert!((matrix[4] - 14.1732).abs() < 0.01);
    assert!(
        matrix[5] > 113.3858,
        "center alignment must advance along rotated baseline"
    );
    assert!(pdf.pages[0].ops.iter().any(
        |op| matches!(op, Op::SetHorizontalScaling { percent } if (*percent - 80.0).abs() < 0.01)
    ));
}

#[test]
fn text_matrix_covers_every_right_angle_and_multiline_spacing() {
    for (rotation, expected) in [
        (0, [1.0, 0.0, 0.0, 1.0]),
        (90, [0.0, -1.0, 1.0, 0.0]),
        (180, [-1.0, 0.0, 0.0, -1.0]),
        (270, [0.0, 1.0, -1.0, 0.0]),
    ] {
        let text = Object::Text(Text {
            layer: "main".into(),
            x: 5.0,
            y: 10.0,
            width: 30.0,
            height: 8.0,
            value: "AB\nCD".into(),
            font_size: 5.0,
            color: "#000000".into(),
            layout: Some(TextLayout {
                origin: TextOrigin::TopLeft,
                rotation_degrees: rotation,
                font_face: None,
                font_width: None,
                letter_widths: None,
                block: Some(TextBlock {
                    max_lines: 2,
                    line_spacing: 2.0,
                    align: TextAlign::Left,
                }),
            }),
        });
        let bytes = render(vec![text], &ImageAssets::new()).expect("PDF output");
        let pdf = PdfDocument::parse(
            &bytes,
            &printpdf::PdfParseOptions::default(),
            &mut Vec::new(),
        )
        .expect("parse PDF");
        let matrices: Vec<_> = pdf.pages[0]
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::SetTextMatrix { matrix } => Some(matrix.as_array()),
                _ => None,
            })
            .collect();
        assert_eq!(matrices.len(), 2);
        for (actual, expected) in matrices[0][..4].iter().zip(expected) {
            assert!((actual - expected).abs() < 0.01, "rotation {rotation}");
        }
        let x_step = matrices[1][4] - matrices[0][4];
        let y_step = matrices[1][5] - matrices[0][5];
        let expected_step = Mm(7.0).into_pt().0;
        assert!((x_step - expected[1] * expected_step).abs() < 0.01);
        assert!((y_step + expected[0] * expected_step).abs() < 0.01);
        let baseline_offset = Mm(5.0).into_pt().0;
        assert!(
            (matrices[0][4] - Mm(5.0).into_pt().0 - expected[1] * baseline_offset).abs() < 0.01
        );
        assert!(
            (matrices[0][5] - Mm(40.0).into_pt().0 + expected[0] * baseline_offset).abs() < 0.01
        );
    }
}

#[test]
fn top_left_font_zero_text_uses_its_character_cell_baseline() {
    let text = Object::Text(Text {
        layer: "main".into(),
        x: 5.0,
        y: 10.0,
        width: 30.0,
        height: 4.0,
        value: "COMPRE".into(),
        font_size: 4.0,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::TopLeft,
            rotation_degrees: 0,
            font_face: Some(TextFont::SansBoldCondensed),
            font_width: None,
            letter_widths: None,
            block: None,
        }),
    });
    let bytes = render(vec![text], &ImageAssets::new()).expect("PDF text");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse PDF text");
    let baseline = pdf.pages[0]
        .ops
        .iter()
        .find_map(|op| match op {
            Op::SetTextMatrix { matrix } => Some(matrix.as_array()[5]),
            _ => None,
        })
        .expect("text baseline");
    assert!((baseline - Mm(37.0).into_pt().0).abs() < 0.01);
}

#[test]
fn condensed_bold_font_is_embedded_with_requested_width() {
    let text = Object::Text(Text {
        layer: "main".into(),
        x: 58.5,
        y: 49.375,
        width: 17.5,
        height: 9.5,
        value: "132".into(),
        font_size: 9.5,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::Baseline,
            rotation_degrees: 270,
            font_face: Some(TextFont::SansBoldCondensed),
            font_width: Some(8.25),
            letter_widths: None,
            block: Some(TextBlock {
                max_lines: 1,
                line_spacing: 0.0,
                align: TextAlign::Right,
            }),
        }),
    });
    let bytes = render(vec![text], &ImageAssets::new()).expect("PDF output");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse PDF");
    assert!(
        pdf.extract_text()
            .iter()
            .flatten()
            .any(|value| value.contains("132"))
    );
    let ops = &pdf.pages[0].ops;
    assert!(ops.iter().any(|op| matches!(
        op,
        Op::SetFont {
            font: PdfFontHandle::External(_),
            ..
        }
    )));
    assert!(ops.iter().any(
        |op| matches!(op, Op::SetHorizontalScaling { percent } if (*percent - 86.842).abs() < 0.01)
    ));
    assert!(bytes.len() > 20_000, "PDF must contain the font program");
}

#[test]
fn last_line_baseline_places_first_line_before_reserved_block_lines() {
    let text = Object::Text(Text {
        layer: "main".into(),
        x: 17.5,
        y: 46.875,
        width: 45.0,
        height: 3.875,
        value: "FIRST\nSECOND".into(),
        font_size: 3.875,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::LastLineBaseline,
            rotation_degrees: 270,
            font_face: None,
            font_width: None,
            letter_widths: None,
            block: Some(TextBlock {
                max_lines: 3,
                line_spacing: 0.75,
                align: TextAlign::Left,
            }),
        }),
    });
    let bytes = render(vec![text], &ImageAssets::new()).expect("PDF output");
    let pdf = PdfDocument::parse(
        &bytes,
        &printpdf::PdfParseOptions::default(),
        &mut Vec::new(),
    )
    .expect("parse PDF");
    let positions: Vec<_> = pdf.pages[0]
        .ops
        .iter()
        .filter_map(|op| match op {
            Op::SetTextMatrix { matrix } => Some(matrix.as_array()[4]),
            _ => None,
        })
        .collect();
    assert_eq!(positions.len(), 2);
    assert!((positions[0] - Mm(8.25).into_pt().0).abs() < 0.01);
    assert!((positions[1] - Mm(12.875).into_pt().0).abs() < 0.01);
}
