use glyph_core::engine::Engine;
use glyph_core::ir::{Object, TextOrigin};

use super::ZplFrontend;

fn frontend() -> ZplFrontend {
    ZplFrontend { dots_per_mm: 8.0 }
}

#[test]
fn parses_positioned_boxes_and_rotated_text() {
    let zpl = "^XA^CI28^PW800^LL400^FO40,24^GB160,80,80,B^FS^FT80,160^A0R,40,32^FB240,2,4,C,0^FH_^FD_48_69\\&_5E^FS^XZ";
    let (document, images) = frontend().parse(zpl).expect("parse label");
    assert_eq!(document.canvas.width, 100.0);
    assert_eq!(document.canvas.height, 50.0);
    assert!(images.is_empty());
    assert_eq!(document.objects.len(), 2);
    let Object::Rectangle(rectangle) = &document.objects[0] else {
        panic!("first object should be a rectangle");
    };
    assert_eq!((rectangle.x, rectangle.y), (5.0, 3.0));
    assert_eq!(rectangle.fill.as_deref(), Some("#000000"));
    let Object::Text(text) = &document.objects[1] else {
        panic!("second object should be text");
    };
    assert_eq!(text.value, "Hi\n^");
    let layout = text.layout.as_ref().expect("text layout");
    assert_eq!(layout.rotation_degrees, 90);
    assert!(matches!(layout.origin, TextOrigin::LastLineBaseline));
    assert_eq!(text.width, 30.0);
    Engine.validate(document, &images).expect("valid Glyph IR");
}

#[test]
fn converts_graphic_field_to_png_asset() {
    let zpl = "^XA^PW80^LL80^FO8,16^GFA,2,2,1,8040^FS^XZ";
    let (document, images) = frontend().parse(zpl).expect("parse graphic");
    let Object::Image(image) = &document.objects[0] else {
        panic!("expected image");
    };
    assert_eq!(
        (image.x, image.y, image.width, image.height),
        (1.0, 2.0, 1.0, 0.25)
    );
    assert_eq!(images.len(), 1);
    let png = images.get(&image.asset).expect("extracted PNG");
    let decoder = png::Decoder::new(std::io::Cursor::new(png));
    let mut reader = decoder.read_info().expect("PNG header");
    let mut pixels = vec![0; reader.output_buffer_size().expect("PNG buffer size")];
    let frame = reader.next_frame(&mut pixels).expect("PNG pixels");
    assert_eq!((frame.width, frame.height), (8, 2));
    assert_eq!(&pixels[0..4], &[0, 0, 0, 255]);
    assert_eq!(&pixels[4..8], &[0, 0, 0, 0]);
    Engine
        .validate(document, &images)
        .expect("valid image asset");
}

#[test]
fn parses_the_project_zpl_example() {
    let source = include_str!("../../../docs/wayfinder.zpl");
    let (document, images) = frontend().parse(source).expect("parse project example");
    assert_eq!(document.objects.len(), 17);
    assert_eq!(images.len(), 1);
    Engine.validate(document, &images).expect("valid Glyph IR");
}

#[test]
fn parses_progressive_price_label_with_rounded_reverse_field() {
    let source = include_str!("../tests/fixtures/progressive-price.zpl");
    let (document, images) = frontend().parse(source).expect("parse price label");
    assert!(document.objects.iter().any(
        |object| matches!(object, Object::Rectangle(rect) if rect.corner_radius == Some(3.75))
    ));
    assert!(document.objects.iter().any(|object| matches!(object, Object::Text(text) if text.value == "COMPRE" && text.color == "#FFFFFF")));
    Engine
        .validate(document, &images)
        .expect("valid price label IR");
}

#[test]
fn rejects_unknown_commands_and_invalid_density() {
    let error = frontend()
        .parse("^XA^PW80^LL80^ZZ^XZ")
        .expect_err("unknown command");
    assert!(error.to_string().contains("^ZZ"));
    let error = ZplFrontend { dots_per_mm: 0.0 }
        .parse("^XA^PW80^LL80^XZ")
        .expect_err("invalid density");
    assert!(error.to_string().contains("dots_per_mm"));
    assert!(
        frontend()
            .parse("^XA^PW80^LL80^FO0,0^GFA,2,2,1,80^FS^XZ")
            .is_err()
    );
}

#[test]
fn accepts_the_printer_settings_and_comments_in_the_original_label() {
    let zpl = "^XA^MMT^PW812^LL400^LT0^LS0^LH0,0^FX note^FS^FO270,0^GB2,400,2^FS^PQ1,0,1,Y^XZ";
    let (document, images) = frontend().parse(zpl).expect("parse printer settings");
    assert_eq!(document.objects.len(), 1);
    Engine.validate(document, &images).expect("valid Glyph IR");
    assert!(frontend().parse("^XA^PW80^LL80^LT4^XZ").is_err());
}

#[test]
fn reverse_text_requires_a_black_background_we_can_represent() {
    let zpl = "^XA^PW80^LL80^FO0,0^GB80,40,40,B^FS^FO8,8^A0N,8,8^FR^FDX^FS^XZ";
    let (document, _) = frontend().parse(zpl).expect("reverse text over black box");
    let Object::Text(text) = &document.objects[1] else {
        panic!("second object should be text");
    };
    assert_eq!(text.color, "#FFFFFF");

    let error = frontend()
        .parse("^XA^PW80^LL80^FO8,8^A0N,8,8^FR^FDX^FS^XZ")
        .expect_err("reverse text without black box");
    assert!(error.to_string().contains("^FR"));
}

#[test]
fn accepts_default_orientation_and_optional_zpl_parameters() {
    let zpl = "^XA^PW400^LL612^FWN^MTT^PR4^FX comment without field separator\n^FO0,0^GB400,54,3,B,0^FS^FWR^FO8,13^A0,24,24^FB384,1,0,C^FDHELLO^FS^FO8,60^A0N,16,16^FDNORMAL^FS^XZ";
    let (document, images) = frontend().parse(zpl).expect("parse supported defaults");
    assert_eq!(document.objects.len(), 3);
    let Object::Text(rotated) = &document.objects[1] else {
        panic!("second object should be text");
    };
    assert_eq!(
        rotated.layout.as_ref().expect("layout").rotation_degrees,
        90
    );
    let Object::Text(normal) = &document.objects[2] else {
        panic!("third object should be text");
    };
    assert_eq!(normal.layout.as_ref().expect("layout").rotation_degrees, 0);
    Engine.validate(document, &images).expect("valid Glyph IR");
}

#[test]
fn preserves_rounded_boxes_and_reverse_text_on_their_solid_center() {
    let (document, images) = frontend()
        .parse("^XA^PW400^LL612^FO11,370^GB378,60,60,B,8^FS^FO60,383^FR^A0N,34,34^FB280,1,0,C^FDCOMPRE^FS^XZ")
        .expect("rounded box and reverse text");
    let Object::Rectangle(rect) = &document.objects[0] else {
        panic!("rectangle");
    };
    assert_eq!(rect.corner_radius, Some(3.75));
    Engine.validate(document, &images).expect("valid Glyph IR");

    let error = frontend()
        .parse("^XA^PW80^LL80^FO0,0^GB60,60,60,B,9^FS^XZ")
        .expect_err("invalid rounding");
    assert!(error.to_string().contains("rounding"));
}

#[test]
fn a_caret_inside_a_comment_starts_a_new_command() {
    let error = frontend()
        .parse("^XA^PW80^LL80^FX do not write ^FD here^FS^XZ")
        .expect_err("^FD inside comment text is a command");
    assert!(error.to_string().contains("^FD"));
}
