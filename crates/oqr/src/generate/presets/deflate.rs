//! Lightweight RFC 1950 (zlib) + RFC 1951 (DEFLATE) encoder tailored for
//! 1-bit `square_png` QR images.
//!
//! Because `square_png` generates scanlines row by row with known vertical
//! repetition (`scale` identical scanlines per module row and `4 * scale`
//! identical quiet-zone rows), this encoder emits horizontal RLE (`dist = 1`)
//! and vertical scanline/row backreferences (`dist = stride`) directly into
//! a compact token stream, then picks the smaller of fixed or dynamic
//! canonical Huffman coding per block.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

const ADLER_MOD: u32 = 65_521;
const MAX_DEFLATE_DIST: usize = 32_768;
const MAX_MATCH_LEN: usize = 258;
const MIN_MATCH_LEN: usize = 3;
const BLOCK_TOKEN_LIMIT: usize = 16_384;

/// RFC 1951 code-length alphabet transmission order.
const CLEN_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Compile-time lookup table mapping `length - 3` (`0..=255`) to
/// `(symbol - 257, extra_bits, extra_value)`.
const LENGTH_TABLE: [(u8, u8, u8); 256] = build_length_table();

const fn build_length_table() -> [(u8, u8, u8); 256] {
    const BASE_LEN: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const EXTRA_BITS: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    let mut table = [(0u8, 0u8, 0u8); 256];
    let mut code = 0usize;
    while code < 29 {
        let base = BASE_LEN[code] as usize;
        let extra = EXTRA_BITS[code];
        let count = if code == 28 { 1 } else { 1usize << extra };
        let mut offset = 0usize;
        while offset < count {
            let len = base + offset;
            if len <= 258 {
                table[len - 3] = (code as u8, extra, offset as u8);
            }
            offset += 1;
        }
        code += 1;
    }
    table
}

/// Bit-reverses the low `len` bits of `code` so canonical MSB-first Huffman
/// codes can be written LSB-first into the DEFLATE bitstream.
#[inline]
const fn reverse_bits(mut code: u16, len: u8) -> u16 {
    let mut out = 0u16;
    let mut i = 0;
    while i < len {
        out = (out << 1) | (code & 1);
        code >>= 1;
        i += 1;
    }
    out
}

/// Compile-time fixed Huffman code table (`(reversed_code, bit_len)`).
const FIXED_LITLEN: [(u16, u8); 288] = build_fixed_litlen();

const fn build_fixed_litlen() -> [(u16, u8); 288] {
    let mut table = [(0u16, 0u8); 288];
    let mut sym = 0usize;
    while sym < 288 {
        let (code, len) = if sym <= 143 {
            (0x030 + sym as u16, 8)
        } else if sym <= 255 {
            (0x190 + (sym - 144) as u16, 9)
        } else if sym <= 279 {
            ((sym - 256) as u16, 7)
        } else {
            (0x0c0 + (sym - 280) as u16, 8)
        };
        table[sym] = (reverse_bits(code, len), len);
        sym += 1;
    }
    table
}

const FIXED_DIST: [u16; 30] = build_fixed_dist();

const fn build_fixed_dist() -> [u16; 30] {
    let mut table = [0u16; 30];
    let mut sym = 0usize;
    while sym < 30 {
        table[sym] = reverse_bits(sym as u16, 5);
        sym += 1;
    }
    table
}

/// Maps a DEFLATE match distance `1..=32768` to `(dist_symbol, extra_bits, extra_value)`.
#[inline]
fn encode_distance(dist: u16) -> (u8, u8, u16) {
    debug_assert!((1..=32_768).contains(&dist));
    if dist <= 4 {
        return ((dist - 1) as u8, 0, 0);
    }
    let d = dist - 1;
    let msb = (15 - d.leading_zeros()) as u8;
    let extra = msb - 1;
    let sym = (msb << 1) + ((d >> extra) as u8 & 1);
    let extra_val = d & ((1u16 << extra) - 1);
    (sym, extra, extra_val)
}

