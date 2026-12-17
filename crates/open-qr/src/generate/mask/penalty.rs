use crate::generate::{
    canvas::PixelCanvas,
    format_info::{format_info_coordinates, format_info_encoded_bits},
    mask::{MASK_PATTERN_TABLE, MaskPattern},
};
use crate::symbol::ErrorCorrectionLevel;

/// Weighted penalty scores for the undesirable features
const PENALTY_SCORES: (u32, u32, u32, u32) = (3, 3, 40, 10); // N1, N2, N3, N4

impl PixelCanvas {
    /// pixel values as a flat row major grid
    /// penalty scoring expects every pixel to be set
    fn penalty_values(&self) -> Vec<bool> {
        self.iter().map(|(_, pixel)| pixel.unwrap().value).collect()
    }

    /// Find adjacent modules in row/column with the same color
    /// and assign a penalty value.
    ///
    /// Points: N1 + i
    /// i is the amount by which the number of adjacent modules of the same color exceeds 5
    pub fn penalty_n1(&self) -> u32 {
        Self::penalty_n1_scan(&self.penalty_values(), self.size() as usize)
    }

    fn penalty_n1_scan(values: &[bool], size: usize) -> u32 {
        fn count_runs(mut line: impl Iterator<Item = bool>, points: &mut u32) {
            let Some(first) = line.next() else {
                return;
            };
            let mut same_count = 1u32;
            let mut last = first;
            for module in line {
                if module == last {
                    same_count += 1;
                } else {
                    if same_count >= 5 {
                        *points += PENALTY_SCORES.0 + (same_count - 5);
                    }
                    last = module;
                    same_count = 1;
                }
            }
            if same_count >= 5 {
                *points += PENALTY_SCORES.0 + (same_count - 5);
            }
        }

        let mut points = 0u32;

        for line in 0..size {
            // the row at index `line`, then the column at index `line`
            count_runs(
                values[line * size..(line + 1) * size].iter().copied(),
                &mut points,
            );
            count_runs(values.iter().skip(line).step_by(size).copied(), &mut points);
        }

        points
    }

    /// Find 2x2 blocks with the same color and assign a penalty value
    ///
    /// Points: N2 * (m - 1) * (n - 1)
    pub fn penalty_n2(&self) -> u32 {
        Self::penalty_n2_scan(&self.penalty_values(), self.size() as usize)
    }

    fn penalty_n2_scan(values: &[bool], size: usize) -> u32 {
        let mut points = 0u32;

        for row in 0..size.saturating_sub(1) {
            let upper = &values[row * size..(row + 1) * size];
            let lower = &values[(row + 1) * size..(row + 2) * size];
            for col in 0..size - 1 {
                let count = upper[col] as u16
                    + upper[col + 1] as u16
                    + lower[col] as u16
                    + lower[col + 1] as u16;

                if count == 4 || count == 0 {
                    points += 1;
                }
            }
        }

        points * PENALTY_SCORES.1
    }

    /// Find 1:1:3:1:1 ratio (dark:light:dark:light:dark) pattern in row/column,
    /// preceded or followed by light area 4 modules wide
    ///
    /// Points: N3 * number of pattern found
    pub fn penalty_n3(&self) -> u32 {
        Self::penalty_n3_scan(&self.penalty_values(), self.size() as usize)
    }

    fn penalty_n3_scan(values: &[bool], size: usize) -> u32 {
        fn count_patterns(line: impl Iterator<Item = bool>, points: &mut u32) {
            let mut bits = 0u16;
            for (index, module) in line.enumerate() {
                bits = ((bits << 1) & 0x7ff) | module as u16;
                if index >= 10 && (bits == 0x5d0 || bits == 0x05d) {
                    *points += 1;
                }
            }
        }

        let mut points = 0u32;

        for line in 0..size {
            count_patterns(
                values[line * size..(line + 1) * size].iter().copied(),
                &mut points,
            );
            count_patterns(values.iter().skip(line).step_by(size).copied(), &mut points);
        }

        points * PENALTY_SCORES.2
    }

