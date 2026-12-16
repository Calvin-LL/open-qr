use cvlite::{cv_floor, cv_round, saturate_cast_u8_i32};

const INTER_RESIZE_COEF_BITS: i32 = 11;
const INTER_RESIZE_COEF_SCALE: f32 = (1 << INTER_RESIZE_COEF_BITS) as f32;

/// Cached bicubic resizer matching `cvlite::resize(..., Interpolation::Cubic)` bit-for-bit,
/// reusing coefficient tables, horizontal line buffers, and output storage across frames.
#[derive(Default)]
pub struct CubicResizer {
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
    xmin: usize,
    xmax: usize,
    xofs: Vec<i32>,
    ialpha: Vec<i16>,
    yofs: Vec<i32>,
    ibeta: Vec<i16>,
    rows: [Vec<i32>; 4],
    dst: Vec<u8>,
}

impl CubicResizer {
    pub fn resize(
        &mut self,
        src: &[u8],
        src_w: usize,
        src_h: usize,
        dst_w: usize,
        dst_h: usize,
    ) -> &[u8] {
        assert!(src_w > 0 && src_h > 0 && dst_w > 0 && dst_h > 0);
        assert_eq!(src.len(), src_w * src_h);

        if self.src_w != src_w || self.src_h != src_h || self.dst_w != dst_w || self.dst_h != dst_h
        {
            self.prepare(src_w, src_h, dst_w, dst_h);
        }

        let mut prev_sy = [-1i32; 4];
        let mut want = [0i32; 4];

        for dy in 0..dst_h {
            let sy0 = self.yofs[dy];
            for k in 0..4 {
                want[k] = clip(sy0 - 1 + k as i32, 0, src_h as i32);
            }
            for k in 0..4 {
                if prev_sy[k] == want[k] {
                    continue;
                }
                if let Some(idx) = (k + 1..4).find(|&i| prev_sy[i] == want[k]) {
                    self.rows.swap(k, idx);
                    prev_sy.swap(k, idx);
                } else {
                    let sy = want[k] as usize;
                    let s = &src[sy * src_w..(sy + 1) * src_w];
                    hresize_cubic(
                        s,
                        &mut self.rows[k],
                        &self.xofs,
                        &self.ialpha,
                        self.xmin,
                        self.xmax,
                        src_w,
                    );
                    prev_sy[k] = want[k];
                }
            }

            let beta = &self.ibeta[dy * 4..dy * 4 + 4];
            let out = &mut self.dst[dy * dst_w..(dy + 1) * dst_w];
            vresize_cubic(&self.rows, beta, out);
        }

        &self.dst
    }

    fn prepare(&mut self, src_w: usize, src_h: usize, dst_w: usize, dst_h: usize) {
        self.src_w = src_w;
        self.src_h = src_h;
        self.dst_w = dst_w;
        self.dst_h = dst_h;

        let scale_x = 1.0 / (dst_w as f64 / src_w as f64);
        let scale_y = 1.0 / (dst_h as f64 / src_h as f64);

        self.xofs.resize(dst_w, 0);
        self.ialpha.resize(dst_w * 4, 0);
        let mut xmin = 0usize;
        let mut xmax = dst_w;

        for dx in 0..dst_w {
            let f = ((dx as f64 + 0.5) * scale_x - 0.5) as f32;
            let sx = cv_floor(f as f64);
            let fx = f - sx as f32;
            if sx < 1 {
                xmin = dx + 1;
            }
            if sx + 2 >= src_w as i32 {
                xmax = xmax.min(dx);
            }
            self.xofs[dx] = sx;
            let cbuf = interpolate_cubic(fx);
            for k in 0..4 {
                self.ialpha[dx * 4 + k] = saturate_cast_i16(cbuf[k] * INTER_RESIZE_COEF_SCALE);
            }
        }
        self.xmin = xmin;
        self.xmax = xmax;

        self.yofs.resize(dst_h, 0);
        self.ibeta.resize(dst_h * 4, 0);
        for dy in 0..dst_h {
            let f = ((dy as f64 + 0.5) * scale_y - 0.5) as f32;
            let sy = cv_floor(f as f64);
            let fy = f - sy as f32;
            self.yofs[dy] = sy;
            let cbuf = interpolate_cubic(fy);
            for k in 0..4 {
                self.ibeta[dy * 4 + k] = saturate_cast_i16(cbuf[k] * INTER_RESIZE_COEF_SCALE);
            }
        }

        for row in &mut self.rows {
            row.resize(dst_w, 0);
        }
        self.dst.resize(dst_w * dst_h, 0);
    }
}

