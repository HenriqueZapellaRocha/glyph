use super::*;
use glyph_core::engine::{Engine, ImageAssets};
use glyph_core::ir::{
    Barcode, BarcodeFormat, Canvas, Document, Image, Layer, Line, Rectangle, Stroke, Text, Unit,
};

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

fn render(objects: Vec<Object>) -> Result<String, String> {
    let bytes = Engine
        .compile(
            document(objects),
            &ImageAssets::new(),
            &ZplBackend { dots_per_mm: 8.0 },
        )
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

#[test]
fn generates_zpl_for_filled_and_stroked_rectangles() {
    let output = render(vec![Object::Rectangle(Rectangle {
        layer: "main".into(),
        x: 1.0,
        y: 2.0,
        width: 3.0,
        height: 4.0,
        corner_radius: None,
        fill: Some("#FFFFFF".into()),
        stroke: Some(Stroke {
            color: "#000000".into(),
            width: 0.5,
        }),
    })])
    .expect("valid ZPL");
    assert!(output.starts_with("^XA\n^CI28\n"));
    assert!(output.contains("^FO8,16^GB24,32,24,W^FS"));
    assert!(output.contains("^FO8,16^GB24,32,4,B^FS"));
    assert!(output.ends_with("^XZ\n"));
}

#[test]
fn emits_rounded_gb_for_corner_radius() {
    let output = render(vec![Object::Rectangle(Rectangle {
        layer: "main".into(),
        x: 1.0,
        y: 2.0,
        width: 47.25,
        height: 7.5,
        corner_radius: Some(3.75),
        fill: Some("#000000".into()),
        stroke: None,
    })])
    .expect("rounded ZPL");
    assert!(output.contains("^FO8,16^GB378,60,60,B,8^FS"));
}

#[test]
fn text_escapes_zpl_control_bytes_and_uses_utf8() {
    let output = render(vec![Object::Text(Text {
        layer: "main".into(),
        x: 2.0,
        y: 3.0,
        width: 30.0,
        height: 8.0,
        value: "^~_é".into(),
        font_size: 4.0,
        color: "#000000".into(),
        layout: None,
    })])
    .expect("valid ZPL");
    assert!(output.contains("^FO16,24^A0N,32,32^FB240,1,0,L,0^FH_^FD_5E_7E_5F_C3_A9^FS"));
}

#[test]
fn text_newlines_use_zpl_field_block_line_breaks() {
    let output = render(vec![Object::Text(Text {
        layer: "main".into(),
        x: 2.0,
        y: 3.0,
        width: 30.0,
        height: 8.0,
        value: "A\nB".into(),
        font_size: 4.0,
        color: "#000000".into(),
        layout: None,
    })])
    .expect("ZPL text");
    assert!(output.contains("^FH_^FD_41\\&_42^FS"));
}

#[test]
fn white_text_uses_reverse_print_for_dark_backgrounds() {
    let output = render(vec![Object::Text(Text {
        layer: "main".into(),
        x: 2.0,
        y: 3.0,
        width: 30.0,
        height: 8.0,
        value: "70".into(),
        font_size: 4.0,
        color: "#FFFFFF".into(),
        layout: None,
    })])
    .expect("reverse printed ZPL");
    assert!(output.contains("^FO16,24^A0N,32,32^FB240,1,0,L,0^FR^FH_^FD_37_30^FS"));
}

#[test]
fn horizontal_line_is_placed_at_both_endpoints() {
    let output = render(vec![Object::Line(Line {
        layer: "main".into(),
        x1: 1.0,
        y1: 2.0,
        x2: 11.0,
        y2: 2.0,
        stroke: Stroke {
            color: "#000000".into(),
            width: 0.5,
        },
    })])
    .expect("valid ZPL");
    assert!(output.contains("^FO8,16^GB80,4,4,B^FS"));
}

#[test]
fn vertical_line_and_layers_follow_drawing_order() {
    let mut input = document(vec![Object::Line(Line {
        layer: "front".into(),
        x1: 10.0,
        y1: 2.0,
        x2: 10.0,
        y2: 12.0,
        stroke: Stroke {
            color: "#000000".into(),
            width: 0.5,
        },
    })]);
    input.layers.insert(0, Layer { id: "back".into() });
    input.layers[1].id = "front".into();
    input.objects.push(Object::Rectangle(Rectangle {
        layer: "back".into(),
        x: 1.0,
        y: 1.0,
        width: 4.0,
        height: 4.0,
        corner_radius: None,
        fill: Some("#FFFFFF".into()),
        stroke: None,
    }));
    let bytes = Engine
        .compile(input, &ImageAssets::new(), &ZplBackend { dots_per_mm: 8.0 })
        .expect("ZPL output");
    let output = String::from_utf8(bytes).expect("text output");
    let back = output.find("^FO8,8^GB32,32,32,W^FS").expect("background");
    let front = output
        .find("^FO80,16^GB4,80,4,B^FS")
        .expect("vertical line");
    assert!(back < front);
}

#[test]
fn unsupported_features_fail_instead_of_disappearing() {
    let diagonal = Object::Line(Line {
        layer: "main".into(),
        x1: 1.0,
        y1: 2.0,
        x2: 11.0,
        y2: 3.0,
        stroke: Stroke {
            color: "#000000".into(),
            width: 0.5,
        },
    });
    assert!(
        render(vec![diagonal])
            .unwrap_err()
            .contains("diagonal lines")
    );

    let barcode = Object::Barcode(Barcode {
        layer: "main".into(),
        x: 0.0,
        y: 0.0,
        width: 20.0,
        height: 10.0,
        format: BarcodeFormat::Code128,
        value: "123".into(),
    });
    assert!(render(vec![barcode]).unwrap_err().contains("barcodes"));
}

fn png_fixture() -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG header");
        writer
            .write_image_data(&[0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 255])
            .expect("PNG pixels");
    }
    bytes
}

