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
        // work on unrecoverable non-mirrored frames).
        if normal_parsed * 2 >= candidates.len() {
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
        for (grid_idx, (orig_bits, orig_conf)) in candidates.iter().enumerate() {
            let dim = orig_bits.height();
            if orig_conf.len() != dim * dim {
                continue;
            }
            let Ok(mut bits) = BitMatrix::from_bits(orig_bits.width(), dim, orig_bits.as_slice())
            else {
                continue;
            };
            let Ok(mut parser) = BitMatrixParser::new(&mut bits) else {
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

            // Pass 1: standard RS (0 erasures) per block across all views.
            for g in &group {
                for (bi, block) in g.blocks.iter().enumerate() {
                    if solved[bi].is_some() {
                        continue;
                    }
                    let num_data = block.num_data_codewords as usize;
                    let mut cw = block.codewords.clone();
                    if self.correct_errors(&mut cw, num_data).is_ok() {
                        cw.truncate(num_data);
                        solved[bi] = Some(cw);
                    }
                }
                if solved.iter().all(Option::is_some) {
                    break;
                }
            }

            // Pass 2: soft-decision errors-and-erasures RS on remaining blocks.
            if !solved.iter().all(Option::is_some) {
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
                        let max_s = ec_len - ERASURE_MIN_MARGIN;
                        let mut ranked: Vec<(f32, usize)> = g.confs[bi]
                            .iter()
                            .copied()
                            .enumerate()
                            .map(|(pos, c)| (c, pos))
                            .collect();
                        ranked.sort_by(|a, b| a.0.total_cmp(&b.0));

                        let mut s = 2usize;
                        while s <= max_s {
                            let erasures: Vec<usize> =
                                ranked.iter().take(s).map(|&(_, pos)| pos).collect();
                            let mut ints: Vec<i32> =
                                block.codewords.iter().map(|&b| b as i32).collect();
                            if self
                                .rs_decoder
                                .decode_with_erasures(
                                    &mut ints,
                                    ec_len as i32,
                                    &erasures,
                                    ERASURE_MIN_MARGIN,
                                )
                                .is_ok()
                            {
                                solved[bi] = Some(
                                    ints[..num_data].iter().map(|&v| v as u8).collect(),
                                );
                                break;
                            }
                            s += 2;
                        }
                    }
                    if solved.iter().all(Option::is_some) {
                        break;
                    }
                }
            }

            if solved.iter().all(Option::is_some) {
                let total_bytes: usize =
                    solved.iter().map(|b| b.as_ref().unwrap().len()).sum();
                let mut result_bytes = Vec::with_capacity(total_bytes);
                for b in &solved {
                    result_bytes.extend_from_slice(b.as_ref().unwrap());
                }
                if let Ok(decoded) = decoded_bit_stream_parser::decode(
                    &result_bytes,
                    first.version,
                    first.ec_level,
                    first.version.version_number(),
                    first.mask,
                ) {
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
        let num_codewords = codeword_bytes.len();
        let mut codeword_ints: Vec<i32> = codeword_bytes.iter().map(|&b| b as i32).collect();
        let num_ec_codewords = (num_codewords - num_data_codewords) as i32;
        self.rs_decoder
            .decode(&mut codeword_ints, num_ec_codewords)?;
        for i in 0..num_data_codewords {
            codeword_bytes[i] = codeword_ints[i] as u8;
        }
        Ok(())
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