#[inline]
fn interpolate_cubic(x: f32) -> [f32; 4] {
    const A: f32 = -0.75;
    let mut c = [0f32; 4];
    c[0] = ((A * (x + 1.0) - 5.0 * A) * (x + 1.0) + 8.0 * A) * (x + 1.0) - 4.0 * A;
    c[1] = ((A + 2.0) * x - (A + 3.0)) * x * x + 1.0;
    c[2] = ((A + 2.0) * (1.0 - x) - (A + 3.0)) * (1.0 - x) * (1.0 - x) + 1.0;
    c[3] = 1.0 - c[0] - c[1] - c[2];
    c
}

#[inline]
fn saturate_cast_i16(v: f32) -> i16 {
    cv_round(v as f64).clamp(-32768, 32767) as i16
}

#[inline]
fn clip(x: i32, a: i32, b: i32) -> i32 {
    if x >= a {
        if x < b { x } else { b - 1 }
    } else {
        a
    }
}

fn hresize_cubic(
    s: &[u8],
    out: &mut [i32],
    xofs: &[i32],
    ialpha: &[i16],
    xmin: usize,
    xmax: usize,
    src_w: usize,
) {
    let dst_w = out.len();
    let lo = xmin.min(dst_w);
    let hi = xmax.min(dst_w);

    for dx in 0..lo.min(hi) {
        out[dx] = hresize_cubic_px(s, xofs, ialpha, src_w, dx, true);
    }

    #[allow(unused_mut)]
    let mut dx = lo;
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    if hi > lo {
        dx = hresize_cubic_simd128(s, out, xofs, ialpha, lo, hi);
    }
    #[cfg(target_arch = "aarch64")]
    if hi > lo {
        dx = unsafe { hresize_cubic_neon(s, out, xofs, ialpha, lo, hi) };
    }
    for dx in dx..hi {
        out[dx] = hresize_cubic_px(s, xofs, ialpha, src_w, dx, false);
    }

    for dx in hi.max(lo)..dst_w {
        out[dx] = hresize_cubic_px(s, xofs, ialpha, src_w, dx, true);
    }
}