    /// Calculate proportion of dark modules in entire symbol
    ///
    /// Points: N4 * k
    ///
    /// k is the rating of the deviation of the proportion of dark modules
    /// in the symbol from 50% in steps of 5%
    pub fn penalty_n4(&self) -> u32 {
        Self::penalty_n4_scan(&self.penalty_values())
    }

    fn penalty_n4_scan(values: &[bool]) -> u32 {
        let modules_count = values.len();
        let dark_count = values.iter().filter(|&&value| value).count();

        let k = (((dark_count as f64 * 100f64) / modules_count as f64 / 5f64).ceil() - 10f64).abs()
            as u32;

        k * PENALTY_SCORES.3
    }

    /// Get the total penalty score (sum of all penalty scores)
    pub fn total_penalty(&self) -> u32 {
        let size = self.size() as usize;
        let values = self.penalty_values();
        Self::penalty_n1_scan(&values, size)
            + Self::penalty_n2_scan(&values, size)
            + Self::penalty_n3_scan(&values, size)
            + Self::penalty_n4_scan(&values)
    }

    /// Score a mask without applying and then undoing it on the canvas.
    pub fn total_penalty_with_mask(&self, mask_pattern: &MaskPattern) -> u32 {
        let size = self.size() as usize;
        let values = self
            .iter()
            .map(|(coords, pixel)| {
                let pixel = pixel.unwrap();
                pixel.value ^ (!pixel.reserved() && mask_pattern.get_mask_at(coords))
            })
            .collect::<Vec<bool>>();
        Self::penalty_n1_scan(&values, size)
            + Self::penalty_n2_scan(&values, size)
            + Self::penalty_n3_scan(&values, size)
            + Self::penalty_n4_scan(&values)
    }

    /// A reusable scorer for ranking every mask pattern on this canvas.
    ///
    /// The canvas must already carry its data and function patterns, with the
    /// format info areas reserved (their content is ignored); the scorer
    /// fills the format bits for each scored pattern itself.
    pub fn mask_penalty_scorer(
        &self,
        error_correction_level: ErrorCorrectionLevel,
    ) -> MaskPenaltyScorer {
        MaskPenaltyScorer::new(self, error_correction_level)
    }
}

/// Bit-packed unmasked and maskable planes for one QR canvas, sized to the
/// minimum number of 64-bit words per row (1 for V1..=V11, 2 for V12..=V27,
/// 3 for V28..=V40).
enum MaskPlanes {
    One {
        base: Vec<[u64; 1]>,
        maskable: Vec<[u64; 1]>,
    },
    Two {
        base: Vec<[u64; 2]>,
        maskable: Vec<[u64; 2]>,
    },
    Three {
        base: Vec<[u64; 3]>,
        maskable: Vec<[u64; 3]>,
    },
}

/// Position of one format-info bit inside the bit-packed row planes.
#[derive(Clone, Copy)]
struct FormatBitPos {
    row: u8,
    word: u8,
    mask: u64,
}

/// Scores mask patterns over one canvas without mutating it.
///
/// The unmasked values and maskable flags are bit-packed once per row into 1,
/// 2, or 3 `u64` words. Each mask pattern is scored in a single row-major
/// bit-parallel pass that computes N1 (horizontal and vertical), N2, N3
/// (horizontal and vertical), and N4 simultaneously using bitwise operations
/// and population counts.
pub struct MaskPenaltyScorer {
    size: usize,
    error_correction_level: ErrorCorrectionLevel,
    planes: MaskPlanes,
    /// packed positions of the 15 format bits in both copies (vertical, horizontal)
    format_positions: [(FormatBitPos, FormatBitPos); 15],
}

