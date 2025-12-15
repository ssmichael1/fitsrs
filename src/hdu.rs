//! HDU metadata and abstractions.

use crate::{data::DataLayout, header::Header};

/// Enumerates the known FITS HDU categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HduType {
    /// The mandatory primary HDU.
    Primary,
    /// Image extension HDU.
    Image,
    /// Binary table HDU.
    BinaryTable,
    /// ASCII table HDU.
    AsciiTable,
    /// Any other extension type.
    Other(String),
}

/// Lightweight description of an HDU discovered during scanning.
#[derive(Debug, Clone)]
pub struct HduDescriptor {
    header: Header,
    hdu_type: HduType,
    data_layout: Option<DataLayout>,
    offset: u64,
}

impl HduDescriptor {
    /// Creates a new descriptor.
    pub fn new(
        header: Header,
        hdu_type: HduType,
        data_layout: Option<DataLayout>,
        offset: u64,
    ) -> Self {
        Self {
            header,
            hdu_type,
            data_layout,
            offset,
        }
    }

    /// Returns the header.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// Returns the HDU type.
    pub fn hdu_type(&self) -> &HduType {
        &self.hdu_type
    }

    /// Returns the data layout if the HDU contains an image payload.
    pub fn data_layout(&self) -> Option<&DataLayout> {
        self.data_layout.as_ref()
    }

    /// Byte offset of the HDU from the start of the file.
    pub fn offset(&self) -> u64 {
        self.offset
    }
}
