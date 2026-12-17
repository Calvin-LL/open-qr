//! Putting a message that was split over several symbols with Structured
//! Append back together.

use crate::{scan::Code, symbol::StructuredAppend};

#[derive(Debug, Clone)]
struct Part {
    text: String,
    bytes: Vec<u8>,
}

/// Collects the scanned codes of one message that was split over several
/// codes, in any order and from any number of scans, and joins them once
/// every part has been seen.
///
/// ```no_run
/// # fn frames() -> Vec<(Vec<u8>, usize, usize)> { Vec::new() }
/// use open_qr::scan::{RgbaImage, ScannedSequence, Scanner};
///
/// let scanner = Scanner::load()?;
/// let mut sequence = ScannedSequence::new();
/// for (rgba, width, height) in frames() {
///     for code in scanner.scan(RgbaImage::new(&rgba, width, height)?)? {
///         sequence.add(&code);
///     }
///     if let Some(message) = sequence.text() {
///         println!("{message}");
///         break;
///     }
/// }
/// # Ok::<(), open_qr::scan::ScanError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct ScannedSequence {
    parity: u8,
    /// One slot per code of the sequence, empty until the first part arrives.
    parts: Vec<Option<Part>>,
}

impl ScannedSequence {
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes one scanned code. Returns whether it is a part of this message:
    /// `false` for a code that is not part of a split message, and for a
    /// part of another message than the one the first part belonged to.
    /// A part that was already added is kept as it was.
    pub fn add(&mut self, code: &Code) -> bool {
        match code.structured_append() {
            Some(header) => self.insert(header, || Part {
                text: code.text(),
                bytes: code.bytes().to_vec(),
            }),
            None => false,
        }
    }

    fn insert(&mut self, header: StructuredAppend, part: impl FnOnce() -> Part) -> bool {
        if header.index >= header.total {
            return false;
        }
        if self.parts.is_empty() {
            self.parity = header.parity;
            self.parts.resize_with(header.total as usize, || None);
        } else if self.parts.len() != header.total as usize || self.parity != header.parity {
            return false;
        }
        self.parts[header.index as usize].get_or_insert_with(part);
        true
    }

    /// How many codes the message was split over, once a part has arrived.
    pub fn total(&self) -> Option<u8> {
        (!self.parts.is_empty()).then_some(self.parts.len() as u8)
    }

    /// The byte every part carries to identify the message, once a part has
    /// arrived.
    pub fn parity(&self) -> Option<u8> {
        (!self.parts.is_empty()).then_some(self.parity)
    }

    /// The positions, starting at 0, of the parts still to be scanned.
    pub fn missing(&self) -> Vec<u8> {
        (0u8..)
            .zip(&self.parts)
            .filter_map(|(index, part)| part.is_none().then_some(index))
            .collect()
    }

    /// Whether every part has arrived.
    pub fn is_complete(&self) -> bool {
        self.complete().is_some()
    }

    /// The parts in order, once every one has arrived.
    fn complete(&self) -> Option<Vec<&Part>> {
        if self.parts.is_empty() {
            return None;
        }
        self.parts.iter().map(Option::as_ref).collect()
    }

    /// The whole message as text, once every part has arrived.
    pub fn text(&self) -> Option<String> {
        let parts = self.complete()?;
        Some(parts.iter().map(|part| part.text.as_str()).collect())
    }

    /// The whole message as the bytes the codes hold, once every part has
    /// arrived.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        let parts = self.complete()?;
        Some(parts.iter().flat_map(|part| &part.bytes).copied().collect())
    }

    /// Forgets every part, to collect another message.
    pub fn clear(&mut self) {
        self.parts.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add(sequence: &mut ScannedSequence, index: u8, total: u8, parity: u8, text: &str) -> bool {
        let header = StructuredAppend {
            index,
            total,
            parity,
        };
        sequence.insert(header, || Part {
            text: text.to_owned(),
            bytes: text.as_bytes().to_vec(),
        })
    }

    #[test]
    fn parts_join_in_order_whatever_order_they_arrive_in() {
        let mut sequence = ScannedSequence::new();
        assert_eq!(sequence.total(), None);
        assert_eq!(sequence.text(), None);
        assert!(!sequence.is_complete());

        assert!(add(&mut sequence, 2, 3, 7, "three"));
        assert_eq!(sequence.total(), Some(3));
        assert_eq!(sequence.parity(), Some(7));
        assert_eq!(sequence.missing(), [0, 1]);
        assert!(add(&mut sequence, 0, 3, 7, "one "));
        assert_eq!(sequence.text(), None);
        assert!(add(&mut sequence, 1, 3, 7, "two "));

        assert!(sequence.is_complete());
        assert!(sequence.missing().is_empty());
        assert_eq!(sequence.text().as_deref(), Some("one two three"));
        assert_eq!(sequence.bytes().as_deref(), Some(&b"one two three"[..]));

        sequence.clear();
        assert_eq!(sequence.total(), None);
        assert!(add(&mut sequence, 0, 1, 9, "alone"));
        assert_eq!(sequence.text().as_deref(), Some("alone"));
    }

    #[test]
    fn parts_of_another_message_are_refused() {
        let mut sequence = ScannedSequence::new();
        assert!(add(&mut sequence, 0, 2, 7, "first "));
        assert!(!add(&mut sequence, 1, 3, 7, "another total"));
        assert!(!add(&mut sequence, 1, 2, 8, "another parity"));
        assert!(!add(&mut sequence, 2, 2, 7, "past the end"));
        // A part scanned twice keeps what it first held
        assert!(add(&mut sequence, 0, 2, 7, "again "));
        assert!(add(&mut sequence, 1, 2, 7, "second"));
        assert_eq!(sequence.text().as_deref(), Some("first second"));
    }
}
