//! Structured Append: one message spread over up to 16 codes.

use crate::generate::{
    GenerateError, QrCodeBuilder,
    input::{EncodingOptions, InputSegment, QrData},
    qr_code::{QrCode, QrEncoding},
    segment::validate_structured_append,
};
use crate::symbol::StructuredAppend;
use serde::Serialize;
use std::ops::Range;

/// One message spread over several codes with Structured Append, in the order
/// readers put them back together.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeSequence {
    codes: Vec<QrCode>,
    /// The parity byte every code carries, which identifies the message.
    parity: u8,
}

impl QrCodeSequence {
    /// Splits `data` over `count` codes, 1 to 16, of the same version. Readers
    /// decode each code by itself, so text is only cut between characters,
    /// while raw bytes are cut anywhere.
    pub fn new(data: impl Into<QrData>, count: u8) -> Result<Self, GenerateError> {
        QrCode::builder(data).build_sequence(count)
    }

    pub(crate) fn generate(input: &QrCodeBuilder, count: u8) -> Result<Self, GenerateError> {
        let inputs = structured_append_inputs(input, count)?;
        let parity = inputs
            .first()
            .and_then(|input| input.structured_append)
            .map_or(0, |structured_append| structured_append.parity);
        let codes = inputs
            .iter()
            .map(QrCode::generate)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { codes, parity })
    }

    /// The codes, in order.
    pub fn codes(&self) -> &[QrCode] {
        &self.codes
    }

    /// The codes on their own.
    pub fn into_codes(self) -> Vec<QrCode> {
        self.codes
    }

    /// The byte every code carries to identify the message.
    pub fn parity(&self) -> u8 {
        self.parity
    }
}

impl IntoIterator for QrCodeSequence {
    type Item = QrCode;
    type IntoIter = std::vec::IntoIter<QrCode>;

    fn into_iter(self) -> Self::IntoIter {
        self.codes.into_iter()
    }
}

impl<'a> IntoIterator for &'a QrCodeSequence {
    type Item = &'a QrCode;
    type IntoIter = std::slice::Iter<'a, QrCode>;

    fn into_iter(self) -> Self::IntoIter {
        self.codes.iter()
    }
}

impl InputSegment {
    /// The bytes of data the segment holds. ECI designators hold none.
    fn byte_len(&self) -> usize {
        match self {
            InputSegment::Auto(text)
            | InputSegment::Numeric(text)
            | InputSegment::Alphanumeric(text)
            | InputSegment::Kanji(text)
            | InputSegment::Hanzi(text) => text.len(),
            InputSegment::Byte(bytes) => bytes.len(),
            InputSegment::Eci(_) => 0,
        }
    }

    /// The first offset at or after `offset` where the data can be cut
    /// without splitting a character. Raw bytes can be cut anywhere.
    fn cut_at_or_after(&self, offset: usize) -> usize {
        match self {
            InputSegment::Auto(text)
            | InputSegment::Numeric(text)
            | InputSegment::Alphanumeric(text)
            | InputSegment::Kanji(text)
            | InputSegment::Hanzi(text) => (offset..=text.len())
                .find(|&offset| text.is_char_boundary(offset))
                .unwrap_or(text.len()),
            InputSegment::Byte(_) | InputSegment::Eci(_) => offset,
        }
    }

    /// A segment of the same kind holding only `range` of the data.
    fn slice(&self, range: Range<usize>) -> InputSegment {
        match self {
            InputSegment::Auto(text) => InputSegment::Auto(text[range].to_owned()),
            InputSegment::Numeric(text) => InputSegment::Numeric(text[range].to_owned()),
            InputSegment::Alphanumeric(text) => InputSegment::Alphanumeric(text[range].to_owned()),
            InputSegment::Kanji(text) => InputSegment::Kanji(text[range].to_owned()),
            InputSegment::Hanzi(text) => InputSegment::Hanzi(text[range].to_owned()),
            InputSegment::Byte(bytes) => InputSegment::Byte(bytes[range].to_owned()),
            InputSegment::Eci(assignment_number) => InputSegment::Eci(*assignment_number),
        }
    }
}

