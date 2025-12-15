//! Types representing FITS header cards and related helpers.

use std::borrow::Cow;

use crate::{
    error::{FitsError, FitsResult},
    utils,
};

/// Number of bytes per card image.
pub const CARD_BYTES: usize = 80;
/// Header/data block alignment boundary.
pub const BLOCK_BYTES: usize = 2880;

/// FITS keyword enumeration covering common mandatory fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Keyword {
    /// Declares that the file conforms to the standard.
    Simple,
    /// Bits-per-pixel definition for image HDUs.
    Bitpix,
    /// Number of axes in the associated data array.
    Naxis,
    /// Axis length keyword (e.g., `NAXIS1`).
    NaxisN(u16),
    /// Reserves space for future standard keywords.
    Standard(&'static str),
    /// Custom keyword defined by an application.
    Custom(String),
}

impl Keyword {
    /// Returns the canonical name for this keyword.
    pub fn name(&self) -> Cow<'_, str> {
        match self {
            Keyword::Simple => Cow::Borrowed("SIMPLE"),
            Keyword::Bitpix => Cow::Borrowed("BITPIX"),
            Keyword::Naxis => Cow::Borrowed("NAXIS"),
            Keyword::NaxisN(n) => Cow::Owned(format!("NAXIS{}", n)),
            Keyword::Standard(name) => Cow::Borrowed(name),
            Keyword::Custom(name) => Cow::Owned(name.clone()),
        }
    }

    /// Parses a keyword from its textual representation.
    pub fn from_name(name: &str) -> Self {
        let upper = name.to_ascii_uppercase();
        match upper.as_str() {
            "SIMPLE" => Keyword::Simple,
            "BITPIX" => Keyword::Bitpix,
            "NAXIS" => Keyword::Naxis,
            "XTENSION" => Keyword::Standard("XTENSION"),
            "PCOUNT" => Keyword::Standard("PCOUNT"),
            "GCOUNT" => Keyword::Standard("GCOUNT"),
            "THEAP" => Keyword::Standard("THEAP"),
            "EXTNAME" => Keyword::Standard("EXTNAME"),
            "END" => Keyword::Standard("END"),
            _ if upper.starts_with("NAXIS") => {
                let suffix = &upper[5..];
                if let Ok(idx) = suffix.parse::<u16>() {
                    Keyword::NaxisN(idx)
                } else {
                    Keyword::Custom(name.to_string())
                }
            }
            _ => Keyword::Custom(name.to_string()),
        }
    }

    /// Returns true when the keyword is `END`.
    pub fn is_end(&self) -> bool {
        matches!(self, Keyword::Standard("END"))
    }
}

/// Value type for header keywords.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Logical constant (T or F).
    Logical(bool),
    /// Fixed-width integer.
    Integer(i64),
    /// Fixed-width floating point value.
    Float(f64),
    /// Character string delimited by quotes.
    Str(String),
}

impl Value {
    /// Returns the logical value when present.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Logical(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the integer value when present.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Integer(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the floating-point value when present.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Float(v) => Some(*v),
            _ => None,
        }
    }

    /// Returns the string slice when the value is textual.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    fn encode(&self) -> String {
        match self {
            Value::Logical(true) => "T".into(),
            Value::Logical(false) => "F".into(),
            Value::Integer(v) => format!("{v}"),
            Value::Float(v) => format!("{v:.12E}"),
            Value::Str(text) => {
                let escaped = text.replace('\'', "''");
                format!("'{escaped}'")
            }
        }
    }
}

/// Single 80-character FITS card (keyword/value/comment tuple).
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    keyword: Keyword,
    value: Option<Value>,
    comment: Option<String>,
}

impl Card {
    /// Constructs a new card.
    pub fn new(keyword: Keyword, value: Option<Value>) -> Self {
        Self {
            keyword,
            value,
            comment: None,
        }
    }

    /// Attaches a comment string to the card.
    pub fn with_comment(mut self, comment: impl Into<String>) -> Self {
        self.comment = Some(comment.into());
        self
    }

    /// Returns the keyword.
    pub fn keyword(&self) -> &Keyword {
        &self.keyword
    }

    /// Returns the value, if present.
    pub fn value(&self) -> Option<&Value> {
        self.value.as_ref()
    }

    /// Returns the comment when present.
    pub fn comment(&self) -> Option<&str> {
        self.comment.as_deref()
    }

    /// Decodes a card from its raw 80-byte representation.
    pub(crate) fn decode(raw: &[u8; CARD_BYTES]) -> FitsResult<Self> {
        card_parser::decode(raw)
    }
}