#[inline]
fn hresize_cubic_px(
    s: &[u8],
    xofs: &[i32],
    ialpha: &[i16],
    src_w: usize,
    dx: usize,
    edge: bool,
) -> i32 {
    let a = &ialpha[dx * 4..dx * 4 + 4];
    let base = xofs[dx];
    if edge {
        let max_i = src_w as i32 - 1;
        let s0 = s[(base - 1).clamp(0, max_i) as usize] as i32;
        let s1 = s[base.clamp(0, max_i) as usize] as i32;
        let s2 = s[(base + 1).clamp(0, max_i) as usize] as i32;
        let s3 = s[(base + 2).clamp(0, max_i) as usize] as i32;
        s0 * a[0] as i32 + s1 * a[1] as i32 + s2 * a[2] as i32 + s3 * a[3] as i32
    } else {
        let b = (base - 1) as usize;
        s[b] as i32 * a[0] as i32
            + s[b + 1] as i32 * a[1] as i32
            + s[b + 2] as i32 * a[2] as i32
            + s[b + 3] as i32 * a[3] as i32
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn hresize_cubic_simd128(
    s: &[u8],
    out: &mut [i32],
    xofs: &[i32],
    ialpha: &[i16],
    lo: usize,
    hi: usize,
) -> usize {
    use core::arch::wasm32::*;
    let s_ptr = s.as_ptr();
    let a_ptr = ialpha.as_ptr();
    let o_ptr = out.as_mut_ptr();
    let mut dx = lo;

    while dx + 4 <= hi {
        unsafe {
            let p0 = (s_ptr.add((xofs[dx] - 1) as usize) as *const u32).read_unaligned();
            let p1 = (s_ptr.add((xofs[dx + 1] - 1) as usize) as *const u32).read_unaligned();
            let p2 = (s_ptr.add((xofs[dx + 2] - 1) as usize) as *const u32).read_unaligned();
            let p3 = (s_ptr.add((xofs[dx + 3] - 1) as usize) as *const u32).read_unaligned();
            let bytes = u32x4(p0, p1, p2, p3);

            let px_lo = u16x8_extend_low_u8x16(bytes);
            let px_hi = u16x8_extend_high_u8x16(bytes);
            let a_lo = v128_load(a_ptr.add(dx * 4) as *const v128);
            let a_hi = v128_load(a_ptr.add(dx * 4 + 8) as *const v128);

            // Each dot computes 2 adjacent tap pairs per pixel: [p0a0+p1a1, p2a2+p3a3, ...].
            let d_lo = i32x4_dot_i16x8(px_lo, a_lo);
            let d_hi = i32x4_dot_i16x8(px_hi, a_hi);
            let even = i32x4_shuffle::<0, 2, 4, 6>(d_lo, d_hi);
            let odd = i32x4_shuffle::<1, 3, 5, 7>(d_lo, d_hi);
            v128_store(o_ptr.add(dx) as *mut v128, i32x4_add(even, odd));
        }
        dx += 4;
    }
    dx
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn hresize_cubic_neon(
    s: &[u8],
    out: &mut [i32],
    xofs: &[i32],
    ialpha: &[i16],
    lo: usize,
    hi: usize,
) -> usize {
    use core::arch::aarch64::*;
    let s_ptr = s.as_ptr();
    let a_ptr = ialpha.as_ptr();
    let o_ptr = out.as_mut_ptr();
    let mut dx = lo;

    while dx + 4 <= hi {
        unsafe {
            let mut g = vdupq_n_u32(0);
            g = vsetq_lane_u32::<0>(
                (s_ptr.add((xofs[dx] - 1) as usize) as *const u32).read_unaligned(),
                g,
            );
            g = vsetq_lane_u32::<1>(
                (s_ptr.add((xofs[dx + 1] - 1) as usize) as *const u32).read_unaligned(),
                g,
            );
            g = vsetq_lane_u32::<2>(
                (s_ptr.add((xofs[dx + 2] - 1) as usize) as *const u32).read_unaligned(),
                g,
            );
            g = vsetq_lane_u32::<3>(
                (s_ptr.add((xofs[dx + 3] - 1) as usize) as *const u32).read_unaligned(),
                g,
            );
            let bytes = vreinterpretq_u8_u32(g);
            let px_lo = vreinterpretq_s16_u16(vmovl_u8(vget_low_u8(bytes)));
            let px_hi = vreinterpretq_s16_u16(vmovl_u8(vget_high_u8(bytes)));

            let a_lo = vld1q_s16(a_ptr.add(dx * 4));
            let a_hi = vld1q_s16(a_ptr.add(dx * 4 + 8));

            let v0 = vmull_s16(vget_low_s16(px_lo), vget_low_s16(a_lo));
            let v1 = vmull_high_s16(px_lo, a_lo);
            let v2 = vmull_s16(vget_low_s16(px_hi), vget_low_s16(a_hi));
            let v3 = vmull_high_s16(px_hi, a_hi);
            let sum = vpaddq_s32(vpaddq_s32(v0, v1), vpaddq_s32(v2, v3));
            vst1q_s32(o_ptr.add(dx), sum);
        }
        dx += 4;
    }
    dx
}

fn vresize_cubic(rows: &[Vec<i32>; 4], beta: &[i16], out: &mut [u8]) {
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    let dx = vresize_cubic_simd128(rows, beta, out);
    #[cfg(target_arch = "aarch64")]
    let dx = unsafe { vresize_cubic_neon(rows, beta, out) };
    #[cfg(not(any(
        all(target_arch = "wasm32", target_feature = "simd128"),
        target_arch = "aarch64"
    )))]
    let dx = 0usize;
    let b0 = beta[0] as i32;
    let b1 = beta[1] as i32;
    let b2 = beta[2] as i32;
    let b3 = beta[3] as i32;
    let r0 = &rows[0];
    let r1 = &rows[1];
    let r2 = &rows[2];
    let r3 = &rows[3];
    for i in dx..out.len() {
        let v = r0[i]
            .wrapping_mul(b0)
            .wrapping_add(r1[i].wrapping_mul(b1))
            .wrapping_add(r2[i].wrapping_mul(b2))
            .wrapping_add(r3[i].wrapping_mul(b3));
        let shifted =
            (v.wrapping_add(1 << (INTER_RESIZE_COEF_BITS * 2 - 1))) >> (INTER_RESIZE_COEF_BITS * 2);
        out[i] = saturate_cast_u8_i32(shifted);
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn vresize_cubic_simd128(rows: &[Vec<i32>; 4], beta: &[i16], out: &mut [u8]) -> usize {
    use core::arch::wasm32::*;
    let n = out.len();
    let b0 = i32x4_splat(beta[0] as i32);
    let b1 = i32x4_splat(beta[1] as i32);
    let b2 = i32x4_splat(beta[2] as i32);
    let b3 = i32x4_splat(beta[3] as i32);
    let delta = i32x4_splat(1 << (INTER_RESIZE_COEF_BITS * 2 - 1));
    let p0 = rows[0].as_ptr();
    let p1 = rows[1].as_ptr();
    let p2 = rows[2].as_ptr();
    let p3 = rows[3].as_ptr();
    let o_ptr = out.as_mut_ptr();
    let mut dx = 0usize;

    while dx + 8 <= n {
        unsafe {
            let a0 = i32x4_add(
                i32x4_add(
                    i32x4_mul(v128_load(p0.add(dx) as *const v128), b0),
                    i32x4_mul(v128_load(p1.add(dx) as *const v128), b1),
                ),
                i32x4_add(
                    i32x4_mul(v128_load(p2.add(dx) as *const v128), b2),
                    i32x4_mul(v128_load(p3.add(dx) as *const v128), b3),
                ),
            );
            let a1 = i32x4_add(
                i32x4_add(
                    i32x4_mul(v128_load(p0.add(dx + 4) as *const v128), b0),
                    i32x4_mul(v128_load(p1.add(dx + 4) as *const v128), b1),
                ),
                i32x4_add(
                    i32x4_mul(v128_load(p2.add(dx + 4) as *const v128), b2),
                    i32x4_mul(v128_load(p3.add(dx + 4) as *const v128), b3),
                ),
            );
            let s0 = i32x4_shr(i32x4_add(a0, delta), (INTER_RESIZE_COEF_BITS * 2) as u32);
            let s1 = i32x4_shr(i32x4_add(a1, delta), (INTER_RESIZE_COEF_BITS * 2) as u32);
            let narrowed = i16x8_narrow_i32x4(s0, s1);
            let packed = u8x16_narrow_i16x8(narrowed, narrowed);
            v128_store64_lane::<0>(packed, o_ptr.add(dx) as *mut u64);
        }
        dx += 8;
    }
    dx
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn vresize_cubic_neon(rows: &[Vec<i32>; 4], beta: &[i16], out: &mut [u8]) -> usize {
    use core::arch::aarch64::*;
    let n = out.len();
    let b0 = beta[0] as i32;
    let b1 = beta[1] as i32;
    let b2 = beta[2] as i32;
    let b3 = beta[3] as i32;
    let delta = vdupq_n_s32(1 << (INTER_RESIZE_COEF_BITS * 2 - 1));
    let p0 = rows[0].as_ptr();
    let p1 = rows[1].as_ptr();
    let p2 = rows[2].as_ptr();
    let p3 = rows[3].as_ptr();
    let o_ptr = out.as_mut_ptr();
    let mut dx = 0usize;

    while dx + 8 <= n {
        unsafe {
            let a0 = vaddq_s32(
                vaddq_s32(
                    vmulq_n_s32(vld1q_s32(p0.add(dx)), b0),
                    vmulq_n_s32(vld1q_s32(p1.add(dx)), b1),
                ),
                vaddq_s32(
                    vmulq_n_s32(vld1q_s32(p2.add(dx)), b2),
                    vmulq_n_s32(vld1q_s32(p3.add(dx)), b3),
                ),
            );
            let a1 = vaddq_s32(
                vaddq_s32(
                    vmulq_n_s32(vld1q_s32(p0.add(dx + 4)), b0),
                    vmulq_n_s32(vld1q_s32(p1.add(dx + 4)), b1),
                ),
                vaddq_s32(
                    vmulq_n_s32(vld1q_s32(p2.add(dx + 4)), b2),
                    vmulq_n_s32(vld1q_s32(p3.add(dx + 4)), b3),
                ),
            );
            let s0 = vshrq_n_s32::<{ INTER_RESIZE_COEF_BITS * 2 }>(vaddq_s32(a0, delta));
            let s1 = vshrq_n_s32::<{ INTER_RESIZE_COEF_BITS * 2 }>(vaddq_s32(a1, delta));
            let narrowed = vcombine_s16(vqmovn_s32(s0), vqmovn_s32(s1));
            vst1_u8(o_ptr.add(dx), vqmovun_s16(narrowed));
        }
        dx += 8;
    }
    dx
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvlite::{Interpolation, resize};

    #[test]
    fn cubic_resizer_matches_cvlite_bit_for_bit() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut resizer = CubicResizer::default();
        for (sw, sh, dw, dh) in [
            (640usize, 480usize, 461usize, 346usize),
            (1280, 720, 533, 300),
            (1920, 1080, 533, 300),
            (97, 71, 43, 31),
            (25, 25, 21, 21),
        ] {
            let src: Vec<u8> = (0..sw * sh).map(|_| (next() & 0xff) as u8).collect();
            let expected = resize(&src, sw, sh, dw, dh, Interpolation::Cubic);
            let actual = resizer.resize(&src, sw, sh, dw, dh);
            assert_eq!(actual, expected.as_slice(), "{sw}x{sh}->{dw}x{dh}");
        }
    }
}
