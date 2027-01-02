use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::ir::{
    Barcode, BarcodeFormat, Canvas, Image, Line, Rectangle, Text, TextAlign, TextBlock, TextFont,
    TextLayout, TextOrigin, Unit,
};

fn document() -> Document {
    Document {
        version: 2,
        canvas: Canvas {
            width: 100.0,
            height: 50.0,
            unit: Unit::Millimeter,
        },
        layers: vec![Layer { id: "base".into() }],
        objects: vec![Object::Rectangle(Rectangle {
            layer: "base".into(),
            x: 1.0,
            y: 2.0,
            width: 10.0,
            height: 5.0,
            corner_radius: None,
            fill: Some("#000000".into()),
            stroke: None,
        })],
    }
}

fn failure(document: Document, images: &ImageAssets) -> ValidationError {
    Engine
        .validate(document, images)
        .err()
        .expect("invalid document")
}

#[test]
fn rejects_unsupported_version_and_invalid_canvas() {
    for version in [1, 3] {
        let mut input = document();
        input.version = version;
        assert_eq!(failure(input, &ImageAssets::new()).path, "version");
    }

    let mut input = document();
    input.canvas.width = f64::NAN;
    assert_eq!(failure(input, &ImageAssets::new()).path, "canvas.width");

    let mut input = document();
    input.canvas.height = 0.0;
    assert_eq!(failure(input, &ImageAssets::new()).path, "canvas.height");
}

#[test]
fn validates_corner_radius_against_shorter_side() {
    for radius in [-1.0, 3.0, f64::NAN] {
        let mut input = document();
        let Object::Rectangle(rect) = &mut input.objects[0] else {
            unreachable!()
        };
        rect.corner_radius = Some(radius);
        assert_eq!(
            failure(input, &ImageAssets::new()).path,
            "objects[0].cornerRadius"
        );
    }
    let mut input = document();
    let Object::Rectangle(rect) = &mut input.objects[0] else {
        unreachable!()
    };
    rect.corner_radius = Some(2.5);
    Engine
        .validate(input, &ImageAssets::new())
        .expect("half shorter side is valid");
}

#[test]
fn rejects_duplicate_missing_and_unknown_layers() {
    let mut input = document();
    input.layers.push(Layer { id: "base".into() });
    assert_eq!(failure(input, &ImageAssets::new()).path, "layers[1].id");

    let mut input = document();
    input.layers[0].id = " ".into();
    assert_eq!(failure(input, &ImageAssets::new()).path, "layers[0].id");

    let mut input = document();
    if let Object::Rectangle(rect) = &mut input.objects[0] {
        rect.layer = "missing".into();
    }
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].layer");
}

#[test]
fn checks_object_measurements_and_required_fields() {
    let mut input = document();
    if let Object::Rectangle(rect) = &mut input.objects[0] {
        rect.width = -1.0;
    }
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].width");

    let mut input = document();
    input.objects = vec![Object::Text(Text {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 5.0,
        value: "hello".into(),
        font_size: 0.0,
        color: "#000000".into(),
        layout: None,
    })];
    assert_eq!(
        failure(input, &ImageAssets::new()).path,
        "objects[0].fontSize"
    );

    let mut input = document();
    input.objects = vec![Object::Line(Line {
        layer: "base".into(),
        x1: 0.0,
        y1: 0.0,
        x2: f64::INFINITY,
        y2: 5.0,
        stroke: Stroke {
            color: "#000000".into(),
            width: 1.0,
        },
    })];
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].x2");

    let mut input = document();
    input.objects = vec![Object::Barcode(Barcode {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 5.0,
        format: BarcodeFormat::Code128,
        value: String::new(),
    })];
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].value");
}

