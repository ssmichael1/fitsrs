//! Convenience helpers for opening FITS sources.

use std::fs::File;
use std::io::{self, BufReader};
use std::path::Path;

/// Opens a FITS file on disk using a buffered reader.
pub fn open_buffered(path: impl AsRef<Path>) -> io::Result<BufReader<File>> {
    File::open(path).map(BufReader::new)
}

#[cfg(feature = "memmap")]
/// Opens a FITS file via memory mapping (requires the `memmap` feature).
pub fn mmap(path: impl AsRef<Path>) -> io::Result<memmap2::Mmap> {
    use memmap2::MmapOptions;
    let file = File::open(path)?;
    unsafe { MmapOptions::new().map(&file) }
}
