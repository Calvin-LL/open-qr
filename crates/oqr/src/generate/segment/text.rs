//! Splits text into Numeric, Alphanumeric, Kanji and Byte segments.

use crate::generate::{
    data_mode::{CharacterCountIndicatorBitLengthVersionRange, DataMode},
    eci::EciCharset,
};
use std::{cmp::Ordering, collections::BinaryHeap};

/// The charset the Byte segments of a text are written in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ByteCharset {
    /// What readers assume when a symbol says nothing else.
    Utf8,
    /// A charset that holds the text in fewer bytes than UTF-8. Readers
    /// only know about it from an ECI before the first Byte segment.
    Eci(&'static EciCharset),
}

/// How text may be written, beyond Numeric, Alphanumeric and Byte mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextEncoding {
    /// Whether Kanji mode may be used.
    pub kanji: bool,
    pub byte_charset: ByteCharset,
}

impl TextEncoding {
    /// Kanji mode and UTF-8 bytes.
    #[cfg(test)]
    pub const STANDARD: Self = Self {
        kanji: true,
        byte_charset: ByteCharset::Utf8,
    };

    /// `DataMode::possible_modes_mask` without the modes that are off.
    fn modes_mask(&self, c: char, fnc1: bool) -> u8 {
        let mask = DataMode::possible_modes_mask(c, fnc1);
        if self.kanji {
            mask
        } else {
            mask & !KANJI_MODE_BIT
        }
    }
}

/// The mode bit of Kanji in `DataMode::possible_modes_mask`.
const KANJI_MODE_BIT: u8 = 1 << 2;

/// The mode bit of Byte in `DataMode::possible_modes_mask`.
const BYTE_MODE_BIT: u8 = 1 << 3;

/// A contiguous sequence of characters of a text that share a mode.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TextSegment {
    pub(super) mode: DataMode,
    /// The first char index of the segment
    pub(super) start: u16,
    /// The number of characters in the segment
    pub(super) len: u16,
}

impl TextSegment {
    /// Get the end index of the segment
    /// The first index that is not part of the segment
    pub fn end(&self) -> u16 {
        self.start + self.len
    }
}

/// A text and the segments it was split into.
#[derive(Debug)]
pub struct SegmentedText {
    pub(super) segments: Vec<TextSegment>,
    /// byte offset of every char index in the text, with one final entry for
    /// the total length, so segments slice in constant time
    pub(super) byte_offsets: Vec<u32>,
}

/// One maximal run of characters that the same set of modes can encode.
#[derive(Clone, Copy)]
struct Run {
    start: u16,
    end: u16,
    /// see `DataMode::possible_modes_mask`
    mask: u8,
    byte_len: u16,
    /// characters that take two alphanumeric characters to spell: percent
    /// signs in an FNC1 symbol
    alphanumeric_extra: u16,
}

impl Run {
    fn len(&self) -> u16 {
        self.end - self.start
    }

    /// What the character count indicator would hold for this run in each
    /// automatic mode, indexed like `DataMode::AUTOMATIC`.
    fn counts(&self) -> [u16; 4] {
        [
            self.len(),
            self.len() + self.alphanumeric_extra,
            self.len(),
            self.byte_len,
        ]
    }
}

/// The byte offset of every char index, with one final entry for the total
/// byte length.
fn char_byte_offsets(data: &str) -> Vec<u32> {
    let mut byte_offsets = Vec::with_capacity(data.len() + 1);
    byte_offsets.extend(
        data.char_indices()
            .map(|(byte_offset, _)| byte_offset as u32),
    );
    byte_offsets.push(data.len() as u32);
    byte_offsets
}

impl SegmentedText {
    /// The byte range of the text a segment covers.
    pub fn byte_range(&self, segment: &TextSegment) -> std::ops::Range<usize> {
        self.byte_offsets[segment.start as usize] as usize
            ..self.byte_offsets[segment.end() as usize] as usize
    }

    /// Segment the given text using 1 segment
    #[cfg(test)]
    pub fn segment_uniformly(data: &str, fnc1: bool) -> Self {
        Self::segment_uniformly_in(data, fnc1, TextEncoding::STANDARD)
    }

