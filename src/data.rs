//! Data-centric primitives shared by image and table HDUs.

use std::fmt;

use crate::error::FitsError;

/// Represents the `BITPIX` keyword and dictates the scalar type stored in the data block.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Bitpix {
    /// 8-bit unsigned integers.
    UnsignedByte = 8,
    /// 16-bit two's-complement integers.
    Short = 16,
    /// 32-bit two's-complement integers.
    Int = 32,
    /// 64-bit two's-complement integers.
    Long = 64,
    /// 32-bit IEEE floating point.
    Float = -32,
    /// 64-bit IEEE floating point.
    Double = -64,
}

impl Bitpix {
    /// Returns the number of bytes in the scalar representation.
    pub fn byte_width(self) -> usize {
        match self {
            Bitpix::UnsignedByte => 1,
            Bitpix::Short => 2,
            Bitpix::Int => 4,
            Bitpix::Long => 8,
            Bitpix::Float => 4,
            Bitpix::Double => 8,
        }
    }
}

impl TryFrom<i64> for Bitpix {
    type Error = FitsError;

    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            8 => Ok(Bitpix::UnsignedByte),
            16 => Ok(Bitpix::Short),
            32 => Ok(Bitpix::Int),
            64 => Ok(Bitpix::Long),
            -32 => Ok(Bitpix::Float),
            -64 => Ok(Bitpix::Double),
            _ => Err(FitsError::Validation(format!(
                "unsupported BITPIX value: {value}"
            ))),
        }
    }
}

impl fmt::Display for Bitpix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", *self as i16)
    }
}

/// Describes the layout of a data block on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataLayout {
    bitpix: Bitpix,
    axis_lengths: Vec<usize>,
}

impl DataLayout {
    /// Creates a new layout description.
    pub fn new(bitpix: Bitpix, axis_lengths: Vec<usize>) -> Self {
        Self {
            bitpix,
            axis_lengths,
        }
    }

    /// Returns the scalar type.
    pub fn bitpix(&self) -> Bitpix {
        self.bitpix
    }

    /// Returns the axis lengths.
    pub fn axis_lengths(&self) -> &[usize] {
        &self.axis_lengths
    }

    /// Calculates the number of bytes in the data block.
    pub fn byte_len(&self) -> usize {
        if self.axis_lengths.is_empty() {
            0
        } else {
            let elements: usize = self.axis_lengths.iter().product();
            elements * self.bitpix.byte_width()
        }
    }
}
