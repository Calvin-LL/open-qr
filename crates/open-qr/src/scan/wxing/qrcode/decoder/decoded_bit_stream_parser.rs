//! Port of `zxing/qrcode/decoder/decoded_bit_stream_parser.{hpp,cpp}`: decodes
//! the error-corrected byte stream segment by segment into raw byte chunks
//! tagged with their resolved IANA/WHATWG character encoding.
//!
//! Character set conversion itself is delegated to the host platform
//! (`TextDecoder` in JS/Wasm, `java.nio.charset.Charset` on Android) so the
//! Rust core stays small while supporting all ISO/IEC 18004 modes and ECIs.

use crate::scan::wxing::common::bitsource::BitSource;
use crate::scan::wxing::error::{ZXResult, format, reader};
use crate::scan::wxing::qrcode::error_correction_level::ErrorCorrectionLevel;
use crate::scan::wxing::qrcode::version::Version;
#[cfg(feature = "metadata")]
use crate::scan::wxing::result::Segment;
use crate::scan::wxing::result::{DecoderResult, TextChunk};
use crate::symbol::{Fnc1, StructuredAppend};

use super::mode::Mode;

const ALPHANUMERIC_CHARS: [u8; 45] = *b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
const GB2312_SUBSET: i32 = 1;

/// Kana/Kanji segment (Shift_JIS): 13 bits per character, expanded to two bytes.
fn decode_kanji_segment(
    bits: &mut BitSource,
    result: &mut Vec<u8>,
    mut count: i32,
) -> ZXResult<()> {
    if count * 13 > bits.available() {
        return Err(format("decodeKanjiSegment"));
    }
    while count > 0 {
        let two_bytes = bits.read_bits(13)?;
        let mut assembled = ((two_bytes / 0x0C0) << 8) | (two_bytes % 0x0C0);
        if assembled < 0x01F00 {
            assembled += 0x08140;
        } else {
            assembled += 0x0C140;
        }
        result.push(((assembled >> 8) & 0xFF) as u8);
        result.push((assembled & 0xFF) as u8);
        count -= 1;
    }
    Ok(())
}

/// GB2312 Hanzi segment (GBT 18284): 13 bits per character, expanded to two bytes.
fn decode_hanzi_segment(
    bits: &mut BitSource,
    result: &mut Vec<u8>,
    mut count: i32,
) -> ZXResult<()> {
    if count * 13 > bits.available() {
        return Err(format("decodeHanziSegment"));
    }
    while count > 0 {
        let two_bytes = bits.read_bits(13)?;
        let mut assembled = ((two_bytes / 0x060) << 8) | (two_bytes % 0x060);
        if assembled < 0x00A00 {
            // In the 0xA1A1 to 0xAAFE range
            assembled += 0x0A1A1;
        } else {
            // In the 0xB0A1 to 0xFAFE range
            assembled += 0x0A6A1;
        }
        result.push(((assembled >> 8) & 0xFF) as u8);
        result.push((assembled & 0xFF) as u8);
        count -= 1;
    }
    Ok(())
}

fn decode_byte_segment(bits: &mut BitSource, result: &mut Vec<u8>, count: i32) -> ZXResult<()> {
    if count < 0 || count * 8 > bits.available() {
        return Err(format("decodeByteSegment"));
    }
    if count == 0 {
        return Ok(());
    }
    result.reserve(count as usize);
    for _ in 0..count {
        result.push(bits.read_bits(8)? as u8);
    }
    Ok(())
}