#[test]
fn rejects_invalid_colors_strokes_and_asset_identifiers() {
    let mut input = document();
    if let Object::Rectangle(rect) = &mut input.objects[0] {
        rect.fill = Some(" ".into());
    }
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].fill");

    let mut input = document();
    if let Object::Rectangle(rect) = &mut input.objects[0] {
        rect.stroke = Some(Stroke {
            color: "#000000".into(),
            width: 0.0,
        });
    }
    assert_eq!(
        failure(input, &ImageAssets::new()).path,
        "objects[0].stroke.width"
    );

    let mut input = document();
    input.objects = vec![Object::Text(Text {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 5.0,
        value: "hello".into(),
        font_size: 3.0,
        color: " ".into(),
        layout: None,
    })];
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].color");

    let mut input = document();
    input.objects = vec![Object::Image(Image {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
        asset: " ".into(),
    })];
    assert_eq!(failure(input, &ImageAssets::new()).path, "objects[0].asset");
}

#[test]
fn rejects_invalid_text_layout_values() {
    let mut input = document();
    input.objects = vec![Object::Text(Text {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 5.0,
        value: "hello".into(),
        font_size: 3.0,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::Baseline,
            rotation_degrees: 45,
            font_face: None,
            font_width: Some(3.0),
            letter_widths: None,
            block: Some(TextBlock {
                max_lines: 2,
                line_spacing: 0.0,
                align: TextAlign::Center,
            }),
        }),
    })];
    assert_eq!(
        failure(input.clone(), &ImageAssets::new()).path,
        "objects[0].layout.rotationDegrees"
    );

    let Object::Text(text) = &mut input.objects[0] else {
        panic!("text expected")
    };
    let layout = text.layout.as_mut().expect("layout");
    layout.rotation_degrees = 270;
    layout.font_width = Some(0.0);
    assert_eq!(
        failure(input.clone(), &ImageAssets::new()).path,
        "objects[0].layout.fontWidth"
    );

    let Object::Text(text) = &mut input.objects[0] else {
        panic!("text expected")
    };
    let layout = text.layout.as_mut().expect("layout");
    layout.font_width = Some(3.0);
    layout.block.as_mut().expect("block").max_lines = 0;
    assert_eq!(
        failure(input.clone(), &ImageAssets::new()).path,
        "objects[0].layout.block.maxLines"
    );

    let Object::Text(text) = &mut input.objects[0] else {
        panic!("text expected")
    };
    let layout = text.layout.as_mut().expect("layout");
    let block = layout.block.as_mut().expect("block");
    block.max_lines = 1;
    block.line_spacing = f64::INFINITY;
    assert_eq!(
        failure(input, &ImageAssets::new()).path,
        "objects[0].layout.block.lineSpacing"
    );
}

/// Letters are 6 mm wide, except `É`, which is 5 mm. Spaces are 2 mm wide.
fn text_block(value: &str, width: f64, max_lines: u16) -> Text {
    Text {
        layer: "base".into(),
        x: 0.0,
        y: 0.0,
        width,
        height: 10.0,
        value: value.into(),
        font_size: 10.0,
        color: "#000000".into(),
        layout: Some(TextLayout {
            origin: TextOrigin::TopLeft,
            rotation_degrees: 0,
            font_face: None,
            font_width: None,
            letter_widths: Some(BTreeMap::from([
                ('A', 6.0),
                ('R', 6.0),
                ('É', 5.0),
                (' ', 2.0),
                ('\u{a0}', 2.0),
            ])),
            block: Some(TextBlock {
                max_lines,
                line_spacing: 0.0,
                align: TextAlign::Left,
            }),
        }),
    }
}

fn layout(text: &mut Text) -> &mut TextLayout {
    text.layout.as_mut().expect("layout")
}

/// Runs the engine and returns the text that a backend receives.
fn received_text(text: Text) -> Result<String, ValidationError> {
    struct TextBackend;

    impl Backend for TextBackend {
        fn render(&self, scene: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
            let Object::Text(text) = &scene.document().objects[1] else {
                panic!("text expected")
            };
            Ok(text.value.clone().into_bytes())
        }
    }

    let mut input = document();
    input.objects.push(Object::Text(text));
    match Engine.compile(input, &ImageAssets::new(), &TextBackend) {
        Ok(bytes) => Ok(String::from_utf8(bytes).expect("UTF-8 text")),
        Err(GlyphError::Validation(error)) => Err(error),
        Err(GlyphError::Backend(error)) => panic!("unexpected backend error: {error}"),
    }
}

