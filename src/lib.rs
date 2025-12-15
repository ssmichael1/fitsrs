#![forbid(unsafe_code)]
#![warn(clippy::all, missing_docs)]

//! Core library surface for working with FITS (Flexible Image Transport System) files.
//!
//! This crate currently focuses on providing strongly typed building blocks for headers,
//! HDUs, and data payloads. The concrete parsing and writing logic will be implemented
//! incrementally on top of these primitives.

use std::io::{Read, Seek};

pub mod data;
pub mod hdu;
pub mod header;
pub mod io;
pub mod parser;
pub mod writer;

mod error;
mod utils;

pub use error::{FitsError, FitsResult};
use hdu::HduDescriptor;
use parser::HeaderParser;

/// High-level entry point for interacting with FITS files.
pub struct FitsFile<R> {
    reader: R,
    descriptors: Vec<HduDescriptor>,
}

impl<R> FitsFile<R>
where
    R: Read + Seek,
{
    /// Creates a `FitsFile` by scanning the provided reader for HDU boundaries.
    pub fn open(mut reader: R) -> FitsResult<Self> {
        let mut parser = HeaderParser::default();
        let descriptors = parser.scan_hdus(&mut reader)?;
        Ok(Self {
            reader,
            descriptors,
        })
    }

    /// Returns metadata for each discovered HDU.
    pub fn descriptors(&self) -> &[HduDescriptor] {
        &self.descriptors
    }
}

impl<R> FitsFile<R>
where
    R: Read + Seek,
{
    /// Attempts to fetch a single HDU descriptor by index.
    pub fn descriptor(&self, index: usize) -> Option<&HduDescriptor> {
        self.descriptors.get(index)
    }
}

/// Builder used for writing new FITS files.
pub struct FitsWriter<W> {
    writer: W,
    headers: Vec<header::Header>,
}

impl<W> FitsWriter<W>
where
    W: std::io::Write + Seek,
{
    /// Creates an empty writer that will serialize HDUs on demand.
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            headers: Vec::new(),
        }
    }

    /// Adds a prepared header that will be flushed once data is written.
    pub fn push_header(&mut self, header: header::Header) {
        self.headers.push(header);
    }

    /// Finalizes all buffered HDUs by invoking the underlying writer.
    pub fn finish(mut self) -> FitsResult<W> {
        for header in &self.headers {
            writer::HeaderWriter::new(&mut self.writer).write(header)?;
        }
        Ok(self.writer)
    }
}