fn pack_planes<const WORDS: usize>(
    pixels_canvas: &PixelCanvas,
) -> (Vec<[u64; WORDS]>, Vec<[u64; WORDS]>) {
    let size = pixels_canvas.size() as usize;
    let mut base = Vec::with_capacity(size);
    let mut maskable = Vec::with_capacity(size);
    for row_pixels in pixels_canvas.rows() {
        let mut base_row = [0u64; WORDS];
        let mut maskable_row = [0u64; WORDS];
        for (col, pixel) in row_pixels.iter().enumerate() {
            let pixel = pixel.unwrap();
            let word = col >> 6;
            let bit = 1u64 << (col & 63);
            if pixel.value {
                base_row[word] |= bit;
            }
            if !pixel.reserved() {
                maskable_row[word] |= bit;
            }
        }
        base.push(base_row);
        maskable.push(maskable_row);
    }
    (base, maskable)
}

#[inline(always)]
fn bit_mask_words<const WORDS: usize>(count: usize) -> [u64; WORDS] {
    let mut mask = [0u64; WORDS];
    let mut word = 0;
    while word < WORDS {
        let start = word * 64;
        if count > start {
            let rem = count - start;
            mask[word] = if rem >= 64 {
                u64::MAX
            } else {
                (1u64 << rem) - 1
            };
        }
        word += 1;
    }
    mask
}

#[inline(always)]
fn shr_word<const WORDS: usize>(words: &[u64; WORDS], index: usize, shift: u32) -> u64 {
    let lo = words[index] >> shift;
    if index + 1 < WORDS {
        lo | (words[index + 1] << (64 - shift))
    } else {
        lo
    }
}