#[derive(Clone, Copy)]
enum Token {
    Literal(u8),
    Match { len: u16, dist: u16 },
}

struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    buf: u64,
    nbits: u8,
}

impl<'a> BitWriter<'a> {
    #[inline]
    fn write_bits(&mut self, bits: u64, nbits: u8) {
        self.buf |= bits << self.nbits;
        self.nbits += nbits;
        if self.nbits >= 32 {
            self.out.extend_from_slice(&(self.buf as u32).to_le_bytes());
            self.buf >>= 32;
            self.nbits -= 32;
        }
    }

    fn flush_to_byte(&mut self) {
        while self.nbits >= 8 {
            self.out.push(self.buf as u8);
            self.buf >>= 8;
            self.nbits -= 8;
        }
        if self.nbits > 0 {
            self.out.push(self.buf as u8);
            self.buf = 0;
            self.nbits = 0;
        }
    }
}

/// Adler-32 accumulator with an `O(row_len)` closed-form update for repeated
/// scanlines.
struct Adler32 {
    s1: u32,
    s2: u32,
}

impl Adler32 {
    fn new() -> Self {
        Self { s1: 1, s2: 0 }
    }

    /// Feeds `slice` repeated `repeat` times into the checksum in `O(slice.len())`.
    fn update_repeated(&mut self, slice: &[u8], repeat: u32) {
        if slice.is_empty() || repeat == 0 {
            return;
        }
        // Compute the single-copy Adler delta (a0 = 0, b0 = 0) using deferred
        // modulo in 5552-byte chunks so u32 arithmetic never overflows.
        let mut sum1 = 0u32;
        let mut sum2 = 0u32;
        for chunk in slice.chunks(5552) {
            for &byte in chunk {
                sum1 += u32::from(byte);
                sum2 += sum1;
            }
            sum1 %= ADLER_MOD;
            sum2 %= ADLER_MOD;
        }

        let len_mod = (slice.len() as u64) % u64::from(ADLER_MOD);
        let k = u64::from(repeat);
        let k_mod = k % u64::from(ADLER_MOD);
        // k * (k - 1) / 2 mod 65521, computed without overflow for any u32 `repeat`.
        let tri = if k.is_multiple_of(2) {
            ((k / 2) % u64::from(ADLER_MOD)) * ((k - 1) % u64::from(ADLER_MOD))
        } else {
            (k % u64::from(ADLER_MOD)) * (((k - 1) / 2) % u64::from(ADLER_MOD))
        } % u64::from(ADLER_MOD);

        let s1_0 = u64::from(self.s1);
        let s2_0 = u64::from(self.s2);
        let d1 = u64::from(sum1);
        let d2 = u64::from(sum2);
        let m = u64::from(ADLER_MOD);

        let new_s1 = (s1_0 + k_mod * d1) % m;
        let new_s2 = (s2_0 + k_mod * ((len_mod * s1_0 + d2) % m) + tri * ((len_mod * d1) % m)) % m;

        self.s1 = new_s1 as u32;
        self.s2 = new_s2 as u32;
    }

    fn finish(self) -> u32 {
        (self.s2 << 16) | self.s1
    }
}