fn decode_numeric_segment(
    bits: &mut BitSource,
    result: &mut Vec<u8>,
    mut count: i32,
) -> ZXResult<()> {
    while count >= 3 {
        if bits.available() < 10 {
            return Err(reader("format exception"));
        }
        let three = bits.read_bits(10)?;
        if three >= 1000 {
            return Err(reader(format!("Illegal value for 3-digit unit: {three}")));
        }
        result.push(ALPHANUMERIC_CHARS[(three / 100) as usize]);
        result.push(ALPHANUMERIC_CHARS[((three / 10) % 10) as usize]);
        result.push(ALPHANUMERIC_CHARS[(three % 10) as usize]);
        count -= 3;
    }
    if count == 2 {
        if bits.available() < 7 {
            return Err(reader("format exception"));
        }
        let two = bits.read_bits(7)?;
        if two >= 100 {
            return Err(reader(format!("Illegal value for 2-digit unit: {two}")));
        }
        result.push(ALPHANUMERIC_CHARS[(two / 10) as usize]);
        result.push(ALPHANUMERIC_CHARS[(two % 10) as usize]);
    } else if count == 1 {
        if bits.available() < 4 {
            return Err(reader("format exception"));
        }
        let d = bits.read_bits(4)?;
        if d >= 10 {
            return Err(reader(format!("Illegal value for digit unit: {d}")));
        }
        result.push(ALPHANUMERIC_CHARS[d as usize]);
    }
    Ok(())
}

fn to_alphanumeric_char(value: i32) -> ZXResult<u8> {
    if value < 0 || value as usize >= ALPHANUMERIC_CHARS.len() {
        return Err(format("toAlphaNumericChar"));
    }
    Ok(ALPHANUMERIC_CHARS[value as usize])
}

fn decode_alphanumeric_segment(
    bits: &mut BitSource,
    result: &mut Vec<u8>,
    mut count: i32,
) -> ZXResult<()> {
    let buf = result;
    while count > 1 {
        if bits.available() < 11 {
            return Err(format("decodeAlphanumericSegment"));
        }
        let next_two = bits.read_bits(11)?;
        buf.push(to_alphanumeric_char(next_two / 45)?);
        buf.push(to_alphanumeric_char(next_two % 45)?);
        count -= 2;
    }
    if count == 1 {
        if bits.available() < 6 {
            return Err(format("decodeAlphanumericSegment"));
        }
        let v = bits.read_bits(6)?;
        buf.push(to_alphanumeric_char(v)?);
    }

    Ok(())
}

fn parse_eci_value(bits: &mut BitSource) -> ZXResult<i32> {
    let first_byte = bits.read_bits(8)?;
    if (first_byte & 0x80) == 0 {
        return Ok(first_byte & 0x7F);
    }
    if (first_byte & 0xC0) == 0x80 {
        let second_byte = bits.read_bits(8)?;
        return Ok(((first_byte & 0x3F) << 8) | second_byte);
    }
    if (first_byte & 0xE0) == 0xC0 {
        let second_third = bits.read_bits(16)?;
        return Ok(((first_byte & 0x1F) << 16) | second_third);
    }
    Err(format("parseECIValue"))
}

struct PendingChunk {
    start: usize,
    end: usize,
    mode: Mode,
    explicit_charset: Option<&'static str>,
    #[cfg(feature = "metadata")]
    segment_index: usize,
}

pub fn decode(
    bytes: &[u8],
    version: &Version,
    ec_level: ErrorCorrectionLevel,
    version_number: i32,
    mask: u8,
) -> ZXResult<DecoderResult> {
    decode_with_options(bytes, version, ec_level, version_number, mask, false)
}

pub fn decode_strict(
    bytes: &[u8],
    version: &Version,
    ec_level: ErrorCorrectionLevel,
    version_number: i32,
    mask: u8,
) -> ZXResult<DecoderResult> {
    decode_with_options(bytes, version, ec_level, version_number, mask, true)
}

fn validate_trailing_padding(bits: &mut BitSource, bytes: &[u8]) -> bool {
    if bits.bit_offset() > 0 {
        let rem = (8 - bits.bit_offset()) as i32;
        if bits.read_bits(rem).ok() != Some(0) {
            return false;
        }
    }
    let rest = &bytes[bits.byte_offset()..];
    if rest.is_empty() {
        return true;
    }
    let iso_pad = rest
        .iter()
        .enumerate()
        .all(|(i, &b)| b == if i % 2 == 0 { 0xEC } else { 0x11 });
    let zero_pad = rest.iter().all(|&b| b == 0x00);
    iso_pad || zero_pad
}