/// Collection of header cards representing a single HDU header.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Header {
    cards: Vec<Card>,
}

impl Header {
    /// Creates an empty header.
    pub fn new() -> Self {
        Self { cards: Vec::new() }
    }

    /// Creates a header from existing cards.
    pub(crate) fn from_cards(cards: Vec<Card>) -> Self {
        Self { cards }
    }

    /// Pushes a new card into the header.
    pub fn push(&mut self, card: Card) {
        self.cards.push(card);
    }

    /// Returns an iterator over the cards.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.cards.iter()
    }

    /// Finds the first card with the provided keyword.
    pub fn find(&self, keyword: &Keyword) -> Option<&Card> {
        self.cards.iter().find(|card| &card.keyword == keyword)
    }

    /// Returns true when the header is empty.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Returns the final card.
    pub fn last(&self) -> Option<&Card> {
        self.cards.last()
    }

    /// Fetches an integer keyword value.
    pub fn get_i64(&self, keyword: &Keyword) -> Option<i64> {
        self.find(keyword).and_then(|card| card.value()?.as_i64())
    }

    /// Fetches a logical keyword value.
    pub fn get_bool(&self, keyword: &Keyword) -> Option<bool> {
        self.find(keyword).and_then(|card| card.value()?.as_bool())
    }

    /// Fetches a string keyword value.
    pub fn get_str(&self, keyword: &Keyword) -> Option<&str> {
        self.find(keyword).and_then(|card| card.value()?.as_str())
    }

    /// Computes the total number of bytes after padding.
    pub fn byte_len(&self) -> usize {
        let raw = self.cards.len() * CARD_BYTES;
        utils::pad_len(raw, BLOCK_BYTES)
    }

    /// Validates and serializes the header into the provided buffer-producing closure.
    pub fn encode<F>(&self, mut emit: F) -> FitsResult<()>
    where
        F: FnMut(&[u8]) -> FitsResult<()>,
    {
        validator::ensure_terminal_cards(self)?;
        for card in &self.cards {
            let mut buf = [b' '; CARD_BYTES];
            formatter::encode_card(card, &mut buf)?;
            emit(&buf)?;
        }
        let pad_cards = (self.byte_len() - self.cards.len() * CARD_BYTES) / CARD_BYTES;
        if pad_cards > 0 {
            let blank = [b' '; CARD_BYTES];
            for _ in 0..pad_cards {
                emit(&blank)?;
            }
        }
        Ok(())
    }
}

/// Builder helper for assembling required keywords in order.
#[derive(Debug, Default)]
pub struct HeaderBuilder {
    header: Header,
}

impl HeaderBuilder {
    /// Starts a new builder.
    pub fn new() -> Self {
        Self {
            header: Header::new(),
        }
    }

    /// Adds a card to the header.
    pub fn card(mut self, card: Card) -> Self {
        self.header.push(card);
        self
    }

    /// Finalizes the header after performing minimal validation.
    pub fn finish(mut self) -> FitsResult<Header> {
        if !matches!(self.header.last(), Some(card) if card.keyword().is_end()) {
            self.header.push(Card::new(Keyword::Standard("END"), None));
        }
        validator::ensure_terminal_cards(&self.header)?;
        Ok(self.header)
    }
}

mod formatter {
    use super::{Card, FitsError, CARD_BYTES};

    pub(super) fn encode_card(card: &Card, buf: &mut [u8; CARD_BYTES]) -> Result<(), FitsError> {
        buf.fill(b' ');
        let name = card.keyword().name();
        let name_bytes = name.as_bytes();
        if name_bytes.len() > 8 {
            return Err(FitsError::Validation(
                "keyword name exceeds 8 characters".into(),
            ));
        }
        buf[..name_bytes.len()].copy_from_slice(name_bytes);

        if let Some(value) = card.value() {
            buf[8] = b'=';
            buf[9] = b' ';
            let value_str = value.encode();
            write_field(&value_str, buf, 10)?;
            if let Some(comment) = card.comment() {
                let comment_str = format!(" / {comment}");
                append_comment(buf, &comment_str)?;
            }
        } else if let Some(comment) = card.comment() {
            let comment_bytes = comment.as_bytes();
            if comment_bytes.len() > CARD_BYTES - 8 {
                return Err(FitsError::Validation("comment exceeds card width".into()));
            }
            buf[8..8 + comment_bytes.len()].copy_from_slice(comment_bytes);
        }

        Ok(())
    }

