//! Port of `zxing/qrcode/decoder/decoder.{hpp,cpp}`: the full module matrix to
//! text decoding chain, including the fallback that reads once normally and,
//! on failure, reads again mirrored.

use crate::scan::wxing::common::bitmatrix::BitMatrix;
use crate::scan::wxing::common::reedsolomon::{GenericGF, ReedSolomonDecoder};
use crate::scan::wxing::error::{ZXResult, reader};
use crate::scan::wxing::qrcode::version::Version;
use crate::scan::wxing::result::{DecoderResult, QRCodeDecoderMetaData};

use super::bitmatrixparser::BitMatrixParser;
use super::datablock::{deinterleave_blocks, get_data_blocks};
use super::decoded_bit_stream_parser;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecoderState {
    NotStart,
    Start,
    ReadVersion,
    ReadErrorCorrectionLevel,
    ReadCodewords,
    Finish,
}

pub struct Decoder {
    rs_decoder: ReedSolomonDecoder,
    pub state: DecoderState,
    /// Fixed pattern matching score; the fork uses it as the confidence that
    /// this region really is a QR code
    pub possible_fix: f32,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Decoder {
    pub fn new() -> Self {
        Self {
            rs_decoder: ReedSolomonDecoder::new(GenericGF::qr_code_field_256()),
            state: DecoderState::NotStart,
            possible_fix: 0.0,
        }
    }

    /// Decodes in the normal orientation first, and on failure mirrors the
    /// matrix and decodes again (matching the original's two-stage `decode`).
    pub fn decode(&mut self, bits: &mut BitMatrix) -> ZXResult<DecoderResult> {
        let mut bits2 = BitMatrix::from_bits(bits.width(), bits.height(), bits.as_slice())?;
        if let Ok(rst) = self.decode_once(bits, false) {
            return Ok(rst);
        }
        let mut result = self.decode_once(&mut bits2, true)?;
        result.other = Some(QRCodeDecoderMetaData { mirrored: true });
        Ok(result)
    }

    fn decode_once(&mut self, bits: &mut BitMatrix, is_mirror: bool) -> ZXResult<DecoderResult> {
        let mut parser = BitMatrixParser::new(bits)?;
        if is_mirror {
            parser.remask();
            parser.set_mirror(true);
            parser
                .read_version()
                .map_err(|_| reader("Decoder::decode mirror & no mirror"))?;
            parser.read_format_information()?;
            // Version and format information read in the mirrored orientation
            // means the code really is mirrored, so transpose the matrix and
            // start over
            parser.mirror_matrix();
        }

        self.state = DecoderState::Start;
        self.possible_fix = 0.0;

        let version: &Version = parser
            .read_version()
            .map_err(|_| reader("Decoder::decode mirror & no mirror"))?;
        self.state = DecoderState::ReadVersion;

        let fixed_pattern_score = estimate_fixed_pattern(parser.bits_ref(), version)?;

        let format_info = parser.read_format_information()?;
        let ec_level = format_info.error_correction_level();
        self.state = DecoderState::ReadErrorCorrectionLevel;

        let codewords = parser
            .read_codewords()
            .map_err(|_| reader("Decoder::decode mirror & no mirror"))?;
        self.state = DecoderState::ReadCodewords;
        self.possible_fix = fixed_pattern_score;

        let mut data_blocks = get_data_blocks(&codewords, version, ec_level)?;
        let total_bytes: i32 = data_blocks.iter().map(|b| b.num_data_codewords).sum();

        let mut result_bytes = Vec::with_capacity(total_bytes as usize);
        for block in data_blocks.iter_mut() {
            let num_data = block.num_data_codewords as usize;
            self.correct_errors(&mut block.codewords, num_data)?;
            result_bytes.extend_from_slice(&block.codewords[..num_data]);
        }
        self.state = DecoderState::Finish;

        decoded_bit_stream_parser::decode(
            &result_bytes,
            version,
            ec_level,
            version.version_number(),
            format_info.data_mask(),
        )
    }

    /// Decodes from several thresholded views of the same sampled homography,
    /// each paired with per-module confidence values (`y * dim + x`). Combines
    /// individually RS-verified blocks across views and falls back to
    /// errors-and-erasures RS decoding (requiring at least 4 spare syndrome
    /// bytes per block) on still-unsolved blocks. Returns the decoded result
    /// along with the index of the representative grid.
    pub fn decode_soft_grids(
        &mut self,
        candidates: &[(BitMatrix, Vec<f32>)],
    ) -> Option<(DecoderResult, usize)> {
        if candidates.is_empty() {
            return None;
        }
        let (res, normal_parsed) = self.decode_soft_grids_oriented(candidates, false);
        if let Some(decoded) = res {
            return Some(decoded);
        }
        // Only try the mirrored orientation when normal orientation did not
        // consistently parse valid format information (avoids doubling erasure
        // work on unrecoverable non-mirrored frames, especially when extreme
        // skew thresholds fail format parsing on >50% of views).
        if normal_parsed * 4 >= candidates.len() || normal_parsed >= 6 {
            return None;
        }
        let (res, _) = self.decode_soft_grids_oriented(candidates, true);
        let (mut decoded, grid_idx) = res?;
        decoded.other = Some(QRCodeDecoderMetaData { mirrored: true });
        Some((decoded, grid_idx))
    }

    fn decode_soft_grids_oriented(
        &mut self,
        candidates: &[(BitMatrix, Vec<f32>)],
        is_mirror: bool,
    ) -> (Option<(DecoderResult, usize)>, usize) {
        const ERASURE_MIN_MARGIN: usize = 4;

        struct ParsedGrid {
            grid_idx: usize,
            version: &'static Version,
            ec_level: crate::scan::wxing::qrcode::error_correction_level::ErrorCorrectionLevel,
            mask: u8,
            blocks: Vec<super::datablock::DataBlock>,
            confs: Vec<Vec<f32>>,
        }

        let mut parsed: Vec<ParsedGrid> = Vec::new();
        let mut scratch_bits = BitMatrix::default();
        for (grid_idx, (orig_bits, orig_conf)) in candidates.iter().enumerate() {
            let dim = orig_bits.height();
            if orig_conf.len() != dim * dim {
                continue;
            }
            if scratch_bits
                .reuse_from(orig_bits.width(), dim, orig_bits.as_slice())
                .is_err()
            {
                continue;
            }
            let Ok(mut parser) = BitMatrixParser::new(&mut scratch_bits) else {
                continue;
            };
            let conf_buf;
            let conf_slice: &[f32] = if is_mirror {
                parser.set_mirror(true);
                if parser.read_version().is_err() || parser.read_format_information().is_err() {
                    continue;
                }
                parser.mirror_matrix();
                conf_buf = transpose_grid(orig_conf, dim);
                &conf_buf
            } else {
                orig_conf
            };
            let Ok(version) = parser.read_version() else {
                continue;
            };
            let Ok(format_info) = parser.read_format_information() else {
                continue;
            };
            let ec_level = format_info.error_correction_level();
            let mask = format_info.data_mask();
            let Ok((raw_cw, raw_conf)) = parser.read_codewords_with_confidence(conf_slice) else {
                continue;
            };
            let Ok(blocks) = get_data_blocks(&raw_cw, version, ec_level) else {
                continue;
            };
            let Ok(conf_blocks) = deinterleave_blocks(&raw_conf, version, ec_level) else {
                continue;
            };
            let confs: Vec<Vec<f32>> = conf_blocks.into_iter().map(|(_, c)| c).collect();
            parsed.push(ParsedGrid {
                grid_idx,
                version,
                ec_level,
                mask,
                blocks,
                confs,
            });
        }
        let parsed_count = parsed.len();
        if parsed.is_empty() {
            return (None, 0);
        }

        // Collect distinct (version, ec_level, mask) hypotheses in order of frequency.
        let mut keys: Vec<(i32, u8, u8, usize)> = Vec::new();
        for p in &parsed {
            let key = (p.version.version_number(), p.ec_level as u8, p.mask);
            if let Some(entry) = keys
                .iter_mut()
                .find(|e| (e.0, e.1, e.2) == key)
            {
                entry.3 += 1;
            } else {
                keys.push((key.0, key.1, key.2, 1));
            }
        }
        keys.sort_by(|a, b| b.3.cmp(&a.3));

        for (ver_num, ec_u8, mask, _) in keys.into_iter().take(2) {
            let group: Vec<&ParsedGrid> = parsed
                .iter()
                .filter(|p| {
                    p.version.version_number() == ver_num
                        && (p.ec_level as u8) == ec_u8
                        && p.mask == mask
                })
                .collect();
            let first = group[0];
            let num_blocks = first.blocks.len();
            let mut solved: Vec<Option<Vec<u8>>> = vec![None; num_blocks];
            let mut solved_view: Vec<Option<usize>> = vec![None; num_blocks];
            // For small-EC blocks (ec_len <= 10: V1-L, V1-M, V2-L) corrected at
            // full radius (2*e + 1 >= ec_len), hold single-view results until a
            // second view agrees or the grid passes fixed-pattern + strict
            // padding validation.
            let mut tentative: Vec<Option<(Vec<u8>, usize)>> = vec![None; num_blocks];
            let mut used_erasures = false;
            let mut require_strict_padding = false;

            // Pass 1: standard RS (0 erasures) per block across all views.
            let mut failed_p1: Vec<Vec<&[u8]>> = vec![Vec::new(); num_blocks];
            for g in &group {
                for (bi, block) in g.blocks.iter().enumerate() {
                    if solved[bi].is_some() {
                        continue;
                    }
                    let raw_slice = block.codewords.as_slice();
                    if failed_p1[bi].contains(&raw_slice) {
                        continue;
                    }
                    let num_data = block.num_data_codewords as usize;
                    let ec_len = block.codewords.len() - num_data;
                    let mut cw = block.codewords.clone();
                    if let Ok(err_count) = self.correct_errors_count(&mut cw, num_data) {
                        cw.truncate(num_data);
                        let small_full_radius = ec_len <= 10 && err_count * 2 + 1 >= ec_len;
                        if small_full_radius {
                            if let Some((ref prev, _)) = tentative[bi] {
                                if *prev == cw {
                                    solved[bi] = Some(cw);
                                    solved_view[bi] = Some(g.grid_idx);
                                    tentative[bi] = None;
                                }
                            } else {
                                tentative[bi] = Some((cw, g.grid_idx));
                            }
                        } else {
                            solved[bi] = Some(cw);
                            solved_view[bi] = Some(g.grid_idx);
                            tentative[bi] = None;
                        }
                    } else {
                        failed_p1[bi].push(raw_slice);
                    }
                }
                if solved.iter().all(Option::is_some) {
                    break;
                }
            }

            // Promote any uncorroborated small-EC full-radius block only when
            // the sampled matrix has strong fixed-pattern agreement, and force
            // strict trailing-padding validation on the decoded bitstream.
            for bi in 0..num_blocks {
                if solved[bi].is_none() {
                    if let Some((cw, g_idx)) = tentative[bi].take() {
                        let fixed_ok = estimate_fixed_pattern(&candidates[g_idx].0, first.version)
                            .is_ok_and(|score| score >= 0.45);
                        if fixed_ok {
                            solved[bi] = Some(cw);
                            solved_view[bi] = Some(g_idx);
                            require_strict_padding = true;
                        }
                    }
                }
            }

            // Pass 2: soft-decision errors-and-erasures RS on remaining blocks.
            if !solved.iter().all(Option::is_some) {
                let mut failed_p2: Vec<Vec<(&[u8], [u8; 32], u8)>> = vec![Vec::new(); num_blocks];
                let mut ranked: Vec<(f32, usize)> = Vec::new();
                let mut erasures_buf = [0usize; 32];
                for g in &group {
                    for (bi, block) in g.blocks.iter().enumerate() {
                        if solved[bi].is_some() {
                            continue;
                        }
                        let num_data = block.num_data_codewords as usize;
                        let ec_len = block.codewords.len() - num_data;
                        if ec_len < ERASURE_MIN_MARGIN + 2 {
                            continue;
                        }
                        let max_s = (ec_len - ERASURE_MIN_MARGIN).min(block.codewords.len()).min(32);
                        ranked.clear();
                        ranked.extend(g.confs[bi].iter().copied().enumerate().map(|(pos, c)| (c, pos)));
                        ranked.sort_by(|a, b| a.0.total_cmp(&b.0));

                        let mut era_key = [0u8; 32];
                        for (k, &(_, pos)) in ranked.iter().take(max_s).enumerate() {
                            erasures_buf[k] = pos;
                            era_key[k] = pos as u8;
                        }
                        let raw_slice = block.codewords.as_slice();
                        let max_s_u8 = max_s as u8;
                        if failed_p2[bi]
                            .iter()
                            .any(|&(prev_cw, prev_era, prev_len)| {
                                prev_len == max_s_u8
                                    && prev_cw == raw_slice
                                    && prev_era[..max_s] == era_key[..max_s]
                            })
                        {
                            continue;
                        }

                        let mut cw = block.codewords.clone();
                        if self.rs_decoder.decode_bytes_erasure_sweep(
                            &mut cw,
                            ec_len,
                            &erasures_buf[..max_s],
                            ERASURE_MIN_MARGIN,
                        ) {
                            cw.truncate(num_data);
                            solved[bi] = Some(cw);
                            solved_view[bi] = Some(g.grid_idx);
                            used_erasures = true;
                        } else {
                            failed_p2[bi].push((raw_slice, era_key, max_s_u8));
                        }
                    }
                    if solved.iter().all(Option::is_some) {
                        break;
                    }
                }
            }

            if solved.iter().all(Option::is_some) {
                let first_view = solved_view[0];
                let used_multi_view = solved_view.iter().any(|&v| v != first_view);
                let strict = used_erasures || used_multi_view || require_strict_padding;
                let total_bytes: usize =
                    solved.iter().map(|b| b.as_ref().unwrap().len()).sum();
                let mut result_bytes = Vec::with_capacity(total_bytes);
                for b in &solved {
                    result_bytes.extend_from_slice(b.as_ref().unwrap());
                }
                let parsed_result = if strict {
                    decoded_bit_stream_parser::decode_strict(
                        &result_bytes,
                        first.version,
                        first.ec_level,
                        first.version.version_number(),
                        first.mask,
                    )
                } else {
                    decoded_bit_stream_parser::decode(
                        &result_bytes,
                        first.version,
                        first.ec_level,
                        first.version.version_number(),
                        first.mask,
                    )
                };
                if let Ok(decoded) = parsed_result {
                    self.state = DecoderState::Finish;
                    return (Some((decoded, first.grid_idx)), parsed_count);
                }
            }
        }
        (None, parsed_count)
    }

    /// Port of `correctErrors`: runs Reed-Solomon correction over one block and
    /// writes back only the data portion.
    fn correct_errors(&self, codeword_bytes: &mut [u8], num_data_codewords: usize) -> ZXResult<()> {
        self.correct_errors_count(codeword_bytes, num_data_codewords)
            .map(|_| ())
    }

    fn correct_errors_count(
        &self,
        codeword_bytes: &mut [u8],
        num_data_codewords: usize,
    ) -> ZXResult<usize> {
        let num_ec_codewords = codeword_bytes.len() - num_data_codewords;
        self.rs_decoder
            .decode_bytes_count(codeword_bytes, num_ec_codewords)
    }
}

/// Port of `Decoder::estimateFixedPattern`: how well the actual values at the
/// fixed pattern positions agree with the expected ones, normalized to [0,1].
/// Note that the original samples with x and y swapped (`get(i, j)`, where i
/// is the row); that is reproduced here.
pub fn estimate_fixed_pattern(bits: &BitMatrix, version: &Version) -> ZXResult<f32> {
    let fixed_pattern_value = version.build_fixed_pattern_value()?;
    let fixed_pattern_template = version.build_fixed_pattern_template()?;

    let mut sum = 0i32;
    let mut count = 0i32;
    for i in 0..bits.height() {
        for j in 0..bits.width() {
            if fixed_pattern_template.get(i, j) != 0 {
                sum += 1;
                if bits.get(i, j) == fixed_pattern_value.get(i, j) {
                    count += 1;
                }
            }
        }
    }
    if sum == 0 {
        return Ok(0.0);
    }
    let score = 2.0 * count as f32 / sum as f32 - 1.0;
    Ok(if score > 0.0 { score } else { 0.0 })
}

fn transpose_grid(grid: &[f32], dim: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; dim * dim];
    for y in 0..dim {
        for x in 0..dim {
            out[x * dim + y] = grid[y * dim + x];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::wxing::qrcode::error_correction_level::ErrorCorrectionLevel;

    #[test]
    fn rejects_truncated_byte_segment_and_all_zero_payload() {
        let v1 = Version::for_number(1).unwrap();
        // Byte mode (0100) with declared length 250 inside a 19-byte V1-L payload.
        let mut truncated = vec![0u8; 19];
        truncated[0] = 0x4F;
        truncated[1] = 0xA0;
        assert!(
            decoded_bit_stream_parser::decode(&truncated, v1, ErrorCorrectionLevel::L, 1, 0)
                .is_err()
        );

        // All-zero bytes decode to Mode::Terminator with empty payload; must be rejected.
        let zeros = vec![0u8; 19];
        assert!(
            decoded_bit_stream_parser::decode(&zeros, v1, ErrorCorrectionLevel::L, 1, 0).is_err()
        );

        // Valid Byte mode "HI" with ISO 0xEC/0x11 padding passes strict check,
        // while corrupted trailing padding is rejected by decode_strict.
        let mut valid = vec![0x40, 0x24, 0x84, 0x90];
        for i in 0..15 {
            valid.push(if i % 2 == 0 { 0xEC } else { 0x11 });
        }
        let ok =
            decoded_bit_stream_parser::decode_strict(&valid, v1, ErrorCorrectionLevel::L, 1, 0)
                .unwrap();
        assert_eq!(ok.text, b"HI");

        let mut bad_pad = valid.clone();
        bad_pad[10] = 0x5A;
        assert!(
            decoded_bit_stream_parser::decode_strict(&bad_pad, v1, ErrorCorrectionLevel::L, 1, 0)
                .is_err()
        );
    }

    #[test]
    fn soft_grids_zero_false_positives_on_random_noise() {
        let mut decoder = Decoder::new();
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };

        // Test V1 (21x21, small EC), V2 (25x25, small EC), and V5 (37x37, multi-block).
        // Write valid format bits (L, mask 0 => 0x77C4) so format parsing succeeds
        // and the RS + bitstream safeguards carry the full burden of rejection.
        let format_bits: i32 = 0x77C4;
        for &dim in &[21usize, 25, 37] {
            for _trial in 0..250 {
                let mut views = Vec::with_capacity(6);
                for _v in 0..6 {
                    let mut bits = BitMatrix::square(dim).unwrap();
                    let mut conf = vec![0.0f32; dim * dim];
                    for y in 0..dim {
                        for x in 0..dim {
                            let r = next();
                            if (r & 1) != 0 {
                                bits.set(x, y);
                            }
                            conf[y * dim + x] = ((r >> 8) & 0xff) as f32;
                        }
                    }
                    // Stamp valid format bits into the top-left L copy.
                    let coords = [
                        (0, 8),
                        (1, 8),
                        (2, 8),
                        (3, 8),
                        (4, 8),
                        (5, 8),
                        (7, 8),
                        (8, 8),
                        (8, 7),
                        (8, 5),
                        (8, 4),
                        (8, 3),
                        (8, 2),
                        (8, 1),
                        (8, 0),
                    ];
                    for (bit_idx, &(x, y)) in coords.iter().enumerate() {
                        let bit = ((format_bits >> (14 - bit_idx)) & 1) != 0;
                        if bit {
                            bits.set(x, y);
                        } else if bits.get(x, y) != 0 {
                            bits.flip(x, y);
                        }
                    }
                    views.push((bits, conf));
                }
                assert!(
                    decoder.decode_soft_grids(&views).is_none(),
                    "false positive on random {dim}x{dim} noise grid"
                );
            }
        }
    }
}