/// Builds length-limited canonical Huffman code lengths (`<= max_bits`) for
/// `freqs`. Symbols with `freq == 0` receive length `0`.
fn build_huffman_lengths(freqs: &[u32], max_bits: u8, lengths: &mut [u8]) {
    lengths.fill(0);
    let mut active: Vec<usize> = freqs
        .iter()
        .enumerate()
        .filter_map(|(sym, &f)| (f > 0).then_some(sym))
        .collect();

    if active.is_empty() {
        return;
    }
    if active.len() == 1 {
        lengths[active[0]] = 1;
        return;
    }

    // Standard Huffman tree using a binary min-heap.
    // Nodes 0..n are leaves; nodes n.. are internal nodes storing (left, right).
    let n = active.len();
    let mut children: Vec<(usize, usize)> = Vec::with_capacity(n - 1);
    let mut heap: BinaryHeap<Reverse<(u64, u16, usize)>> = BinaryHeap::with_capacity(n);
    for (idx, &sym) in active.iter().enumerate() {
        heap.push(Reverse((u64::from(freqs[sym]), 0, idx)));
    }
    while heap.len() > 1 {
        let Reverse((f1, d1, id1)) = heap.pop().unwrap();
        let Reverse((f2, d2, id2)) = heap.pop().unwrap();
        let parent_id = n + children.len();
        children.push((id1, id2));
        heap.push(Reverse((f1 + f2, d1.max(d2) + 1, parent_id)));
    }

    // Walk top-down to assign depths (always acyclic, depth < n).
    let root = heap.pop().unwrap().0.2;
    let mut depths = vec![0u8; n + children.len()];
    let mut stack = Vec::with_capacity(n);
    stack.push(root);
    while let Some(node) = stack.pop() {
        if node >= n {
            let (left, right) = children[node - n];
            let next_depth = depths[node].saturating_add(1);
            depths[left] = next_depth;
            depths[right] = next_depth;
            stack.push(left);
            stack.push(right);
        }
    }

    let mut overflowed = false;
    for (idx, &sym) in active.iter().enumerate() {
        let d = depths[idx];
        if d > max_bits {
            lengths[sym] = max_bits;
            overflowed = true;
        } else {
            lengths[sym] = d;
        }
    }

    if !overflowed {
        return;
    }

    // Clamp repair: adjust lengths until the Kraft sum equals `1 << max_bits`.
    let target = 1u64 << max_bits;
    let mut kraft: u64 = active
        .iter()
        .map(|&sym| 1u64 << (max_bits - lengths[sym]))
        .sum();

    // Sort ascending by frequency so we lengthen the least frequent symbols first.
    active.sort_by_key(|&sym| freqs[sym]);

    while kraft > target {
        // Find the symbol with the largest length `< max_bits` (smallest step).
        let mut best: Option<usize> = None;
        for &sym in &active {
            let l = lengths[sym];
            if l < max_bits && best.is_none_or(|b| l > lengths[b]) {
                best = Some(sym);
            }
        }
        let sym = best.expect("kraft overflow requires at least one symbol below max_bits");
        lengths[sym] += 1;
        kraft -= 1u64 << (max_bits - lengths[sym]);
    }

    // Reclaim any undershoot by shortening the most frequent eligible symbols.
    while kraft < target {
        let deficit = target - kraft;
        let mut best: Option<usize> = None;
        for &sym in active.iter().rev() {
            let l = lengths[sym];
            if l > 1 {
                let gain = 1u64 << (max_bits - l);
                if gain <= deficit {
                    best = Some(sym);
                    break;
                }
            }
        }
        let sym = best.expect("kraft undershoot is always divisible by the smallest step");
        let gain = 1u64 << (max_bits - lengths[sym]);
        lengths[sym] -= 1;
        kraft += gain;
    }
}

/// Assigns bit-reversed canonical Huffman codes from `lengths` (RFC 1951 3.2.2).
fn assign_canonical_codes(lengths: &[u8], max_bits: usize, codes: &mut [u16]) {
    let mut bl_count = [0u16; 16];
    for &l in lengths {
        if l > 0 {
            bl_count[l as usize] += 1;
        }
    }
    let mut next_code = [0u16; 16];
    let mut code = 0u16;
    for bits in 1..=max_bits {
        code = (code + bl_count[bits - 1]) << 1;
        next_code[bits] = code;
    }
    for (sym, &l) in lengths.iter().enumerate() {
        if l > 0 {
            let c = next_code[l as usize];
            next_code[l as usize] = c + 1;
            codes[sym] = reverse_bits(c, l);
        } else {
            codes[sym] = 0;
        }
    }
}