fn score_planes<const WORDS: usize>(
    size: usize,
    base: &mut [[u64; WORDS]],
    maskable: &[[u64; WORDS]],
    format_positions: &[(FormatBitPos, FormatBitPos); 15],
    error_correction_level: &ErrorCorrectionLevel,
    mask_pattern: &MaskPattern,
) -> u32 {
    let format_info = format_info_encoded_bits(error_correction_level, mask_pattern);
    for (bit_index, (vertical, horizontal)) in format_positions.iter().enumerate() {
        let dark = (format_info >> bit_index) & 1 != 0;
        if dark {
            base[vertical.row as usize][vertical.word as usize] |= vertical.mask;
            base[horizontal.row as usize][horizontal.word as usize] |= horizontal.mask;
        } else {
            base[vertical.row as usize][vertical.word as usize] &= !vertical.mask;
            base[horizontal.row as usize][horizontal.word as usize] &= !horizontal.mask;
        }
    }

    let row_mask = bit_mask_words::<WORDS>(size);
    let pair_mask = bit_mask_words::<WORDS>(size.saturating_sub(1));
    let n3_mask = bit_mask_words::<WORDS>(size.saturating_sub(10));

    let period = mask_pattern.row_period() as usize;
    let pattern_rows = &MASK_PATTERN_TABLE[*mask_pattern as usize];

    let mut n1_points = 0u32;
    let mut n2_blocks = 0u32;
    let mut n3_matches = 0u32;
    let mut dark_count = 0u32;

    let mut prev = [0u64; WORDS];
    // Vertical N1 run-length state across columns: bit c is 1 when the run
    // ending at the previous row has length >= 2, >= 3, >= 4, or >= 5.
    let mut v_ge2 = [0u64; WORDS];
    let mut v_ge3 = [0u64; WORDS];
    let mut v_ge4 = [0u64; WORDS];
    let mut v_ge5 = [0u64; WORDS];

    // Ring buffers for vertical N3 pattern matching (last 8 rows suffice since
    // we look back 4 and 7 rows for the 11-cell finder-like sequence).
    let mut row_hist = [[0u64; WORDS]; 8];
    let mut v_zeros4_hist = [[0u64; WORDS]; 8];
    let mut v_core7_hist = [[0u64; WORDS]; 8];

    let mut period_row = 0usize;
    for row in 0..size {
        let base_row = &base[row];
        let maskable_row = &maskable[row];
        let pattern_row = &pattern_rows[period_row];
        period_row += 1;
        if period_row == period {
            period_row = 0;
        }

        let mut curr = [0u64; WORDS];
        for w in 0..WORDS {
            let word = base_row[w] ^ (maskable_row[w] & pattern_row[w]);
            curr[w] = word;
            dark_count += word.count_ones();
        }

        // Horizontal N1: `same` has bit c = 1 when curr[c] == curr[c + 1].
        let mut h_same = [0u64; WORDS];
        for w in 0..WORDS {
            let curr_shr1 = shr_word(&curr, w, 1);
            h_same[w] = !(curr[w] ^ curr_shr1) & pair_mask[w];
        }
        let mut h_r2 = [0u64; WORDS];
        for w in 0..WORDS {
            h_r2[w] = h_same[w] & shr_word(&h_same, w, 1);
        }
        let mut h_r4 = [0u64; WORDS];
        for w in 0..WORDS {
            h_r4[w] = h_r2[w] & shr_word(&h_r2, w, 2);
        }
        for w in 0..WORDS {
            let prev_bit = if w > 0 { h_r4[w - 1] >> 63 } else { 0 };
            let starts = h_r4[w] & !((h_r4[w] << 1) | prev_bit);
            n1_points += h_r4[w].count_ones() + starts.count_ones() * 2;
        }

        // Horizontal N3: 10111010000 (core at c, zeros4 at c+7) or
        // 00001011101 (zeros4 at c, core at c+4).
        let mut h_zeros4 = [0u64; WORDS];
        let mut h_core7 = [0u64; WORDS];
        for w in 0..WORDS {
            let s0 = curr[w];
            let s1 = shr_word(&curr, w, 1);
            let s2 = shr_word(&curr, w, 2);
            let s3 = shr_word(&curr, w, 3);
            let s4 = shr_word(&curr, w, 4);
            let s5 = shr_word(&curr, w, 5);
            let s6 = shr_word(&curr, w, 6);
            h_zeros4[w] = !(s0 | s1 | s2 | s3);
            h_core7[w] = s0 & !s1 & s2 & s3 & s4 & !s5 & s6;
        }
        for w in 0..WORDS {
            let pat_a = h_core7[w] & shr_word(&h_zeros4, w, 7);
            let pat_b = h_zeros4[w] & shr_word(&h_core7, w, 4);
            n3_matches += ((pat_a | pat_b) & n3_mask[w]).count_ones();
        }

        // Vertical N1 and N2 (require a previous row).
        if row > 0 {
            let mut eq_v = [0u64; WORDS];
            for w in 0..WORDS {
                let same_v = !(curr[w] ^ prev[w]) & row_mask[w];
                eq_v[w] = same_v;

                let ge5_new = same_v & v_ge4[w] & !v_ge5[w];
                let ge6_plus = same_v & v_ge5[w];
                n1_points += ge5_new.count_ones() * 3 + ge6_plus.count_ones();
                v_ge5[w] = ge5_new | ge6_plus;
                v_ge4[w] = same_v & v_ge3[w];
                v_ge3[w] = same_v & v_ge2[w];
                v_ge2[w] = same_v;
            }
            for w in 0..WORDS {
                let eq_v_shr1 = shr_word(&eq_v, w, 1);
                let blocks = eq_v[w] & eq_v_shr1 & h_same[w];
                n2_blocks += blocks.count_ones();
            }
        }

        // Vertical N3.
        let slot = row & 7;
        row_hist[slot] = curr;
        if row >= 3 {
            let r1 = &row_hist[(row - 1) & 7];
            let r2 = &row_hist[(row - 2) & 7];
            let r3 = &row_hist[(row - 3) & 7];
            for w in 0..WORDS {
                v_zeros4_hist[slot][w] = !(curr[w] | r1[w] | r2[w] | r3[w]);
            }
        }
        if row >= 6 {
            let r1 = &row_hist[(row - 1) & 7];
            let r2 = &row_hist[(row - 2) & 7];
            let r3 = &row_hist[(row - 3) & 7];
            let r4 = &row_hist[(row - 4) & 7];
            let r5 = &row_hist[(row - 5) & 7];
            let r6 = &row_hist[(row - 6) & 7];
            for w in 0..WORDS {
                v_core7_hist[slot][w] = r6[w] & !r5[w] & r4[w] & r3[w] & r2[w] & !r1[w] & curr[w];
            }
        }
        if row >= 10 {
            let core_prev4 = &v_core7_hist[(row - 4) & 7];
            let zeros_prev7 = &v_zeros4_hist[(row - 7) & 7];
            let zeros_now = &v_zeros4_hist[slot];
            let core_now = &v_core7_hist[slot];
            for w in 0..WORDS {
                let pat_a = zeros_now[w] & core_prev4[w];
                let pat_b = core_now[w] & zeros_prev7[w];
                n3_matches += ((pat_a | pat_b) & row_mask[w]).count_ones();
            }
        }

        prev = curr;
    }

    let modules_count = (size * size) as f64;
    let k = (((dark_count as f64 * 100f64) / modules_count / 5f64).ceil() - 10f64).abs() as u32;

    n1_points + n2_blocks * PENALTY_SCORES.1 + n3_matches * PENALTY_SCORES.2 + k * PENALTY_SCORES.3
}

