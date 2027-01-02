use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const LABEL: &str = r##"{
  "version": 2,
  "canvas": {"width": 100, "height": 50, "unit": "mm"},
  "layers": [{"id": "content"}],
  "objects": [
    {"type": "rectangle", "layer": "content", "x": 5, "y": 5,
     "width": 30, "height": 15, "fill": "#000000"},
    {"type": "text", "layer": "content", "x": 10, "y": 25,
     "width": 40, "height": 8, "value": "Product", "fontSize": 5,
     "color": "#000000"}
  ]
}"##;

fn run(input: &Path, format: &str, output: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(input)
        .arg("--to")
        .arg(format)
        .arg("--output")
        .arg(output)
        .output()
        .expect("start glyph CLI")
}

#[test]
fn compiled_backends_are_found_by_format_name() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("label.json");
    fs::write(&input, LABEL).expect("write input");

    let zpl = directory.path().join("label.zpl");
    let result = run(&input, "zpl", &zpl);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data = fs::read_to_string(zpl).expect("read ZPL");
    assert!(data.contains("^FO40,40^GB240,120,120,B^FS"));
    assert!(data.contains("^FD_50_72_6F_64_75_63_74^FS"));

    let pdf = directory.path().join("label.pdf");
    let result = run(&input, "pdf", &pdf);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(fs::read(pdf).expect("read PDF").starts_with(b"%PDF-"));
}

#[test]
fn invalid_json_and_unknown_backend_do_not_create_output() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("label.json");
    let output = directory.path().join("label.pdf");
    fs::write(&input, LABEL).expect("write input");

    let result = run(&input, "unknown", &output);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("unknown backend format"));
    assert!(!output.exists());

    fs::write(&input, "not JSON").expect("write invalid input");
    let result = run(&input, "pdf", &output);
    assert!(!result.status.success());
    assert!(!output.exists());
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
fn png_asset_reaches_pdf_backend_and_missing_asset_fails() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("image.json");
    let png = directory.path().join("logo.png");
    let output = directory.path().join("image.pdf");
    let document = r#"{
      "version": 2,
      "canvas": {"width": 40, "height": 30, "unit": "mm"},
      "layers": [{"id": "content"}],
      "objects": [{"type": "image", "layer": "content", "x": 2, "y": 3,
                   "width": 10, "height": 10, "asset": "logo"}]
    }"#;
    fs::write(&input, document).expect("write document");
    fs::write(&png, png_image()).expect("write PNG");

    let missing = run(&input, "pdf", &output);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("image asset was not provided"));
    assert!(!output.exists());

    let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(&input)
        .arg("--to")
        .arg("pdf")
        .arg("--output")
        .arg(&output)
        .arg("--asset")
        .arg(format!("logo={}", png.display()))
        .output()
        .expect("start glyph CLI");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read(output)
            .expect("PDF with image")
            .starts_with(b"%PDF-")
    );

    let zpl_output = directory.path().join("image.zpl");
    let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(&input)
        .arg("--to")
        .arg("zpl")
        .arg("--output")
        .arg(&zpl_output)
        .arg("--asset")
        .arg(format!("logo={}", png.display()))
        .output()
        .expect("start glyph CLI");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read_to_string(zpl_output)
            .expect("ZPL with image")
            .contains("^GFA,")
    );
}

#[test]
fn documented_wayfinder_example_matches_both_outputs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let input = root.join("label.json");
    let documentation = fs::read_to_string(root.join("README.md")).expect("example document");
    let json = documentation
        .split_once("```json\n")
        .and_then(|(_, tail)| tail.split_once("\n```"))
        .map(|(json, _)| json)
        .expect("documented JSON");
    let documented: serde_json::Value = serde_json::from_str(json).expect("valid documented JSON");
    let source: serde_json::Value =
        serde_json::from_slice(&fs::read(&input).expect("example source"))
            .expect("valid example source");
    assert_eq!(documented, source);

    let directory = tempfile::tempdir().expect("temporary directory");
    let png = root.join("docs/compass-mark.png");
    for (format, committed) in [("zpl", "docs/wayfinder.zpl"), ("pdf", "docs/wayfinder.pdf")] {
        let output = directory.path().join(format!("wayfinder.{format}"));
        let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
            .arg(&input)
            .arg("--to")
            .arg(format)
            .arg("--output")
            .arg(&output)
            .arg("--asset")
            .arg(format!("compass={}", png.display()))
            .output()
            .expect("start glyph CLI");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            fs::read(output).expect("generated output"),
            fs::read(root.join(committed)).expect("documented output"),
            "{format} output differs from documentation"
        );
    }
}

#[test]
fn zpl_frontend_renders_pdf_and_rejects_unknown_commands() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let input = root.join("docs/wayfinder.zpl");
    let directory = tempfile::tempdir().expect("temporary directory");
    let output = directory.path().join("converted.pdf");
    let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(&input)
        .args(["--from", "zpl", "--to", "pdf", "--output"])
        .arg(&output)
        .output()
        .expect("start glyph CLI");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read(&output)
            .expect("converted PDF")
            .starts_with(b"%PDF-")
    );

    let invalid = directory.path().join("invalid.zpl");
    fs::write(&invalid, "^XA^PW80^LL80^ZZ^XZ").expect("write invalid ZPL");
    fs::remove_file(&output).expect("remove successful output");
    let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(&invalid)
        .args(["--from", "zpl", "--to", "pdf", "--output"])
        .arg(&output)
        .output()
        .expect("start glyph CLI");
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("^ZZ"));
    assert!(!output.exists());
}

#[test]
fn zpl_input_density_controls_millimeter_conversion() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let input = directory.path().join("small.zpl");
    let output = directory.path().join("small-out.zpl");
    fs::write(&input, "^XA^PW80^LL80^XZ").expect("write ZPL");
    let result = Command::new(env!("CARGO_BIN_EXE_glyph"))
        .arg(&input)
        .args([
            "--from",
            "zpl",
            "--dots-per-mm",
            "16",
            "--to",
            "zpl",
            "--output",
        ])
        .arg(&output)
        .output()
        .expect("start glyph CLI");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        fs::read_to_string(output)
            .expect("ZPL output")
            .contains("^PW40\n^LL40\n")
    );
}
