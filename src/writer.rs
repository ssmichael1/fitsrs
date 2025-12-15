//! Helpers for serializing headers and data blocks to `Write` targets.

use std::io::{Seek, Write};

use crate::{error::FitsResult, header::Header};

/// Serializes FITS headers to a byte-oriented sink.
pub struct HeaderWriter<'a, W> {
    writer: &'a mut W,
}

impl<'a, W> HeaderWriter<'a, W>
where
    W: Write + Seek,
{
    /// Constructs a writer using the provided sink.
    pub fn new(writer: &'a mut W) -> Self {
        Self { writer }
    }

    /// Writes an entire header, applying the necessary padding.
    pub fn write(&mut self, header: &Header) -> FitsResult<()> {
        header.encode(|chunk| {
            self.writer.write_all(chunk)?;
            Ok(())
        })
    }
}