impl MaskPenaltyScorer {
    fn new(pixels_canvas: &PixelCanvas, error_correction_level: ErrorCorrectionLevel) -> Self {
        let size = pixels_canvas.size() as usize;
        let planes = if size <= 64 {
            let (base, maskable) = pack_planes::<1>(pixels_canvas);
            MaskPlanes::One { base, maskable }
        } else if size <= 128 {
            let (base, maskable) = pack_planes::<2>(pixels_canvas);
            MaskPlanes::Two { base, maskable }
        } else {
            let (base, maskable) = pack_planes::<3>(pixels_canvas);
            MaskPlanes::Three { base, maskable }
        };

        let mut format_positions = [(
            FormatBitPos {
                row: 0,
                word: 0,
                mask: 0,
            },
            FormatBitPos {
                row: 0,
                word: 0,
                mask: 0,
            },
        ); 15];
        for (bit_index, positions) in format_positions.iter_mut().enumerate() {
            let (vertical, horizontal) =
                format_info_coordinates(pixels_canvas.size(), bit_index as u8);
            *positions = (
                FormatBitPos {
                    row: vertical.row(),
                    word: vertical.col() >> 6,
                    mask: 1u64 << (vertical.col() & 63),
                },
                FormatBitPos {
                    row: horizontal.row(),
                    word: horizontal.col() >> 6,
                    mask: 1u64 << (horizontal.col() & 63),
                },
            );
        }

        Self {
            size,
            error_correction_level,
            planes,
            format_positions,
        }
    }

