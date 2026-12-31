use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::ir::{
    Barcode, BarcodeFormat, Canvas, Image, Line, Rectangle, Text, TextAlign, TextBlock, TextLayout,
    TextOrigin, Unit,
};

fn document() -> Document {
    Document {
        version: 1,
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
    let mut input = document();
    input.version = 2;
    assert_eq!(failure(input, &ImageAssets::new()).path, "version");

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
