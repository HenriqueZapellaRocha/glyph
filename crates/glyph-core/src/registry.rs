//! Backends linked into the application register themselves here.

use std::error::Error;
use std::fmt;

use crate::engine::Backend;

pub struct BackendRegistration {
    pub format: &'static str,
    pub create: fn() -> Box<dyn Backend>,
}

inventory::collect!(BackendRegistration);

#[derive(Debug)]
pub enum BackendLookupError {
    Unknown(String),
    Duplicate(String),
}

impl fmt::Display for BackendLookupError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(format) => write!(formatter, "unknown backend format: {format}"),
            Self::Duplicate(format) => write!(formatter, "duplicate backend format: {format}"),
        }
    }
}

impl Error for BackendLookupError {}

pub fn backend_for(format: &str) -> Result<Box<dyn Backend>, BackendLookupError> {
    let mut matches = inventory::iter::<BackendRegistration>
        .into_iter()
        .filter(|entry| entry.format == format);
    let first = matches
        .next()
        .ok_or_else(|| BackendLookupError::Unknown(format.to_owned()))?;
    if matches.next().is_some() {
        return Err(BackendLookupError::Duplicate(format.to_owned()));
    }
    Ok((first.create)())
}