/// Encodes combined litlen + dist code lengths using the RFC 1951 RLE alphabet
/// (`0..=15`, `16`, `17`, `18`).
fn rle_code_lengths(lens: &[u8]) -> Vec<(u8, u8, u8)> {
    let mut out = Vec::with_capacity(lens.len());
    let mut i = 0;
    while i < lens.len() {
        let val = lens[i];
        let mut run = 1;
        while i + run < lens.len() && lens[i + run] == val {
            run += 1;
        }
        if val == 0 {
            let mut rem = run;
            while rem > 0 {
                if rem >= 11 {
                    let take = rem.min(138);
                    out.push((18, 7, (take - 11) as u8));
                    rem -= take;
                } else if rem >= 3 {
                    out.push((17, 3, (rem - 3) as u8));
                    rem = 0;
                } else {
                    for _ in 0..rem {
                        out.push((0, 0, 0));
                    }
                    rem = 0;
                }
            }
        } else {
            out.push((val, 0, 0));
            let mut rem = run - 1;
            while rem > 0 {
                if rem >= 3 {
                    let take = rem.min(6);
                    out.push((16, 2, (take - 3) as u8));
                    rem -= take;
                } else {
                    for _ in 0..rem {
                        out.push((val, 0, 0));
                    }
                    rem = 0;
                }
            }
        }
        i += run;
    }
    out
}

/// Streaming zlib/DEFLATE encoder specialized for `NoFilter` scanlines with
/// vertical repetition.
pub(crate) struct ScanlineZlibEncoder {
    out: Vec<u8>,
    bit_buf: u64,
    bit_count: u8,
    adler: Adler32,
    prev_row: Vec<u8>,
    tokens: Vec<Token>,
    litlen_freq: [u32; 286],
    dist_freq: [u32; 30],
}

impl ScanlineZlibEncoder {
    pub(crate) fn new(capacity_hint: usize) -> Self {
        let mut out = Vec::with_capacity(capacity_hint);
        // Zlib header: CMF = 0x78 (DEFLATE, 32 KiB window), FLG = 0x01 (check bits).
        out.push(0x78);
        out.push(0x01);
        Self {
            out,
            bit_buf: 0,
            bit_count: 0,
            adler: Adler32::new(),
            prev_row: Vec::new(),
            tokens: Vec::with_capacity(1024),
            litlen_freq: [0; 286],
            dist_freq: [0; 30],
        }
    }

    /// Encodes a single `NoFilter` scanline (`row` must start with the `0x00`
    /// PNG filter byte) repeated `repeat` consecutive times.
    pub(crate) fn write_repeated_scanline(&mut self, row: &[u8], repeat: u32) {
        if row.is_empty() || repeat == 0 {
            return;
        }
        self.adler.update_repeated(row, repeat);

        let stride = row.len();
        let can_match_prev = stride <= MAX_DEFLATE_DIST && self.prev_row.len() == stride;

        if can_match_prev && self.prev_row.as_slice() == row {
            let total = (repeat as usize).saturating_mul(stride);
            if total >= MIN_MATCH_LEN {
                self.emit_repeated_match(total, stride as u16);
                return;
            }
        }

        // Encode the first copy of `row` using horizontal RLE (`dist = 1`) and
        // vertical matches against `prev_row` (`dist = stride`).
        self.encode_single_scanline(row, can_match_prev);

        // Encode the remaining `repeat - 1` identical copies.
        if repeat > 1 {
            let remaining = (repeat as usize - 1).saturating_mul(stride);
            if stride <= MAX_DEFLATE_DIST && remaining >= MIN_MATCH_LEN {
                self.emit_repeated_match(remaining, stride as u16);
            } else {
                for _ in 1..repeat {
                    self.encode_single_scanline(row, false);
                }
            }
        }

        self.prev_row.clear();
        self.prev_row.extend_from_slice(row);
    }

