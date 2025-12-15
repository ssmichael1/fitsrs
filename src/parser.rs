//! Streaming parser for FITS headers and HDU metadata.
use std::io::{Read, Seek, SeekFrom};

use crate::{
    data::{Bitpix, DataLayout},
    error::{FitsError, FitsResult},
    hdu::{HduDescriptor, HduType},
    header::{Card, Header, Keyword, BLOCK_BYTES, CARD_BYTES},
    utils,
};

/// Parser configuration controlling strictness and checksum behavior.
///
/// The parser defaults to a permissive mode so it can ingest archival
/// datasets that contain cosmetic deviations from the FITS spec. Toggle the
/// knobs here when you need the reader to enforce every rule verbatim.
#[derive(Debug, Default, Clone)]
pub struct ParserOptions {
    /// When true, the parser enforces every rule—blank preambles, malformed
    /// keywords, or missing END cards become hard errors instead of being
    /// tolerated as best-effort parse hints.
    pub strict: bool,
}

/// Header parser that materializes descriptors without loading data blocks.
#[derive(Debug, Default)]
pub struct HeaderParser {
    options: ParserOptions,
}

impl HeaderParser {
    /// Creates a parser with default, non-strict options suitable for scanning
    /// heterogeneous archival datasets.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a parser with the provided options, allowing callers to opt into
    /// strict validation or other future behaviors without constructing the
    /// struct manually.
    pub fn with_options(options: ParserOptions) -> Self {
        Self { options }
    }

    /// Consumes the underlying stream and records each HDU header plus data
    /// length without loading the payload into memory.
    ///
    /// The resulting [`HduDescriptor`] list contains one entry per HDU. Binary
    /// tables correctly account for heap areas described by `PCOUNT`/`THEAP`,
    /// and image HDUs rely on `NAXISn` keywords to determine their payload
    /// sizes before padding to 2880-byte boundaries.
    pub fn scan_hdus<R>(&mut self, reader: &mut R) -> FitsResult<Vec<HduDescriptor>>
    where
        R: Read + Seek,
    {
        let mut descriptors = Vec::new();
        loop {
            let offset = reader.stream_position()?;
            let Some(header) = self.read_header(reader)? else {
                break;
            };
            let (hdu_type, layout) = self.classify_hdu(&header)?;
            let data_bytes = self.data_section_len(&header, layout.as_ref(), &hdu_type)?;
            let padded = utils::pad_len(data_bytes, BLOCK_BYTES);
            if padded > 0 {
                reader.seek(SeekFrom::Current(padded as i64))?;
            }
            descriptors.push(HduDescriptor::new(header, hdu_type, layout, offset));
        }
        Ok(descriptors)
    }

    fn read_header<R>(&self, reader: &mut R) -> FitsResult<Option<Header>>
    where
        R: Read + Seek,
    {
        let mut cards = Vec::new();
        loop {
            let Some(raw) = read_card(reader)? else {
                if cards.is_empty() {
                    return Ok(None);
                } else {
                    if cfg!(debug_assertions) {
                        eprintln!(
                            "header truncated after {} cards before END",
                            cards.len()
                        );
                    }
                    return Err(FitsError::HeaderSyntax(
                        "unexpected EOF before END card".into(),
                    ));
                }
            };
            let is_blank = raw.iter().all(|b| *b == b' ' || *b == 0);
            if is_blank && cards.is_empty() {
                if self.options.strict {
                    return Err(FitsError::Validation(
                        "unexpected blank card before HDU".into(),
                    ));
                }
                continue;
            }
            let card = Card::decode(&raw)?;
            cards.push(card);
            if matches!(cards.last().map(|c| c.keyword().is_end()), Some(true)) {
                break;
            }
        }
        let consumed = cards.len() * CARD_BYTES;
        let padding = (BLOCK_BYTES - (consumed % BLOCK_BYTES)) % BLOCK_BYTES;
        if padding > 0 {
            reader.seek(SeekFrom::Current(padding as i64))?;
        }
        Ok(Some(Header::from_cards(cards)))
    }

    fn classify_hdu(&self, header: &Header) -> FitsResult<(HduType, Option<DataLayout>)> {
        let hdu_type = if let Some(value) = header.get_str(&Keyword::Standard("XTENSION")) {
            match value.trim() {
                "IMAGE" => HduType::Image,
                "BINTABLE" => HduType::BinaryTable,
                "TABLE" => HduType::AsciiTable,
                other => HduType::Other(other.to_string()),
            }
        } else if header.get_bool(&Keyword::Simple) == Some(true) {
            HduType::Primary
        } else {
            HduType::Other("UNKNOWN".into())
        };

        let layout = match hdu_type {
            HduType::Primary | HduType::Image => Some(self.build_image_layout(header)?),
            _ => None,
        };

        Ok((hdu_type, layout))
    }