    fn write_field(value: &str, buf: &mut [u8; CARD_BYTES], start: usize) -> Result<(), FitsError> {
        let bytes = value.as_bytes();
        let width = CARD_BYTES - start;
        if bytes.len() > width {
            return Err(FitsError::Validation("value exceeds card width".into()));
        }
        buf[start..start + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    fn append_comment(buf: &mut [u8; CARD_BYTES], comment: &str) -> Result<(), FitsError> {
        let comment_bytes = comment.as_bytes();
        let mut start = 10;
        while start < CARD_BYTES && buf[start] != b' ' {
            start += 1;
        }
        if comment_bytes.len() > CARD_BYTES - start {
            return Err(FitsError::Validation("comment exceeds card width".into()));
        }
        buf[start..start + comment_bytes.len()].copy_from_slice(comment_bytes);
        Ok(())
    }
}

mod validator {
    use super::{FitsError, Header, Keyword};

    pub(super) fn ensure_terminal_cards(header: &Header) -> Result<(), FitsError> {
        match header.last() {
            Some(card) if matches!(card.keyword(), Keyword::Standard("END")) => Ok(()),
            _ => Err(FitsError::Validation(
                "header must terminate with END card".into(),
            )),
        }
    }
}

mod card_parser {
    use super::{Card, FitsError, Keyword, Value, CARD_BYTES};

    pub(super) fn decode(raw: &[u8; CARD_BYTES]) -> Result<Card, FitsError> {
        let keyword_text = parse_keyword(&raw[..8])?;
        let keyword = Keyword::from_name(&keyword_text);

        if raw[8] == b'=' {
            let value_slice = if raw[9] == b' ' {
                &raw[10..]
            } else {
                &raw[9..]
            };
            let field = String::from_utf8_lossy(value_slice).into_owned();
            let (value_part, comment_part) = split_value_and_comment(&field);
            let value = if value_part.trim().is_empty() {
                None
            } else {
                Some(parse_value(value_part.trim())?)
            };
            let comment = comment_part
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
            Ok(Card {
                keyword,
                value,
                comment,
            })
        } else {
            let comment = String::from_utf8_lossy(&raw[8..]).into_owned();
            let comment = comment.trim().to_string();
            Ok(Card {
                keyword,
                value: None,
                comment: if comment.is_empty() {
                    None
                } else {
                    Some(comment)
                },
            })
        }
    }

    fn parse_keyword(bytes: &[u8]) -> Result<String, FitsError> {
        let mut keyword = String::with_capacity(bytes.len());
        for &byte in bytes {
            keyword.push(if byte.is_ascii() { byte as char } else { '?' });
        }
        let keyword = keyword.trim();
        if keyword.is_empty() {
            return Ok(String::new());
        }
        Ok(keyword.to_string())
    }

    fn split_value_and_comment(field: &str) -> (&str, Option<&str>) {
        let mut in_string = false;
        let mut i = 0;
        let bytes = field.as_bytes();
        while i < bytes.len() {
            match bytes[i] {
                b'\'' => {
                    if in_string && i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        i += 2;
                        continue;
                    }
                    in_string = !in_string;
                    i += 1;
                }
                b'/' if !in_string => {
                    let value = field[..i].trim_end();
                    let comment = field[i + 1..].trim_start();
                    return (value, Some(comment));
                }
                _ => i += 1,
            }
        }
        (field.trim_end(), None)
    }

    fn parse_value(value: &str) -> Result<Value, FitsError> {
        if let Some(parsed) = parse_string(value)? {
            return Ok(Value::Str(parsed));
        }
        match value {
            "T" => return Ok(Value::Logical(true)),
            "F" => return Ok(Value::Logical(false)),
            _ => {}
        }
        if let Ok(int_val) = value.parse::<i64>() {
            return Ok(Value::Integer(int_val));
        }
        let normalized = value.replace('D', "E").replace('d', "E");
        if let Ok(float_val) = normalized.parse::<f64>() {
            return Ok(Value::Float(float_val));
        }
        Ok(Value::Str(value.trim().to_string()))
    }

    fn parse_string(value: &str) -> Result<Option<String>, FitsError> {
        if !value.starts_with('\'') {
            return Ok(None);
        }
        let bytes = value.as_bytes();
        let mut result = String::new();
        let mut i = 1;
        while i < bytes.len() {
            match bytes[i] {
                b'\'' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                        result.push('\'');
                        i += 2;
                    } else {
                        return Ok(Some(result));
                    }
                }
                b => {
                    result.push(b as char);
                    i += 1;
                }
            }
        }
        Err(FitsError::HeaderSyntax(
            "unterminated string literal in header card".into(),
        ))
    }
}