    fn encode_single_scanline(&mut self, row: &[u8], can_match_prev: bool) {
        let stride = row.len();
        let mut i = 0;
        while i < stride {
            let mut best_len = 0usize;
            let mut best_dist = 0u16;

            // Candidate 1: horizontal run of identical bytes (`dist = 1`).
            if i > 0 && row[i] == row[i - 1] {
                let target = row[i];
                let max_len = (stride - i).min(MAX_MATCH_LEN);
                let mut run = 1;
                while run < max_len && row[i + run] == target {
                    run += 1;
                }
                if run >= MIN_MATCH_LEN {
                    best_len = run;
                    best_dist = 1;
                }
            }

            // Candidate 2: match against the previous scanline (`dist = stride`).
            if can_match_prev {
                let max_len = (stride - i).min(MAX_MATCH_LEN);
                let mut mlen = 0;
                while mlen < max_len && row[i + mlen] == self.prev_row[i + mlen] {
                    mlen += 1;
                }
                if mlen >= MIN_MATCH_LEN && mlen > best_len {
                    best_len = mlen;
                    best_dist = stride as u16;
                }
            }

            if best_len >= MIN_MATCH_LEN {
                self.push_match(best_len as u16, best_dist);
                i += best_len;
            } else {
                self.push_literal(row[i]);
                i += 1;
            }
        }
    }

    /// Emits `total` bytes (`>= 3`) as one or more matches of length `3..=258`
    /// at distance `dist`.
    fn emit_repeated_match(&mut self, mut total: usize, dist: u16) {
        debug_assert!(total >= MIN_MATCH_LEN);
        while total > MAX_MATCH_LEN {
            // Avoid leaving a tail of length 1 or 2 (which cannot be a match).
            let take = if total - MAX_MATCH_LEN < MIN_MATCH_LEN {
                total - MIN_MATCH_LEN
            } else {
                MAX_MATCH_LEN
            };
            self.push_match(take as u16, dist);
            total -= take;
        }
        self.push_match(total as u16, dist);
    }

    #[inline]
    fn push_literal(&mut self, byte: u8) {
        self.tokens.push(Token::Literal(byte));
        self.litlen_freq[byte as usize] += 1;
        if self.tokens.len() >= BLOCK_TOKEN_LIMIT {
            self.flush_block(false);
        }
    }

    #[inline]
    fn push_match(&mut self, len: u16, dist: u16) {
        self.tokens.push(Token::Match { len, dist });
        let (len_code_off, _, _) = LENGTH_TABLE[(len - 3) as usize];
        let (dist_sym, _, _) = encode_distance(dist);
        self.litlen_freq[257 + len_code_off as usize] += 1;
        self.dist_freq[dist_sym as usize] += 1;
        if self.tokens.len() >= BLOCK_TOKEN_LIMIT {
            self.flush_block(false);
        }
    }