fn decode_with_options(
    bytes: &[u8],
    version: &Version,
    ec_level: ErrorCorrectionLevel,
    version_number: i32,
    mask: u8,
    strict_padding: bool,
) -> ZXResult<DecoderResult> {
    let mut bits = BitSource::new(bytes);
    let mut result: Vec<u8> = Vec::with_capacity(50);
    #[cfg(feature = "metadata")]
    let mut segments = Vec::new();
    let mut pending: Vec<PendingChunk> = Vec::new();
    let mut mode_name = String::new();
    let mut fnc1 = None;
    let mut charset = "UTF-8";
    let mut current_eci_charset: Option<&'static str> = None;
    let mut saw_kanji = false;
    let mut structured_append = None;

    while bits.available() >= 4 {
        #[cfg(feature = "metadata")]
        let start = bits.byte_offset() * 8 + bits.bit_offset();
        let mode = Mode::for_bits(bits.read_bits(4)?)?;
        #[cfg(feature = "metadata")]
        let mut data = Vec::new();
        #[cfg(feature = "metadata")]
        let mut value = None;
        match mode {
            Mode::Terminator => break,
            Mode::Fnc1FirstPosition => fnc1 = Some(Fnc1::Gs1),
            Mode::Fnc1SecondPosition => {
                // An 8-bit AIM application indicator follows the mode
                // indicator. It names the data format and is not part of
                // the text.
                let indicator = bits.read_bits(8)?;
                fnc1 = Some(Fnc1::Aim(indicator as u8));
                #[cfg(feature = "metadata")]
                {
                    value = Some(indicator);
                }
            }
            Mode::StructuredAppend => {
                structured_append = Some(StructuredAppend {
                    index: bits.read_bits(4)? as u8,
                    total: bits.read_bits(4)? as u8 + 1,
                    parity: bits.read_bits(8)? as u8,
                });
            }
            Mode::Eci => {
                let eci_val = parse_eci_value(&mut bits)?;
                let (name, label) = eci_info(eci_val).ok_or_else(|| format("Unknown ECI"))?;
                charset = name;
                current_eci_charset = Some(label);
                #[cfg(feature = "metadata")]
                {
                    data = name.as_bytes().to_vec();
                    value = Some(eci_val);
                }
            }
            Mode::Hanzi => {
                let subset = bits.read_bits(4)?;
                let count = bits.read_bits(mode.character_count_bits(version))?;
                if subset != GB2312_SUBSET {
                    return Err(format("Unsupported Hanzi subset"));
                }
                let text_start = result.len();
                decode_hanzi_segment(&mut bits, &mut result, count)?;
                #[cfg(feature = "metadata")]
                {
                    data = result[text_start..].to_vec();
                }
                pending.push(PendingChunk {
                    start: text_start,
                    end: result.len(),
                    mode,
                    explicit_charset: None,
                    #[cfg(feature = "metadata")]
                    segment_index: segments.len(),
                });
                mode_name = mode.name().into();
            }
            _ => {
                let count = bits.read_bits(mode.character_count_bits(version))?;
                let text_start = result.len();
                match mode {
                    Mode::Numeric => decode_numeric_segment(&mut bits, &mut result, count)?,
                    Mode::Alphanumeric => {
                        decode_alphanumeric_segment(&mut bits, &mut result, count)?
                    }
                    Mode::Byte => decode_byte_segment(&mut bits, &mut result, count)?,
                    Mode::Kanji => {
                        saw_kanji = true;
                        decode_kanji_segment(&mut bits, &mut result, count)?;
                    }
                    _ => unreachable!(),
                }
                #[cfg(feature = "metadata")]
                {
                    data = result[text_start..].to_vec();
                }
                if mode == Mode::Alphanumeric && fnc1.is_some() {
                    // Preserve the encoded text in the segment. Unescape only
                    // the appended payload, compacting in place for FNC1.
                    let mut read = text_start;
                    let mut write = text_start;
                    while read < result.len() {
                        let mut ch = result[read];
                        read += 1;
                        if ch == b'%' {
                            if result.get(read) == Some(&b'%') {
                                read += 1;
                            } else {
                                ch = 0x1d;
                            }
                        }
                        result[write] = ch;
                        write += 1;
                    }
                    result.truncate(write);
                }
                // An empty segment adds no text, so it gets no chunk and
                // leaves the charset mode alone, but it is still listed.
                if result.len() > text_start {
                    pending.push(PendingChunk {
                        start: text_start,
                        end: result.len(),
                        mode,
                        explicit_charset: current_eci_charset,
                        #[cfg(feature = "metadata")]
                        segment_index: segments.len(),
                    });
                    mode_name = mode.name().into();
                }
            }
        }
        #[cfg(feature = "metadata")]
        segments.push(Segment {
            mode_name: mode.name(),
            start,
            end: bits.byte_offset() * 8 + bits.bit_offset(),
            data,
            value,
            charset: "utf-8",
        });
    }

    // An all-zero codeword block always has zero Reed-Solomon syndrome and
    // starts with Mode::Terminator (0000). Reject empty payloads backed only
    // by all-zero bytes so blank masked patches cannot decode as empty strings.
    if result.is_empty() && structured_append.is_none() && bytes.iter().all(|&b| b == 0) {
        return Err(format("All-zero empty QR bitstream"));
    }
    if strict_padding && !validate_trailing_padding(&mut bits, bytes) {
        return Err(format("Invalid QR bitstream trailing padding"));
    }

    let mut text_chunks: Vec<TextChunk> = Vec::with_capacity(pending.len());
    for chunk in pending {
        let slice = &result[chunk.start..chunk.end];
        let resolved = match chunk.mode {
            Mode::Numeric | Mode::Alphanumeric => "utf-8",
            Mode::Kanji => "shift_jis",
            Mode::Hanzi => "gb18030",
            Mode::Byte => chunk
                .explicit_charset
                .unwrap_or_else(|| guess_byte_charset(slice, saw_kanji)),
            _ => "utf-8",
        };
        #[cfg(feature = "metadata")]
        {
            segments[chunk.segment_index].charset = resolved;
        }
        if let Some(last) = text_chunks.last_mut() {
            if last.charset == resolved {
                last.bytes.extend_from_slice(slice);
                continue;
            }
        }
        text_chunks.push(TextChunk {
            bytes: slice.to_vec(),
            charset: resolved,
        });
    }

    Ok(DecoderResult {
        #[cfg(feature = "metadata")]
        raw_bytes: bytes.to_vec(),
        text: result,
        text_chunks,
        #[cfg(feature = "metadata")]
        segments,
        mask,
        ec_level: ec_level.name().into(),
        charset: charset.into(),
        qrcode_version: version_number,
        charset_mode: mode_name,
        structured_append,
        fnc1,
        other: None,
    })
}