    fn build_image_layout(&self, header: &Header) -> FitsResult<DataLayout> {
        let bitpix_value = header
            .get_i64(&Keyword::Bitpix)
            .ok_or_else(|| FitsError::Validation("missing BITPIX".into()))?;
        let bitpix = Bitpix::try_from(bitpix_value)?;
        let naxis = header
            .get_i64(&Keyword::Naxis)
            .ok_or_else(|| FitsError::Validation("missing NAXIS".into()))?;
        if naxis < 0 {
            return Err(FitsError::Validation("NAXIS cannot be negative".into()));
        }
        let mut axes = Vec::with_capacity(naxis as usize);
        for axis in 1..=naxis {
            let len = header
                .get_i64(&Keyword::NaxisN(axis as u16))
                .ok_or_else(|| FitsError::Validation(format!("missing NAXIS{axis}")))?;
            if len < 0 {
                return Err(FitsError::Validation(format!(
                    "axis length cannot be negative: NAXIS{axis}"
                )));
            }
            axes.push(len as usize);
        }
        Ok(DataLayout::new(bitpix, axes))
    }

    fn data_section_len(
        &self,
        header: &Header,
        layout: Option<&DataLayout>,
        hdu_type: &HduType,
    ) -> FitsResult<usize> {
        match hdu_type {
            HduType::Primary | HduType::Image => Ok(layout.map(|l| l.byte_len()).unwrap_or(0)),
            HduType::BinaryTable | HduType::AsciiTable => {
                let row_bytes = header
                    .get_i64(&Keyword::NaxisN(1))
                    .ok_or_else(|| FitsError::Validation("missing NAXIS1 for table".into()))?;
                let rows = header
                    .get_i64(&Keyword::NaxisN(2))
                    .ok_or_else(|| FitsError::Validation("missing NAXIS2 for table".into()))?;
                if row_bytes < 0 || rows < 0 {
                    return Err(FitsError::Validation(
                        "table dimensions cannot be negative".into(),
                    ));
                }
                let pcount = header.get_i64(&Keyword::Standard("PCOUNT")).unwrap_or(0);
                if pcount < 0 {
                    return Err(FitsError::Validation("PCOUNT cannot be negative".into()));
                }
                let gcount = header.get_i64(&Keyword::Standard("GCOUNT")).unwrap_or(1);
                if gcount <= 0 {
                    return Err(FitsError::Validation("GCOUNT must be positive".into()));
                }
                let theap_keyword = header.get_i64(&Keyword::Standard("THEAP"));
                if cfg!(debug_assertions) {
                    if let Some(theap) = theap_keyword {
                        eprintln!(
                            "table stats: row_bytes={row_bytes}, rows={rows}, pcount={pcount}, gcount={gcount}, theap={theap}"
                        );
                    } else {
                        eprintln!(
                            "table stats: row_bytes={row_bytes}, rows={rows}, pcount={pcount}, gcount={gcount}"
                        );
                    }
                }
                let row_block = (row_bytes as usize)
                    .checked_mul(rows as usize)
                    .ok_or_else(|| FitsError::Validation("table byte size overflow".into()))?;
                let rows_total = row_block
                    .checked_mul(gcount as usize)
                    .ok_or_else(|| FitsError::Validation("table group count overflow".into()))?;
                let heap_offset = theap_keyword
                    .map(|value| {
                        if value < 0 {
                            Err(FitsError::Validation("THEAP cannot be negative".into()))
                        } else {
                            Ok(value as usize)
                        }
                    })
                    .transpose()?;
                let heap_start = heap_offset.unwrap_or(rows_total);
                let heap_end = heap_start
                    .checked_add(pcount as usize)
                    .ok_or_else(|| FitsError::Validation("heap byte size overflow".into()))?;
                Ok(rows_total.max(heap_end))
            }
            HduType::Other(_) => Ok(0),
        }
    }
}

fn read_card<R>(reader: &mut R) -> FitsResult<Option<[u8; CARD_BYTES]>>
where
    R: Read,
{
    let mut buf = [0u8; CARD_BYTES];
    let mut read = 0;
    while read < CARD_BYTES {
        let bytes = reader.read(&mut buf[read..])?;
        if bytes == 0 {
            return if read == 0 {
                Ok(None)
            } else {
                Err(FitsError::HeaderSyntax(
                    "unexpected EOF while reading card".into(),
                ))
            };
        }
        read += bytes;
    }
    Ok(Some(buf))
}