#[test]
fn png_image_becomes_monochrome_zpl_graphic_at_requested_position() {
    let mut images = ImageAssets::new();
    images.insert("logo".into(), png_fixture());
    let image = Object::Image(Image {
        layer: "main".into(),
        x: 1.0,
        y: 2.0,
        width: 0.25,
        height: 0.25,
        asset: "logo".into(),
    });
    let bytes = Engine
        .compile(
            document(vec![image]),
            &images,
            &ZplBackend { dots_per_mm: 8.0 },
        )
        .expect("ZPL image output");
    let output = String::from_utf8(bytes).expect("ASCII ZPL");
    assert!(output.contains("^FO8,16^GFA,2,2,1,8040^FS"));
}

#[test]
fn malformed_png_is_rejected_by_backend() {
    let mut images = ImageAssets::new();
    images.insert("logo".into(), b"\x89PNG\r\n\x1a\nbroken".to_vec());
    let image = Object::Image(Image {
        layer: "main".into(),
        x: 1.0,
        y: 2.0,
        width: 1.0,
        height: 1.0,
        asset: "logo".into(),
    });
    let error = Engine
        .compile(
            document(vec![image]),
            &images,
            &ZplBackend { dots_per_mm: 8.0 },
        )
        .expect_err("invalid PNG");
    assert!(error.to_string().contains("invalid PNG"));
}

#[test]
fn rejects_invalid_printer_density_and_unrepresentable_color() {
    let input = document(vec![]);
    let error = Engine
        .compile(input, &ImageAssets::new(), &ZplBackend { dots_per_mm: 0.0 })
        .expect_err("invalid density");
    assert!(error.to_string().contains("dots_per_mm"));

    let rectangle = Object::Rectangle(Rectangle {
        layer: "main".into(),
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 10.0,
        corner_radius: None,
        fill: Some("#FF0000".into()),
        stroke: None,
    });
    assert!(
        render(vec![rectangle])
            .unwrap_err()
            .contains("#000000 and #FFFFFF")
    );
}