    fn flush_block(&mut self, is_final: bool) {
        // Count the end-of-block symbol (256).
        self.litlen_freq[256] += 1;

        // Compute exact fixed Huffman block bit cost.
        let mut fixed_bits = 3u64;
        for (sym, &freq) in self.litlen_freq.iter().enumerate() {
            if freq > 0 {
                let extra = if sym >= 257 {
                    // Find extra bits for this length code via a tiny match.
                    length_code_extra_bits(sym - 257)
                } else {
                    0
                };
                fixed_bits += u64::from(freq) * u64::from(FIXED_LITLEN[sym].1 + extra);
            }
        }
        for (sym, &freq) in self.dist_freq.iter().enumerate() {
            if freq > 0 {
                fixed_bits += u64::from(freq) * u64::from(5 + dist_code_extra_bits(sym));
            }
        }

        // Build dynamic Huffman tables and compute exact bit cost.
        let mut dyn_litlen_lens = [0u8; 286];
        let mut dyn_dist_lens = [0u8; 30];
        build_huffman_lengths(&self.litlen_freq, 15, &mut dyn_litlen_lens);
        build_huffman_lengths(&self.dist_freq, 15, &mut dyn_dist_lens);

        // RFC 1951 requires at least 1 distance code entry.
        let hlit = dyn_litlen_lens
            .iter()
            .rposition(|&l| l > 0)
            .map_or(257, |idx| (idx + 1).max(257));
        let hdist = dyn_dist_lens
            .iter()
            .rposition(|&l| l > 0)
            .map_or(1, |idx| idx + 1);
        if dyn_dist_lens.iter().all(|&l| l == 0) {
            dyn_dist_lens[0] = 1;
        }

        let mut combined_lens = [0u8; 286 + 30];
        combined_lens[..hlit].copy_from_slice(&dyn_litlen_lens[..hlit]);
        combined_lens[hlit..hlit + hdist].copy_from_slice(&dyn_dist_lens[..hdist]);
        let clen_rle = rle_code_lengths(&combined_lens[..hlit + hdist]);

        let mut clen_freq = [0u32; 19];
        for &(sym, _, _) in &clen_rle {
            clen_freq[sym as usize] += 1;
        }
        let mut clen_lens = [0u8; 19];
        build_huffman_lengths(&clen_freq, 7, &mut clen_lens);
        let hclen = CLEN_ORDER
            .iter()
            .rposition(|&sym| clen_lens[sym] > 0)
            .map_or(4, |idx| (idx + 1).max(4));

        let mut dyn_bits = 3u64 + 5 + 5 + 4 + 3 * hclen as u64;
        for &(sym, extra_bits, _) in &clen_rle {
            dyn_bits += u64::from(clen_lens[sym as usize] + extra_bits);
        }
        for (sym, &freq) in self.litlen_freq.iter().enumerate() {
            if freq > 0 {
                let extra = if sym >= 257 {
                    length_code_extra_bits(sym - 257)
                } else {
                    0
                };
                dyn_bits += u64::from(freq) * u64::from(dyn_litlen_lens[sym] + extra);
            }
        }
        for (sym, &freq) in self.dist_freq.iter().enumerate() {
            if freq > 0 {
                dyn_bits +=
                    u64::from(freq) * u64::from(dyn_dist_lens[sym] + dist_code_extra_bits(sym));
            }
        }

        let active_litlen = self.litlen_freq.iter().filter(|&&f| f > 0).count();
        let active_clen = clen_freq.iter().filter(|&&f| f > 0).count();
        let use_dynamic = active_litlen >= 2 && active_clen >= 2 && dyn_bits < fixed_bits;

        let mut bw = BitWriter {
            out: &mut self.out,
            buf: self.bit_buf,
            nbits: self.bit_count,
        };

        if use_dynamic {
            let mut litlen_codes = [0u16; 286];
            let mut dist_codes = [0u16; 30];
            let mut clen_codes = [0u16; 19];
            assign_canonical_codes(&dyn_litlen_lens[..hlit], 15, &mut litlen_codes[..hlit]);
            assign_canonical_codes(&dyn_dist_lens[..hdist], 15, &mut dist_codes[..hdist]);
            assign_canonical_codes(&clen_lens, 7, &mut clen_codes);

            // Header: BFINAL (1 bit) + BTYPE = 10 (2 bits)
            bw.write_bits(u64::from(is_final) | (0b10 << 1), 3);
            bw.write_bits((hlit - 257) as u64, 5);
            bw.write_bits((hdist - 1) as u64, 5);
            bw.write_bits((hclen - 4) as u64, 4);

            for &sym in &CLEN_ORDER[..hclen] {
                bw.write_bits(u64::from(clen_lens[sym]), 3);
            }
            for &(sym, extra_bits, extra_val) in &clen_rle {
                bw.write_bits(u64::from(clen_codes[sym as usize]), clen_lens[sym as usize]);
                if extra_bits > 0 {
                    bw.write_bits(u64::from(extra_val), extra_bits);
                }
            }

            for &token in &self.tokens {
                match token {
                    Token::Literal(byte) => {
                        let s = byte as usize;
                        bw.write_bits(u64::from(litlen_codes[s]), dyn_litlen_lens[s]);
                    }
                    Token::Match { len, dist } => {
                        let (len_off, len_extra, len_val) = LENGTH_TABLE[(len - 3) as usize];
                        let ls = 257 + len_off as usize;
                        bw.write_bits(u64::from(litlen_codes[ls]), dyn_litlen_lens[ls]);
                        if len_extra > 0 {
                            bw.write_bits(u64::from(len_val), len_extra);
                        }
                        let (dist_sym, dist_extra, dist_val) = encode_distance(dist);
                        let ds = dist_sym as usize;
                        bw.write_bits(u64::from(dist_codes[ds]), dyn_dist_lens[ds]);
                        if dist_extra > 0 {
                            bw.write_bits(u64::from(dist_val), dist_extra);
                        }
                    }
                }
            }
            bw.write_bits(u64::from(litlen_codes[256]), dyn_litlen_lens[256]);
        } else {
            // Header: BFINAL (1 bit) + BTYPE = 01 (2 bits)
            bw.write_bits(u64::from(is_final) | (0b01 << 1), 3);
            for &token in &self.tokens {
                match token {
                    Token::Literal(byte) => {
                        let (code, bits) = FIXED_LITLEN[byte as usize];
                        bw.write_bits(u64::from(code), bits);
                    }
                    Token::Match { len, dist } => {
                        let (len_off, len_extra, len_val) = LENGTH_TABLE[(len - 3) as usize];
                        let (code, bits) = FIXED_LITLEN[257 + len_off as usize];
                        bw.write_bits(u64::from(code), bits);
                        if len_extra > 0 {
                            bw.write_bits(u64::from(len_val), len_extra);
                        }
                        let (dist_sym, dist_extra, dist_val) = encode_distance(dist);
                        bw.write_bits(u64::from(FIXED_DIST[dist_sym as usize]), 5);
                        if dist_extra > 0 {
                            bw.write_bits(u64::from(dist_val), dist_extra);
                        }
                    }
                }
            }
            let (eob_code, eob_bits) = FIXED_LITLEN[256];
            bw.write_bits(u64::from(eob_code), eob_bits);
        }

        self.bit_buf = bw.buf;
        self.bit_count = bw.nbits;

        self.tokens.clear();
        self.litlen_freq.fill(0);
        self.dist_freq.fill(0);
    }

