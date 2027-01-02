use super::*;

#[test]
fn json_uses_explicit_object_types_and_field_names() {
    let input = r##"{
        "version": 2,
        "canvas": {"width": 100, "height": 50, "unit": "mm"},
        "layers": [{"id": "content"}],
        "objects": [
            {"type": "rectangle", "layer": "content", "x": 1, "y": 2,
             "width": 10, "height": 5, "fill": "#FFFFFF"},
            {"type": "text", "layer": "content", "x": 2, "y": 3,
             "width": 20, "height": 5, "value": "Olá", "fontSize": 4,
             "color": "#000000"},
            {"type": "image", "layer": "content", "x": 3, "y": 4,
             "width": 10, "height": 10, "asset": "logo"},
            {"type": "line", "layer": "content", "x1": 1, "y1": 1,
             "x2": 9, "y2": 1, "stroke": {"color": "#000000", "width": 0.5}},
            {"type": "barcode", "layer": "content", "x": 5, "y": 5,
             "width": 20, "height": 10, "format": "code128", "value": "123"}
        ]
    }"##;

    let document: Document = serde_json::from_str(input).expect("valid Glyph JSON");
    assert!(matches!(&document.objects[0], Object::Rectangle(rect) if rect.stroke.is_none()));
    assert!(matches!(&document.objects[1], Object::Text(text) if text.font_size == 4.0));
    assert!(matches!(&document.objects[2], Object::Image(image) if image.asset == "logo"));
    assert!(matches!(&document.objects[3], Object::Line(line) if line.x2 == 9.0));
    assert!(
        matches!(&document.objects[4], Object::Barcode(barcode) if matches!(barcode.format, BarcodeFormat::Code128))
    );

    let output = serde_json::to_value(&document).expect("serializable document");
    assert_eq!(output["objects"][1]["fontSize"], 4.0);
    assert_eq!(output["objects"][4]["format"], "code128");
    assert!(output["objects"][0].get("stroke").is_none());
    assert!(output["objects"][0].get("cornerRadius").is_none());
}

#[test]
fn json_round_trips_rectangle_corner_radius() {
    let input = r##"{"type":"rectangle","layer":"content","x":1,"y":2,"width":10,"height":5,"cornerRadius":2.5,"fill":"#FFFFFF"}"##;
    let rectangle: Object = serde_json::from_str(input).expect("rounded rectangle");
    assert!(matches!(&rectangle, Object::Rectangle(rect) if rect.corner_radius == Some(2.5)));
    assert_eq!(
        serde_json::to_value(rectangle).expect("serialize")["cornerRadius"],
        2.5
    );
}

#[test]
fn json_round_trips_optional_letter_widths() {
    let input = r#"{"origin":"top_left","rotationDegrees":0,"letterWidths":{"É":2.5," ":1.25}}"#;
    let layout: TextLayout = serde_json::from_str(input).expect("letter widths");
    assert_eq!(
        layout.letter_widths,
        Some(BTreeMap::from([('É', 2.5), (' ', 1.25)]))
    );
    assert_eq!(
        serde_json::to_value(&layout).expect("serialize"),
        serde_json::from_str::<serde_json::Value>(input).expect("JSON")
    );

    let input = r#"{"origin":"top_left","rotationDegrees":0}"#;
    let layout: TextLayout = serde_json::from_str(input).expect("no letter widths");
    assert!(layout.letter_widths.is_none());
    assert!(
        !serde_json::to_string(&layout)
            .expect("serialize")
            .contains("letterWidths")
    );
}

#[test]
fn json_rejects_unknown_object_type_and_barcode_format() {
    let object = r#"{"type":"circle","layer":"content"}"#;
    assert!(serde_json::from_str::<Object>(object).is_err());

    let barcode = r#"{"type":"barcode","layer":"content","x":0,"y":0,"width":10,"height":5,"format":"unknown","value":"123"}"#;
    assert!(serde_json::from_str::<Object>(barcode).is_err());
}