/// Splits `data` into `count` parts holding about the same number of bytes
/// each, never cutting through a character of text. Readers decode every
/// symbol on its own, so an ECI still in effect where a part starts is
/// declared again at the start of that part.
fn split(data: &QrData, count: usize) -> Result<Vec<QrData>, GenerateError> {
    let whole;
    let segments: &[InputSegment] = match data {
        QrData::Text(text) => {
            whole = [InputSegment::Auto(text.clone())];
            &whole
        }
        QrData::Bytes(bytes) => {
            whole = [InputSegment::Byte(bytes.clone())];
            &whole
        }
        QrData::Segments(segments) => segments,
    };
    let total_byte_len: usize = segments.iter().map(InputSegment::byte_len).sum();

    let mut parts = Vec::with_capacity(count);
    // the segment being handed out, and how much of it already was
    let mut segment_index = 0;
    let mut offset = 0;
    // the bytes handed out so far
    let mut taken = 0;
    let mut eci_in_effect = None;

    for part_index in 0..count {
        // where this part ends when every part is the same size
        let target = total_byte_len * (part_index + 1) / count;
        let mut part = Vec::new();
        let mut part_has_data = false;
        if let Some(assignment_number) = eci_in_effect
            && !matches!(segments.get(segment_index), Some(InputSegment::Eci(_)))
        {
            part.push(InputSegment::Eci(assignment_number));
        }

        // characters wider than a byte can push an earlier part past this
        // part's target, and it still needs at least one character
        while let Some(segment) = segments.get(segment_index)
            && (taken < target || !part_has_data)
        {
            if let InputSegment::Eci(assignment_number) = segment {
                eci_in_effect = Some(*assignment_number);
                part.push(segment.clone());
                segment_index += 1;
                continue;
            }
            let wanted = target.saturating_sub(taken).max(1);
            let end = segment.cut_at_or_after((offset + wanted).min(segment.byte_len()));
            if end > offset {
                part.push(segment.slice(offset..end));
                part_has_data = true;
                taken += end - offset;
                offset = end;
            }
            if offset == segment.byte_len() {
                segment_index += 1;
                offset = 0;
            }
        }

        if !part_has_data {
            return Err(GenerateError::InvalidData(format!(
                "There is not enough data to split into {count} QR codes"
            )));
        }
        parts.push(QrData::Segments(part));
    }

    Ok(parts)
}

/// Spreads the message of `input` over `symbol_count` symbols that readers
/// can put back together: the input of every symbol, in order. The symbols
/// share one version so they come out the same size, the smallest one that
/// fits the largest part.
pub fn structured_append_inputs(
    input: &QrCodeBuilder,
    symbol_count: u8,
) -> Result<Vec<QrCodeBuilder>, GenerateError> {
    let header = |index: usize, parity: u8| StructuredAppend {
        index: index as u8,
        total: symbol_count,
        parity,
    };
    validate_structured_append(&header(0, 0))?;

    let parts = split(&input.data, symbol_count as usize)?;

    // the parity covers the whole message and the header is the same size
    // whatever it holds, so every part is encoded once to learn both the
    // parity and the version the largest part needs
    let mut parity = 0;
    let mut version = input.encoding.min_version;
    for (index, part) in parts.iter().enumerate() {
        let encoding = QrEncoding::new(part, input.fnc1, Some(header(index, 0)), &input.encoding)
            .map_err(|error| match error {
            GenerateError::DataTooLarge { .. } => GenerateError::DataTooLarge {
                codes: symbol_count,
            },
            _ => error,
        })?;
        parity ^= encoding.parity();
        version = version.max(encoding.version());
    }

    Ok(parts
        .into_iter()
        .enumerate()
        .map(|(index, data)| QrCodeBuilder {
            data,
            fnc1: input.fnc1,
            structured_append: Some(header(index, parity)),
            encoding: EncodingOptions {
                min_version: version,
                ..input.encoding.clone()
            },
            style: input.style.clone(),
            svg: input.svg,
            image: input.image.clone(),
        })
        .collect())
}