#[track_caller]
fn assert_received(text: Text, expected: &str) {
    assert_eq!(received_text(text).expect("valid text"), expected);
}

#[track_caller]
fn assert_rejected(text: Text, message: &str) {
    let error = received_text(text).expect_err("text does not fit");
    assert_eq!(error.path, "objects[1].value");
    assert_eq!(error.message, message);
}

#[test]
fn text_breaks_between_words_and_fills_each_line() {
    // "A A A" is 22 mm wide and "A A A A" is 30 mm.
    assert_received(text_block("A A A A A", 29.9, 2), "A A A\nA A");
    assert_received(text_block("A A A A", 30.0, 1), "A A A A");
}

#[test]
fn each_letter_uses_the_width_sent_by_the_frontend() {
    assert_received(text_block("ÉÉ ÉÉ", 22.0, 1), "ÉÉ ÉÉ");
    assert_received(text_block("AA AA", 22.0, 2), "AA\nAA");
}

#[test]
fn only_letter_widths_decide_where_text_breaks() {
    let mut text = text_block("AA AA", 26.0, 1);
    text.font_size = 90.0;
    layout(&mut text).font_width = Some(90.0);
    layout(&mut text).font_face = Some(TextFont::SansBoldCondensed);
    assert_received(text, "AA AA");
}

#[test]
fn rounding_does_not_break_text_that_fits_exactly() {
    // 0.1 + 0.2 is slightly more than 0.3 in floating point.
    let mut text = text_block("AB", 0.3, 1);
    layout(&mut text).letter_widths = Some(BTreeMap::from([('A', 0.1), ('B', 0.2)]));
    assert_received(text, "AB");
}

#[test]
fn typed_line_breaks_are_kept_except_at_the_end() {
    assert_received(text_block("\nA\n\nA", 100.0, 4), "\nA\n\nA");
    assert_received(text_block("AA AA\nA", 20.0, 3), "AA\nAA\nA");
    assert_received(text_block("A\n\n", 100.0, 1), "A");
    assert_received(text_block("", 10.0, 1), "");
}

#[test]
fn spaces_are_kept_inside_lines_and_dropped_at_breaks() {
    assert_received(text_block(" A  A ", 100.0, 1), " A  A ");
    assert_received(text_block("AA   AA", 20.0, 2), "AA\nAA");
    // Spaces beside a word never push it to another line or create an empty one.
    assert_received(text_block("AA   ", 14.0, 1), "AA");
    assert_received(text_block("   AA", 14.0, 1), "AA");
    assert_received(text_block("     ", 5.0, 1), "");
}

#[test]
fn non_breaking_space_keeps_words_together() {
    assert_received(text_block("A R\u{a0}R", 20.0, 2), "A\nR\u{a0}R");
}

#[test]
fn text_that_cannot_fit_is_rejected() {
    let too_wide = "has a word wider than the text width";
    assert_rejected(text_block("AAA", 15.0, 5), too_wide);
    assert_rejected(text_block("A AAA A", 15.0, 5), too_wide);

    let too_long = "needs more lines than maxLines";
    assert_rejected(text_block("AA AA AA", 20.0, 2), too_long);
    assert_rejected(text_block("A\nA\nA", 20.0, 2), too_long);

    assert_rejected(
        text_block("A 漢", 100.0, 1),
        "has a character missing from letterWidths",
    );
}

#[test]
fn text_without_letter_widths_or_block_is_neither_checked_nor_changed() {
    let value = "AAAAAA AAA\n漢\n";
    let complete = text_block(value, 1.0, 1);

    let mut text = complete.clone();
    layout(&mut text).letter_widths = None;
    assert_received(text, value);

    let mut text = complete.clone();
    layout(&mut text).block = None;
    assert_received(text, value);

    let mut text = complete;
    text.layout = None;
    assert_received(text, value);
}