    /// `segment_uniformly` with the modes `encoding` leaves on. Byte
    /// segments are counted in UTF-8 whatever its charset.
    pub fn segment_uniformly_in(data: &str, fnc1: bool, encoding: TextEncoding) -> Self {
        let modes_mask = data
            .chars()
            .fold(0b1111u8, |acc, c| acc & encoding.modes_mask(c, fnc1));

        // the lowest set bit is the first mode in order of preference
        // that can encode every character
        let mode = DataMode::AUTOMATIC[modes_mask.trailing_zeros() as usize];

        let byte_offsets = char_byte_offsets(data);
        Self {
            segments: vec![TextSegment {
                mode,
                start: 0,
                len: (byte_offsets.len() - 1) as u16,
            }],
            byte_offsets,
        }
    }

    /// Segment the given text using dynamic programming over character-mode
    /// runs to find the optimal segments, with Byte segments in UTF-8
    #[cfg(test)]
    pub fn segment_optimally(
        data: &str,
        version_range: &CharacterCountIndicatorBitLengthVersionRange,
        fnc1: bool,
    ) -> Self {
        Self::segment_optimally_in(data, version_range, fnc1, TextEncoding::STANDARD)
            .expect("UTF-8 Byte mode can encode every character")
    }

    /// `segment_optimally` with the modes and the Byte charset `encoding`
    /// asks for. `None` when the text has a character that neither the
    /// charset nor another mode can encode. The search does not count the ECI that declares
    /// the charset, so the caller compares the finished symbols instead.
    pub fn segment_optimally_in(
        data: &str,
        version_range: &CharacterCountIndicatorBitLengthVersionRange,
        fnc1: bool,
        encoding: TextEncoding,
    ) -> Option<Self> {
        let mut byte_offsets = Vec::with_capacity(data.len() + 1);
        let mut runs: Vec<Run> = Vec::new();
        let mut char_idx = 0u16;
        for (byte_offset, c) in data.char_indices() {
            byte_offsets.push(byte_offset as u32);
            let mut mask = encoding.modes_mask(c, fnc1);
            let byte_len = match encoding.byte_charset {
                ByteCharset::Utf8 => c.len_utf8() as u16,
                ByteCharset::Eci(charset) => match charset.encode(c) {
                    Some((_, len)) => len as u16,
                    None => {
                        mask &= !BYTE_MODE_BIT;
                        0
                    }
                },
            };
            if mask == 0 {
                return None;
            }
            let alphanumeric_extra = (fnc1 && c == '%') as u16;
            if let Some(last) = runs.last_mut()
                && last.mask == mask
            {
                last.end = char_idx + 1;
                last.byte_len += byte_len;
                last.alphanumeric_extra += alphanumeric_extra;
            } else {
                runs.push(Run {
                    start: char_idx,
                    end: char_idx + 1,
                    mask,
                    byte_len,
                    alphanumeric_extra,
                });
            }
            char_idx += 1;
        }
        byte_offsets.push(data.len() as u32);

        let metadata_bits: [u16; 4] =
            DataMode::AUTOMATIC.map(|mode| mode.header_bit_len(version_range) as u16);

        // Fast path: single run (e.g. all-numeric or all-alphanumeric string).
        if let [run] = runs[..] {
            let counts = run.counts();
            let mut best_mode = DataMode::Byte;
            let mut best_cost = u32::MAX;
            for (mode_index, &mode) in DataMode::AUTOMATIC.iter().enumerate() {
                if run.mask & (1 << mode_index) == 0 {
                    continue;
                }
                let cost =
                    metadata_bits[mode_index] as u32 + mode.data_bit_len(counts[mode_index]) as u32;
                if cost < best_cost {
                    best_cost = cost;
                    best_mode = mode;
                }
            }
            return Some(Self {
                byte_offsets,
                segments: vec![TextSegment {
                    mode: best_mode,
                    start: run.start,
                    len: run.len(),
                }],
            });
        }

        // Flat-array Dijkstra matching `pathfinding::dijkstra`'s exact heap
        // behavior without hashing or per-node neighbor Vec allocations.
        #[derive(Clone, Copy, Eq, PartialEq)]
        struct HeapEntry {
            cost: u16,
            node: u32,
        }
        impl Ord for HeapEntry {
            fn cmp(&self, other: &Self) -> Ordering {
                other.cost.cmp(&self.cost)
            }
        }
        impl PartialOrd for HeapEntry {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }

        let num_runs = runs.len();
        let num_nodes = 1 + num_runs * 4;
        let mut best_cost = vec![u16::MAX; num_nodes];
        let mut parent = vec![u32::MAX; num_nodes];
        let mut heap = BinaryHeap::with_capacity(num_runs * 2);

        best_cost[0] = 0;
        heap.push(HeapEntry { cost: 0, node: 0 });

        let mut target_node = u32::MAX;
        while let Some(HeapEntry { cost, node }) = heap.pop() {
            let node_idx = node as usize;
            if cost > best_cost[node_idx] {
                continue;
            }
            // the mode the previous run was encoded in and how many
            // characters of that mode it held
            let (next_run_idx, prev) = if node_idx == 0 {
                (0usize, None)
            } else {
                let run_idx = (node_idx - 1) >> 2;
                if run_idx + 1 == num_runs {
                    target_node = node;
                    break;
                }
                let mode_idx = (node_idx - 1) & 3;
                (
                    run_idx + 1,
                    Some((mode_idx, runs[run_idx].counts()[mode_idx])),
                )
            };

            let run = runs[next_run_idx];
            let counts = run.counts();
            let base_node = 1 + next_run_idx * 4;

            for (mode_index, &mode) in DataMode::AUTOMATIC.iter().enumerate() {
                if run.mask & (1 << mode_index) == 0 {
                    continue;
                }
                let count = counts[mode_index];
                let edge_cost = match prev {
                    Some((prev_mode_index, prev_count)) if prev_mode_index == mode_index => {
                        mode.data_bit_len(prev_count + count) - mode.data_bit_len(prev_count)
                    }
                    _ => metadata_bits[mode_index] + mode.data_bit_len(count),
                };
                let next_cost = cost + edge_cost;
                let next_node = base_node + mode_index;
                if next_cost < best_cost[next_node] {
                    best_cost[next_node] = next_cost;
                    parent[next_node] = node;
                    heap.push(HeapEntry {
                        cost: next_cost,
                        node: next_node as u32,
                    });
                }
            }
        }

        // Reconstruct path in reverse and merge adjacent runs with the same mode.
        let mut chosen_modes = vec![0u8; num_runs];
        let mut cur = target_node as usize;
        while cur != 0 {
            let run_idx = (cur - 1) >> 2;
            let mode_idx = (cur - 1) & 3;
            chosen_modes[run_idx] = mode_idx as u8;
            cur = parent[cur] as usize;
        }

        let mut merged_segments: Vec<TextSegment> = Vec::new();
        for (run, &mode_index) in runs.iter().zip(&chosen_modes) {
            let mode = DataMode::AUTOMATIC[mode_index as usize];
            if let Some(last) = merged_segments.last_mut()
                && last.mode == mode
            {
                last.len += run.len();
                continue;
            }
            merged_segments.push(TextSegment {
                mode,
                start: run.start,
                len: run.len(),
            });
        }

        Some(Self {
            byte_offsets,
            segments: merged_segments,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::generate::version::Version;

    use super::*;
    use insta::assert_debug_snapshot;

    #[test]
    fn test_segment_uniformly() {
        let data = "1234567890".to_string();
        let segmented_string = SegmentedText::segment_uniformly(&data, false);
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Numeric,
                start: 0,
                len: 10,
            },
        ]
        ");

        let data = "1234567890A".to_string();
        let segmented_string = SegmentedText::segment_uniformly(&data, false);
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Alphanumeric,
                start: 0,
                len: 11,
            },
        ]
        ");