/// Standard ISO/IEC 18004 / ZXing charset heuristic for BYTE segments without
/// an explicit ECI designator: distinguishes UTF-8, Shift_JIS (full-width and
/// half-width katakana), and ISO-8859-1.
fn guess_byte_charset(bytes: &[u8], prefer_shift_jis: bool) -> &'static str {
    if !bytes.iter().any(|&b| b >= 0x80) {
        return "utf-8";
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) && std::str::from_utf8(bytes).is_ok() {
        return "utf-8";
    }
    if std::str::from_utf8(bytes).is_ok() {
        return "utf-8";
    }

    let mut can_be_iso88591 = true;
    let mut can_be_sjis = true;
    let mut sjis_bytes_left = 0usize;
    let mut sjis_cur_katakana = 0usize;
    let mut sjis_max_katakana = 0usize;
    let mut sjis_cur_double = 0usize;
    let mut sjis_max_double = 0usize;

    for &b in bytes {
        if can_be_iso88591 {
            if (0x80..=0x9F).contains(&b)
                || b == 0x7F
                || (b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x1B))
            {
                can_be_iso88591 = false;
            }
        }
        if can_be_sjis {
            if sjis_bytes_left > 0 {
                if b < 0x40 || b == 0x7F || b > 0xFC {
                    can_be_sjis = false;
                } else {
                    sjis_bytes_left -= 1;
                }
            } else if b == 0x80 || b == 0xA0 || b > 0xEF {
                can_be_sjis = false;
            } else if (0xA1..=0xDF).contains(&b) {
                sjis_cur_double = 0;
                sjis_cur_katakana += 1;
                sjis_max_katakana = sjis_max_katakana.max(sjis_cur_katakana);
            } else if b > 0x7F {
                sjis_bytes_left = 1;
                sjis_cur_katakana = 0;
                sjis_cur_double += 1;
                sjis_max_double = sjis_max_double.max(sjis_cur_double);
            } else {
                sjis_cur_katakana = 0;
                sjis_cur_double = 0;
            }
        }
    }
    if sjis_bytes_left > 0 {
        can_be_sjis = false;
    }

    if can_be_sjis
        && (prefer_shift_jis || !can_be_iso88591 || sjis_max_katakana >= 3 || sjis_max_double >= 3)
    {
        return "shift_jis";
    }
    if can_be_iso88591 {
        return "iso-8859-1";
    }
    if can_be_sjis {
        return "shift_jis";
    }
    "utf-8"
}

