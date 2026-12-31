use std::error::Error;
use std::fmt;

use glyph_core::engine::ImageAssets;
use glyph_core::ir::Document;

mod field;
mod graphic;
mod parser;

const LAYER: &str = "content";

/// Reads the supported ZPL subset at a known printer density.
pub struct ZplFrontend {
    pub dots_per_mm: f64,
}

impl ZplFrontend {
    pub fn parse(&self, input: &str) -> Result<(Document, ImageAssets), ZplError> {
        if !self.dots_per_mm.is_finite() || self.dots_per_mm <= 0.0 {
            return Err(error("dots_per_mm must be positive and finite"));
        }
        parser::parse(input, self.dots_per_mm)
    }
}

#[derive(Debug)]
pub struct ZplError {
    pub message: String,
}

impl fmt::Display for ZplError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for ZplError {}

fn error(message: impl Into<String>) -> ZplError {
    ZplError {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests;