#[test]
fn justified_text_is_left_to_the_backend() {
    let mut text = text_block("AA AA", 20.0, 1);
    layout(&mut text).block.as_mut().expect("block").align = TextAlign::Justify;
    assert_received(text, "AA AA");
}

#[test]
fn rejects_invalid_letter_widths() {
    for width in [-1.0, f64::NAN, f64::INFINITY] {
        let mut text = text_block("A", 10.0, 1);
        layout(&mut text).letter_widths = Some(BTreeMap::from([('A', width)]));
        let error = received_text(text).expect_err("invalid width");
        assert_eq!(error.path, "objects[1].layout.letterWidths");
    }
}

#[test]
fn image_reference_requires_png_bytes() {
    let mut input = document();
    input.objects = vec![Object::Image(Image {
        layer: "base".into(),
        x: 1.0,
        y: 1.0,
        width: 10.0,
        height: 10.0,
        asset: "logo".into(),
    })];
    let missing = failure(input.clone(), &ImageAssets::new());
    assert_eq!(missing.path, "objects[0].asset");
    assert_eq!(missing.message, "image asset was not provided");

    let mut images = ImageAssets::new();
    images.insert("logo".into(), b"not a PNG".to_vec());
    assert_eq!(
        failure(input.clone(), &images).message,
        "image must be a PNG"
    );

    let bytes = b"\x89PNG\r\n\x1a\nopaque-payload".to_vec();
    images.insert("logo".into(), bytes.clone());
    let scene = Engine
        .validate(input, &images)
        .expect("PNG signature accepted");
    let Object::Image(image) = &scene.document().objects[0] else {
        panic!("expected image");
    };
    assert_eq!(scene.image_bytes(image), Some(bytes.as_slice()));
}

struct OrderBackend;

impl Backend for OrderBackend {
    fn render(&self, scene: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
        let order = scene
            .layers()
            .flat_map(|layer| scene.objects_in_layer(layer))
            .map(|object| match object {
                Object::Rectangle(rect) => rect.x.to_string(),
                _ => String::new(),
            })
            .collect::<Vec<_>>()
            .join(",");
        Ok(order.into_bytes())
    }
}

#[test]
fn dispatches_backend_in_layer_and_object_order() {
    let mut input = document();
    input.layers.push(Layer { id: "front".into() });
    let Object::Rectangle(base) = &input.objects[0] else {
        panic!("rectangle expected")
    };
    let base = base.clone();
    let mut front = base.clone();
    front.layer = "front".into();
    front.x = 2.0;
    input.objects.push(Object::Rectangle(front));
    let mut base_later = base.clone();
    base_later.x = 3.0;
    input.objects.push(Object::Rectangle(base_later));

    let output = Engine
        .compile(input, &ImageAssets::new(), &OrderBackend)
        .expect("rendered");
    assert_eq!(output, b"1,3,2");
}

struct CountingBackend<'a>(&'a AtomicUsize);

impl Backend for CountingBackend<'_> {
    fn render(&self, _: &ValidatedDocument<'_>) -> Result<Vec<u8>, BackendError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(BackendError {
            message: "render failed".into(),
        })
    }
}

#[test]
fn invalid_document_never_calls_backend_and_backend_error_is_preserved() {
    let calls = AtomicUsize::new(0);
    let backend = CountingBackend(&calls);
    let mut invalid = document();
    invalid.version = 99;
    let error = Engine
        .compile(invalid, &ImageAssets::new(), &backend)
        .expect_err("error");
    assert!(matches!(error, GlyphError::Validation(_)));
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    let error = Engine
        .compile(document(), &ImageAssets::new(), &backend)
        .expect_err("error");
    assert!(matches!(error, GlyphError::Backend(_)));
    assert!(error.to_string().contains("render failed"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