    /// The total penalty the canvas would score with this mask applied and
    /// the matching format info written.
    pub fn penalty(&mut self, mask_pattern: &MaskPattern) -> u32 {
        match &mut self.planes {
            MaskPlanes::One { base, maskable } => score_planes::<1>(
                self.size,
                base,
                maskable,
                &self.format_positions,
                &self.error_correction_level,
                mask_pattern,
            ),
            MaskPlanes::Two { base, maskable } => score_planes::<2>(
                self.size,
                base,
                maskable,
                &self.format_positions,
                &self.error_correction_level,
                mask_pattern,
            ),
            MaskPlanes::Three { base, maskable } => score_planes::<3>(
                self.size,
                base,
                maskable,
                &self.format_positions,
                &self.error_correction_level,
                mask_pattern,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::generate::{
        canvas::PixelCanvas,
        mask::{
            EXPECTED_PATTERN_0, EXPECTED_PATTERN_1, EXPECTED_PATTERN_2, EXPECTED_PATTERN_4,
            EXPECTED_PATTERN_5, MaskPattern,
        },
    };

    #[test]
    fn test_n1() {
        let test_data = &[
            1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, //
            0, 1, 1, 1, 0, 0, 1, 1, 1, 1, 1, //
            1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, //
            1, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, //
            1, 1, 1, 1, 1, 0, 1, 1, 1, 1, 1, //
            1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, //
            1, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, //
            1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, //
            0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, //
        ];
        let matrix = PixelCanvas::from_values(11, test_data);
        assert_eq!(matrix.penalty_n1(), 59);

        let matrix2 = PixelCanvas::from_values(6, EXPECTED_PATTERN_0);
        assert_eq!(matrix2.penalty_n1(), 0);

        let matrix3 = PixelCanvas::from_values(6, EXPECTED_PATTERN_1);
        assert_eq!(matrix3.penalty_n1(), 24);

        let matrix4 = PixelCanvas::from_values(6, EXPECTED_PATTERN_2);
        assert_eq!(matrix4.penalty_n1(), 24);

        let matrix5 = PixelCanvas::from_values(6, EXPECTED_PATTERN_5);
        assert_eq!(matrix5.penalty_n1(), 20);
    }

    #[test]
    fn test_n2() {
        let test_data = &[
            1, 1, 1, 1, 1, 1, 1, 1, //
            1, 1, 1, 0, 0, 0, 1, 1, //
            0, 1, 1, 1, 0, 0, 1, 1, //
            1, 0, 0, 0, 1, 1, 0, 1, //
            0, 0, 0, 0, 0, 0, 0, 0, //
            1, 0, 1, 1, 0, 0, 0, 0, //
            1, 1, 1, 1, 1, 0, 0, 0, //
            1, 1, 0, 0, 1, 0, 1, 1, //
        ];

        let matrix = PixelCanvas::from_values(8, test_data);
        assert_eq!(matrix.penalty_n2(), 45);

        let matrix2 = PixelCanvas::from_values(6, EXPECTED_PATTERN_0);
        assert_eq!(matrix2.penalty_n2(), 0);

        let matrix3 = PixelCanvas::from_values(6, EXPECTED_PATTERN_2);
        assert_eq!(matrix3.penalty_n2(), 30);

        let matrix4 = PixelCanvas::from_values(6, EXPECTED_PATTERN_4);
        assert_eq!(matrix4.penalty_n2(), 36);
    }

    #[test]
    fn test_n3() {
        let test_data = &[
            0, 1, 1, 0, 0, 1, 0, 1, 1, 1, 1, //
            0, 0, 0, 0, 1, 0, 1, 1, 1, 0, 1, //
            0, 1, 0, 0, 1, 1, 1, 1, 0, 0, 1, //
            0, 1, 1, 1, 1, 1, 0, 0, 1, 1, 1, //
            1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, //
            1, 0, 1, 0, 0, 0, 1, 1, 1, 1, 1, //
            0, 1, 1, 1, 0, 0, 1, 1, 0, 0, 1, //
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
            0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 1, //
            1, 0, 1, 1, 0, 0, 0, 1, 1, 1, 0, //
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
        ];
        let matrix = PixelCanvas::from_values(11, test_data);
        assert_eq!(matrix.penalty_n3(), 160);

        let test_data2 = &[
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
            1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0, //
            1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, //
            1, 0, 1, 0, 0, 0, 1, 1, 1, 1, 0, //
            0, 1, 1, 1, 0, 1, 1, 1, 0, 0, 1, //
            1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, //
            0, 1, 0, 0, 0, 1, 0, 1, 0, 1, 1, //
            1, 0, 1, 1, 0, 0, 0, 1, 1, 1, 0, //
            1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 1, //
        ];
        let matrix2 = PixelCanvas::from_values(11, test_data2);
        assert_eq!(matrix2.penalty_n3(), 280);
    }

    #[test]
    fn test_n4() {
        let test_data = [vec![1u8; 50], vec![0u8; 50]].concat();
        let matrix = PixelCanvas::from_values(10, &test_data);
        assert_eq!(matrix.penalty_n4(), 0);

        let test_data2 = [vec![1u8; 190], vec![0u8; 251]].concat();
        let matrix2 = PixelCanvas::from_values(21, &test_data2);
        assert_eq!(matrix2.penalty_n4(), 10);

        let test_data3 = [vec![1u8; 22], vec![0u8; 78]].concat();
        let matrix3 = PixelCanvas::from_values(10, &test_data3);
        assert_eq!(matrix3.penalty_n4(), 50);
    }

    #[test]
    fn masked_penalty_matches_mutating_canvas() {
        // a deterministic pseudo random grid large enough to exercise the
        // vertical 1:1:3:1:1 window (needs at least 11 rows), plus the small
        // reference pattern
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut random_values = Vec::new();
        for _ in 0..(21 * 21) {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            random_values.push(((state >> 33) & 1) as u8);
        }

        for (size, values) in [(6usize, EXPECTED_PATTERN_5.to_vec()), (21, random_values)] {
            let canvas = PixelCanvas::from_values(size as u8, &values);

            for mask_pattern in [
                MaskPattern::P0,
                MaskPattern::P1,
                MaskPattern::P2,
                MaskPattern::P3,
                MaskPattern::P4,
                MaskPattern::P5,
                MaskPattern::P6,
                MaskPattern::P7,
            ] {
                let expected = {
                    let mut masked_canvas = canvas.clone();
                    masked_canvas.apply_mask(&mask_pattern);
                    masked_canvas.penalty_n1()
                        + masked_canvas.penalty_n2()
                        + masked_canvas.penalty_n3()
                        + masked_canvas.penalty_n4()
                };

                assert_eq!(
                    canvas.total_penalty_with_mask(&mask_pattern),
                    expected,
                    "size={size} mask={mask_pattern:?}",
                );
            }
        }
    }

    #[test]
    fn bit_parallel_scorer_matches_reference_across_word_boundaries() {
        use crate::generate::{
            canvas::Pixel,
            format_info::{format_info_coordinates, format_info_encoded_bits},
            source::SourceInternal,
            utils::RowCol,
        };
        use crate::symbol::ErrorCorrectionLevel;
        use strum::VariantArray;

        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        // Cover 1-word (<=64), 2-word (65..=128), and 3-word (129..=177) widths,
        // especially sizes right next to 64 and 128 bit word boundaries.
        for size in [21u8, 29, 61, 65, 69, 125, 129, 177] {
            let mut canvas = PixelCanvas::new(size);
            for bit_index in 0..15u8 {
                let (v, h) = format_info_coordinates(size, bit_index);
                if !canvas.has_pixel(v) {
                    canvas.set_pixel(v, Pixel::new(false, true, SourceInternal::Format));
                }
                if !canvas.has_pixel(h) {
                    canvas.set_pixel(h, Pixel::new(false, true, SourceInternal::Format));
                }
            }
            for row in 0..size {
                for col in 0..size {
                    let coords = RowCol(row, col);
                    if canvas.has_pixel(coords) {
                        continue;
                    }
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let dark = ((state >> 33) & 1) != 0;
                    let reserved = ((state >> 34) & 7) == 0;
                    canvas.set_pixel(coords, Pixel::new(dark, reserved, SourceInternal::Padding));
                }
            }
            // Plant horizontal and vertical N3 patterns straddling word boundaries
            let pat = [
                true, false, true, true, true, false, true, false, false, false, false,
            ];
            if size >= 69 {
                for (i, &v) in pat.iter().enumerate() {
                    canvas.set_pixel_value(RowCol(12, 58 + i as u8), v);
                    canvas.set_pixel_value(RowCol(58 + i as u8, 63), v);
                }
            }
            if size >= 129 {
                for (i, &v) in pat.iter().enumerate() {
                    canvas.set_pixel_value(RowCol(12, 118 + i as u8), v);
                }
            }

            let level = ErrorCorrectionLevel::Quartile;
            let mut scorer = canvas.mask_penalty_scorer(level);
            for mask_pattern in MaskPattern::VARIANTS {
                let mut reference = canvas.clone();
                let format_bits = format_info_encoded_bits(&level, mask_pattern);
                for bit_index in 0..15u8 {
                    let (v, h) = format_info_coordinates(size, bit_index);
                    let dark = ((format_bits >> bit_index) & 1) == 1;
                    reference.set_pixel_value(v, dark);
                    reference.set_pixel_value(h, dark);
                }
                assert_eq!(
                    scorer.penalty(mask_pattern),
                    reference.total_penalty_with_mask(mask_pattern),
                    "size={size} mask={mask_pattern:?}",
                );
            }
        }
    }
}