/// Maps an ECI designator to `(legacy_eci_name, platform_charset_label)`.
/// `legacy_eci_name` preserves `Segment.data` compatibility for ECI segments;
/// `platform_charset_label` is a WHATWG `TextDecoder` label, or one of the
/// labels `crate::scan::decode_beyond_whatwg` takes.
fn eci_info(value: i32) -> Option<(&'static str, &'static str)> {
    Some(match value {
        0 | 2 => ("Cp437", "ibm437"),
        1 | 3 => ("ISO8859_1", "iso-8859-1"),
        4 => ("ISO8859_2", "iso-8859-2"),
        5 => ("ISO8859_3", "iso-8859-3"),
        6 => ("ISO8859_4", "iso-8859-4"),
        7 => ("ISO8859_5", "iso-8859-5"),
        8 => ("ISO8859_6", "iso-8859-6"),
        9 => ("ISO8859_7", "iso-8859-7"),
        10 => ("ISO8859_8", "iso-8859-8"),
        11 => ("ISO8859_9", "iso-8859-9"),
        12 => ("ISO8859_10", "iso-8859-10"),
        13 => ("ISO8859_11", "windows-874"),
        15 => ("ISO8859_13", "iso-8859-13"),
        16 => ("ISO8859_14", "iso-8859-14"),
        17 => ("ISO8859_15", "iso-8859-15"),
        18 => ("ISO8859_16", "iso-8859-16"),
        20 => ("SJIS", "shift_jis"),
        21 => ("Cp1250", "windows-1250"),
        22 => ("Cp1251", "windows-1251"),
        23 => ("Cp1252", "windows-1252"),
        24 => ("Cp1256", "windows-1256"),
        25 => ("UnicodeBigUnmarked", "utf-16be"),
        26 => ("UTF8", "utf-8"),
        27 | 170 => ("ASCII", "utf-8"),
        28 => ("Big5", "big5"),
        29 => ("GB18030", "gb18030"),
        30 => ("EUC_KR", "euc-kr"),
        31 => ("GBK", "gbk"),
        32 => ("GB18030", "gb18030"),
        33 => ("UnicodeLittleUnmarked", "utf-16le"),
        34 => ("UTF_32BE", "utf-32be"),
        35 => ("UTF_32LE", "utf-32le"),
        899 => ("Binary", "binary"),
        _ => return None,
    })
}
