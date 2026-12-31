use std::error::Error;
use std::fs;
use std::io;

use glyph_backend_pdf as _;
use glyph_backend_zpl as _;
use glyph_core::engine::{Engine, ImageAssets};
use glyph_core::ir::Document;
use glyph_core::registry::backend_for;

fn main() {
    if let Err(error) = run() {
        eprintln!("glyph: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let input = args.next().ok_or_else(|| {
        usage_error("usage: glyph <input.json> --to <zpl|pdf> --output <file> [--asset <id=path>]")
    })?;
    let mut format = None;
    let mut output = None;
    let mut images = ImageAssets::new();

    while let Some(option) = args.next() {
        let value = args
            .next()
            .ok_or_else(|| usage_error(format!("missing value for {option}")))?;
        match option.as_str() {
            "--to" => format = Some(value),
            "--output" => output = Some(value),
            "--asset" => {
                let (id, path) = value
                    .split_once('=')
                    .filter(|(id, path)| !id.is_empty() && !path.is_empty())
                    .ok_or_else(|| usage_error("--asset requires id=path"))?;
                if images.insert(id.to_owned(), fs::read(path)?).is_some() {
                    return Err(usage_error(format!("duplicate image asset: {id}")).into());
                }
            }
            _ => return Err(usage_error(format!("unknown option: {option}")).into()),
        }
    }

    let format = format.ok_or_else(|| usage_error("missing --to format"))?;
    let output = output.ok_or_else(|| usage_error("missing --output file"))?;
    let json = fs::read(&input)?;
    let document: Document = serde_json::from_slice(&json)?;
    let backend = backend_for(&format)?;
    let bytes = Engine.compile(document, &images, backend.as_ref())?;
    fs::write(output, bytes)?;
    Ok(())
}

fn usage_error(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}