        let data = "1234567890A口".to_string();
        let segmented_string = SegmentedText::segment_uniformly(&data, false);
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Byte,
                start: 0,
                len: 12,
            },
        ]
        ");
    }

    #[test]
    fn test_segment_optimally() {
        let data = "1234567890".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Numeric,
                start: 0,
                len: 10,
            },
        ]
        ");

        let data = "1234567890A".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Numeric,
                start: 0,
                len: 10,
            },
            TextSegment {
                mode: Alphanumeric,
                start: 10,
                len: 1,
            },
        ]
        ");

        let data = "1A".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Alphanumeric,
                start: 0,
                len: 2,
            },
        ]
        ");

        let data = "ABCD1234567".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Alphanumeric,
                start: 0,
                len: 4,
            },
            TextSegment {
                mode: Numeric,
                start: 4,
                len: 7,
            },
        ]
        ");

        // the switch is not worth it with larger versions
        let version = Version::V40;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Alphanumeric,
                start: 0,
                len: 11,
            },
        ]
        ");

        let data = "ABCD1234567口".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Alphanumeric,
                start: 0,
                len: 4,
            },
            TextSegment {
                mode: Numeric,
                start: 4,
                len: 7,
            },
            TextSegment {
                mode: Kanji,
                start: 11,
                len: 1,
            },
        ]
        ");

        let data = "1a口".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Byte,
                start: 0,
                len: 3,
            },
        ]
        ");

        let data = "1🕴🏽a口".to_string();
        let version = Version::V1;
        let segmented_string = SegmentedText::segment_optimally(
            &data,
            &CharacterCountIndicatorBitLengthVersionRange::from(&version),
            false,
        );
        assert_debug_snapshot!(segmented_string.segments, @r"
        [
            TextSegment {
                mode: Byte,
                start: 0,
                len: 5,
            },
        ]
        ");
    }

    #[test]
    fn segment_optimally_matches_dijkstra_on_mixed_strings() {
        use pathfinding::prelude::dijkstra;
        use strum::IntoEnumIterator;

        fn dijkstra_reference(
            data: &str,
            version_range: &CharacterCountIndicatorBitLengthVersionRange,
        ) -> Vec<TextSegment> {
            let char_mode_masks: Vec<u8> = data
                .chars()
                .map(|c| DataMode::possible_modes_mask(c, false))
                .collect();
            let char_count = char_mode_masks.len() as u16;
            let mut run_ends = vec![0u16; char_mode_masks.len()];
            for index in (0..char_mode_masks.len()).rev() {
                if index + 1 < char_mode_masks.len()
                    && char_mode_masks[index + 1] == char_mode_masks[index]
                {
                    run_ends[index] = run_ends[index + 1];
                } else {
                    run_ends[index] = index as u16 + 1;
                }
            }
            let byte_offsets = char_byte_offsets(data);
            let encoded_bit_len = |segment: &TextSegment| {
                let byte_len = (byte_offsets[segment.end() as usize]
                    - byte_offsets[segment.start as usize]) as u16;
                let count = match segment.mode {
                    DataMode::Byte => byte_len,
                    _ => segment.len,
                };
                segment.mode.header_bit_len(version_range) as u16 + segment.mode.data_bit_len(count)
            };

            let result = dijkstra(
                &None::<TextSegment>,
                |segment| {
                    let mut neighbors = Vec::new();
                    let segment_end = segment.as_ref().map(|segment| segment.end()).unwrap_or(0);
                    let curr_mode_mask = char_mode_masks[segment_end as usize];
                    let first_diff_mode_index = run_ends[segment_end as usize];
                    for (mode_index, mode) in DataMode::AUTOMATIC.iter().enumerate() {
                        if curr_mode_mask & (1 << mode_index) == 0 {
                            continue;
                        }
                        let new_seg = TextSegment {
                            mode: *mode,
                            start: segment_end,
                            len: first_diff_mode_index - segment_end,
                        };
                        neighbors.push((
                            Some(new_seg),
                            if segment.is_some() && new_seg.mode == segment.unwrap().mode {
                                let extended_segment = TextSegment {
                                    mode: segment.unwrap().mode,
                                    start: segment.unwrap().start,
                                    len: segment.unwrap().len + new_seg.len,
                                };
                                encoded_bit_len(&extended_segment)
                                    - encoded_bit_len(segment.as_ref().unwrap())
                            } else {
                                encoded_bit_len(&new_seg)
                            },
                        ));
                    }
                    neighbors
                },
                |segment| char_count == segment.as_ref().map(|segment| segment.end()).unwrap_or(0),
            );
            let segments: Vec<TextSegment> = result.unwrap().0.into_iter().flatten().collect();
            let mut merged = Vec::<TextSegment>::new();
            for segment in segments {
                if let Some(last) = merged.last_mut()
                    && last.mode == segment.mode
                {
                    last.len += segment.len;
                    continue;
                }
                merged.push(segment);
            }
            merged
        }

        let alphabet: &[char] = &[
            '0', '1', '9', 'A', 'Z', ' ', '/', 'a', 'z', '漢', '終', '🌀',
        ];
        let mut state = 0xdead_beef_cafe_babeu64;
        for _ in 0..300 {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let len = 1 + ((state >> 32) % 48) as usize;
            let mut s = String::new();
            for _ in 0..len {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let ch = alphabet[((state >> 32) as usize) % alphabet.len()];
                let repeat = 1 + ((state >> 48) % 4) as usize;
                for _ in 0..repeat {
                    s.push(ch);
                }
            }
            for vr in CharacterCountIndicatorBitLengthVersionRange::iter() {
                let actual = SegmentedText::segment_optimally(&s, &vr, false).segments;
                let expected = dijkstra_reference(&s, &vr);
                assert_eq!(actual, expected, "mismatch for data={s:?}, vr={vr:?}");
            }
        }
    }
}