    pub(crate) fn finish(mut self) -> Vec<u8> {
        self.flush_block(true);
        let mut bw = BitWriter {
            out: &mut self.out,
            buf: self.bit_buf,
            nbits: self.bit_count,
        };
        bw.flush_to_byte();
        let checksum = self.adler.finish();
        self.out.extend_from_slice(&checksum.to_be_bytes());
        self.out
    }
}

#[inline]
const fn length_code_extra_bits(len_off: usize) -> u8 {
    if len_off < 8 || len_off == 28 {
        0
    } else {
        ((len_off - 4) / 4) as u8
    }
}

#[inline]
const fn dist_code_extra_bits(dist_sym: usize) -> u8 {
    if dist_sym < 4 {
        0
    } else {
        ((dist_sym - 2) / 2) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adler32_repeated_matches_byte_by_byte() {
        let mut a = Adler32::new();
        let rows: &[(&[u8], u32)] = &[
            (&[0x00, 0xff, 0xff, 0xff], 16),
            (&[0x00, 0x0f, 0xf0, 0x00, 0xaa, 0x55], 4),
            (&[0x00, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc], 11),
            (&[0x00, 0xff, 0xff, 0xff], 100),
        ];
        let mut s1 = 1u32;
        let mut s2 = 0u32;
        for &(row, rep) in rows {
            a.update_repeated(row, rep);
            for _ in 0..rep {
                for &b in row {
                    s1 = (s1 + u32::from(b)) % ADLER_MOD;
                    s2 = (s2 + s1) % ADLER_MOD;
                }
            }
        }
        assert_eq!(a.finish(), (s2 << 16) | s1);
    }

    #[test]
    fn length_limited_huffman_respects_max_bits_and_kraft_sum() {
        // Fibonacci-like skewed frequencies force a deep Huffman tree (> 15 bits)
        // when unconstrained.
        let mut freqs = [0u32; 30];
        let mut f = 1u32;
        for slot in &mut freqs {
            *slot = f;
            f = f.saturating_mul(2).min(1 << 28);
        }
        let mut lengths = [0u8; 30];
        build_huffman_lengths(&freqs, 7, &mut lengths);
        let kraft: u64 = lengths
            .iter()
            .filter(|&&l| l > 0)
            .map(|&l| {
                assert!(l <= 7, "code length {l} exceeds limit 7");
                1u64 << (7 - l)
            })
            .sum();
        assert_eq!(kraft, 1 << 7);
    }

    #[test]
    fn roundtrips_multi_block_and_wide_stride_streams() {
        // Multi-block stream exceeding BLOCK_TOKEN_LIMIT with varied byte values.
        let mut raw = Vec::new();
        let mut enc = ScanlineZlibEncoder::new(1024);
        let row_len = 64usize;
        let mut row = vec![0u8; row_len];
        for r in 0..400u32 {
            row[0] = 0;
            for (i, slot) in row[1..].iter_mut().enumerate() {
                *slot = ((r.wrapping_mul(31) as usize + i * 17) & 0xff) as u8;
            }
            let repeat = if r % 5 == 0 { 4 } else { 1 };
            enc.write_repeated_scanline(&row, repeat);
            for _ in 0..repeat {
                raw.extend_from_slice(&row);
            }
        }
        let compressed = enc.finish();
        let decoder = png::Decoder::new(std::io::Cursor::new(wrap_1bit_png(
            ((row_len - 1) * 8) as u32,
            (raw.len() / row_len) as u32,
            &compressed,
        )));
        let mut reader = decoder.read_info().unwrap();
        let mut decoded = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut decoded).unwrap();
        let expected_pixels: Vec<u8> = raw
            .chunks_exact(row_len)
            .flat_map(|scanline| &scanline[1..])
            .copied()
            .collect();
        assert_eq!(&decoded[..info.buffer_size()], expected_pixels.as_slice());

        // Wide stride exceeding MAX_DEFLATE_DIST (32,768 bytes) falls back cleanly.
        let wide_stride = MAX_DEFLATE_DIST + 17;
        let mut wide_row = vec![0xaa; wide_stride];
        wide_row[0] = 0;
        let mut enc = ScanlineZlibEncoder::new(1024);
        enc.write_repeated_scanline(&wide_row, 2);
        let compressed = enc.finish();
        let png_bytes = wrap_1bit_png(((wide_stride - 1) * 8) as u32, 2, &compressed);
        let decoder = png::Decoder::new(std::io::Cursor::new(png_bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut decoded = vec![0u8; reader.output_buffer_size()];
        let info = reader.next_frame(&mut decoded).unwrap();
        assert_eq!(info.buffer_size(), (wide_stride - 1) * 2);
        assert!(decoded[..info.buffer_size()].iter().all(|&b| b == 0xaa));
    }

    fn wrap_1bit_png(width: u32, height: u32, zlib: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::One);
        let mut writer = encoder.write_header().unwrap();
        writer.write_chunk(png::chunk::IDAT, zlib).unwrap();
        writer.finish().unwrap();
        out
    }
}
