#[derive(Clone, Copy)]
pub enum Activation {
    None,
    Relu,
    LeakyRelu(f32),
}

#[derive(Clone, Copy)]
pub struct F32x4(
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))] core::arch::wasm32::v128,
    #[cfg(target_arch = "aarch64")] core::arch::aarch64::float32x4_t,
    #[cfg(target_arch = "x86_64")] core::arch::x86_64::__m128,
    #[cfg(not(any(
        all(target_arch = "wasm32", target_feature = "simd128"),
        target_arch = "aarch64",
        target_arch = "x86_64"
    )))]
    [f32; 4],
);

impl F32x4 {
    #[inline(always)]
    pub fn splat(v: f32) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            Self(core::arch::wasm32::f32x4_splat(v))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vdupq_n_f32(v))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_set1_ps(v))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            Self([v; 4])
        }
    }

    #[inline(always)]
    pub unsafe fn load(ptr: *const f32) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        unsafe {
            Self(core::arch::wasm32::v128_load(
                ptr as *const core::arch::wasm32::v128,
            ))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vld1q_f32(ptr))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_loadu_ps(ptr))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        unsafe {
            Self([*ptr, *ptr.add(1), *ptr.add(2), *ptr.add(3)])
        }
    }

    #[inline(always)]
    pub unsafe fn load_splat(ptr: *const f32) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        unsafe {
            Self(core::arch::wasm32::v128_load32_splat(ptr as *const u32))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vld1q_dup_f32(ptr))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_set1_ps(*ptr))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        unsafe {
            Self([*ptr; 4])
        }
    }

    #[inline(always)]
    pub unsafe fn store(self, ptr: *mut f32) {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        unsafe {
            core::arch::wasm32::v128_store(ptr as *mut core::arch::wasm32::v128, self.0);
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            core::arch::aarch64::vst1q_f32(ptr, self.0);
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::x86_64::_mm_storeu_ps(ptr, self.0);
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        unsafe {
            *ptr = self.0[0];
            *ptr.add(1) = self.0[1];
            *ptr.add(2) = self.0[2];
            *ptr.add(3) = self.0[3];
        }
    }

    #[inline(always)]
    pub fn add(self, rhs: Self) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            Self(core::arch::wasm32::f32x4_add(self.0, rhs.0))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vaddq_f32(self.0, rhs.0))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_add_ps(self.0, rhs.0))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            Self([
                self.0[0] + rhs.0[0],
                self.0[1] + rhs.0[1],
                self.0[2] + rhs.0[2],
                self.0[3] + rhs.0[3],
            ])
        }
    }

    #[inline(always)]
    pub fn mul(self, rhs: Self) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            Self(core::arch::wasm32::f32x4_mul(self.0, rhs.0))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vmulq_f32(self.0, rhs.0))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_mul_ps(self.0, rhs.0))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            Self([
                self.0[0] * rhs.0[0],
                self.0[1] * rhs.0[1],
                self.0[2] * rhs.0[2],
                self.0[3] * rhs.0[3],
            ])
        }
    }

    #[inline(always)]
    pub fn fma(self, a: Self, b: Self) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            Self(core::arch::wasm32::f32x4_add(
                self.0,
                core::arch::wasm32::f32x4_mul(a.0, b.0),
            ))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vfmaq_f32(self.0, a.0, b.0))
        }
        #[cfg(all(target_arch = "x86_64", target_feature = "fma"))]
        unsafe {
            Self(core::arch::x86_64::_mm_fmadd_ps(a.0, b.0, self.0))
        }
        #[cfg(all(target_arch = "x86_64", not(target_feature = "fma")))]
        unsafe {
            Self(core::arch::x86_64::_mm_add_ps(
                self.0,
                core::arch::x86_64::_mm_mul_ps(a.0, b.0),
            ))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            Self([
                self.0[0] + a.0[0] * b.0[0],
                self.0[1] + a.0[1] * b.0[1],
                self.0[2] + a.0[2] * b.0[2],
                self.0[3] + a.0[3] * b.0[3],
            ])
        }
    }

    #[inline(always)]
    pub fn max(self, rhs: Self) -> Self {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            Self(core::arch::wasm32::f32x4_pmax(rhs.0, self.0))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            Self(core::arch::aarch64::vmaxq_f32(self.0, rhs.0))
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            Self(core::arch::x86_64::_mm_max_ps(self.0, rhs.0))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            Self([
                self.0[0].max(rhs.0[0]),
                self.0[1].max(rhs.0[1]),
                self.0[2].max(rhs.0[2]),
                self.0[3].max(rhs.0[3]),
            ])
        }
    }

    #[inline(always)]
    pub fn leaky_relu(self, alpha: Self) -> Self {
        self.max(self.mul(alpha))
    }

    #[inline(always)]
    pub fn apply(self, act: Activation) -> Self {
        match act {
            Activation::None => self,
            Activation::Relu => self.max(Self::splat(0.0)),
            Activation::LeakyRelu(alpha) => self.leaky_relu(Self::splat(alpha)),
        }
    }

    #[inline(always)]
    pub fn hsum(self) -> f32 {
        #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
        {
            use core::arch::wasm32::*;
            let shuf = i32x4_shuffle::<2, 3, 0, 1>(self.0, self.0);
            let sums = f32x4_add(self.0, shuf);
            let shuf2 = i32x4_shuffle::<1, 0, 3, 2>(sums, sums);
            f32x4_extract_lane::<0>(f32x4_add(sums, shuf2))
        }
        #[cfg(target_arch = "aarch64")]
        unsafe {
            core::arch::aarch64::vaddvq_f32(self.0)
        }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            use core::arch::x86_64::*;
            let shuf = _mm_movehl_ps(self.0, self.0);
            let sums = _mm_add_ps(self.0, shuf);
            let shuf2 = _mm_shuffle_ps::<0x55>(sums, sums);
            _mm_cvtss_f32(_mm_add_ss(sums, shuf2))
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", target_feature = "simd128"),
            target_arch = "aarch64",
            target_arch = "x86_64"
        )))]
        {
            (self.0[0] + self.0[1]) + (self.0[2] + self.0[3])
        }
    }
}

/// Packed weights for a 1x1 convolution in NHWC layout.
/// Stored as `[c_out / 16][c_in][16]`, followed by optional `[c_in][8]` and `[c_in][4]` tails.
pub struct PackedConv1x1 {
    pub c_in: usize,
    pub c_out: usize,
    pub weights: Vec<f32>,
    pub bias: Vec<f32>,
}

impl PackedConv1x1 {
    pub fn from_oihw(oihw: &[f32], bias: Vec<f32>, c_out: usize, c_in: usize) -> Self {
        Self::from_oihw_slice(oihw, c_in, 0, c_in, bias, c_out)
    }

    /// Slices a contiguous input-channel range `[ic_start..ic_start + c_in]` out of an OIHW tensor.
    pub fn from_oihw_slice(
        oihw: &[f32],
        total_c_in: usize,
        ic_start: usize,
        c_in: usize,
        bias: Vec<f32>,
        c_out: usize,
    ) -> Self {
        assert_eq!(oihw.len(), c_out * total_c_in);
        assert_eq!(bias.len(), c_out);
        assert!(c_out.is_multiple_of(4));
        let mut weights = vec![0.0; c_out * c_in];
        let mut dst = 0;
        let mut oc = 0;
        while oc + 16 <= c_out {
            for ic in 0..c_in {
                for j in 0..16 {
                    weights[dst + j] = oihw[(oc + j) * total_c_in + ic_start + ic];
                }
                dst += 16;
            }
            oc += 16;
        }
        if oc + 8 <= c_out {
            for ic in 0..c_in {
                for j in 0..8 {
                    weights[dst + j] = oihw[(oc + j) * total_c_in + ic_start + ic];
                }
                dst += 8;
            }
            oc += 8;
        }
        if oc + 4 <= c_out {
            for ic in 0..c_in {
                for j in 0..4 {
                    weights[dst + j] = oihw[(oc + j) * total_c_in + ic_start + ic];
                }
                dst += 4;
            }
        }
        Self {
            c_in,
            c_out,
            weights,
            bias,
        }
    }
}

/// Depthwise 3x3 weights packed as `[9][c]` for contiguous SIMD channel access.
pub struct PackedDw3x3 {
    pub channels: usize,
    pub weights: Vec<f32>,
    pub bias: Vec<f32>,
}

impl PackedDw3x3 {
    pub fn from_oihw(oihw: &[f32], bias: Vec<f32>, channels: usize) -> Self {
        assert_eq!(oihw.len(), channels * 9);
        assert_eq!(bias.len(), channels);
        assert!(channels.is_multiple_of(4));
        let mut weights = vec![0.0; 9 * channels];
        for c in 0..channels {
            for k in 0..9 {
                weights[k * channels + c] = oihw[c * 9 + k];
            }
        }
        Self {
            channels,
            weights,
            bias,
        }
    }
}

/// Runs a 1x1 convolution on `pixels` NHWC rows:
/// `out[p, :] = act(init[p, :] + input[p, :] * W)`
/// where `init` is `bias` (if `residual` is None and `!accumulate`), `bias + residual[p, :]`
/// (if `residual` is Some), or existing `out[p, :]` (if `accumulate`).
pub fn conv1x1(
    input: &[f32],
    pixels: usize,
    layer: &PackedConv1x1,
    residual: Option<&[f32]>,
    accumulate: bool,
    act: Activation,
    out: &mut [f32],
) {
    let k = layer.c_in;
    let n = layer.c_out;
    debug_assert_eq!(input.len(), pixels * k);
    debug_assert_eq!(out.len(), pixels * n);
    if let Some(res) = residual {
        debug_assert_eq!(res.len(), pixels * n);
    }

    const M_TILE: usize = 64;
    let in_ptr = input.as_ptr();
    let out_ptr = out.as_mut_ptr();
    let res_ptr = residual.map_or(core::ptr::null(), |r| r.as_ptr());
    let bias_ptr = layer.bias.as_ptr();
    let w_ptr = layer.weights.as_ptr();

    let mut m_start = 0;
    while m_start < pixels {
        let m_end = (m_start + M_TILE).min(pixels);
        let mut oc = 0;
        let mut w_off = 0;

        // Main 4x16 microkernel (covers all 16, 32, 64, 128 channel layers).
        while oc + 16 <= n {
            let wb = unsafe { w_ptr.add(w_off) };
            let (b0, b1, b2, b3) = unsafe {
                (
                    F32x4::load(bias_ptr.add(oc)),
                    F32x4::load(bias_ptr.add(oc + 4)),
                    F32x4::load(bias_ptr.add(oc + 8)),
                    F32x4::load(bias_ptr.add(oc + 12)),
                )
            };

            let mut m = m_start;
            while m + 4 <= m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let a1 = in_ptr.add((m + 1) * k);
                    let a2 = in_ptr.add((m + 2) * k);
                    let a3 = in_ptr.add((m + 3) * k);

                    let o0 = out_ptr.add(m * n + oc);
                    let o1 = out_ptr.add((m + 1) * n + oc);
                    let o2 = out_ptr.add((m + 2) * n + oc);
                    let o3 = out_ptr.add((m + 3) * n + oc);

                    let (mut c00, mut c01, mut c02, mut c03) = if accumulate {
                        (
                            F32x4::load(o0),
                            F32x4::load(o0.add(4)),
                            F32x4::load(o0.add(8)),
                            F32x4::load(o0.add(12)),
                        )
                    } else if !res_ptr.is_null() {
                        let r0 = res_ptr.add(m * n + oc);
                        (
                            b0.add(F32x4::load(r0)),
                            b1.add(F32x4::load(r0.add(4))),
                            b2.add(F32x4::load(r0.add(8))),
                            b3.add(F32x4::load(r0.add(12))),
                        )
                    } else {
                        (b0, b1, b2, b3)
                    };
                    let (mut c10, mut c11, mut c12, mut c13) = if accumulate {
                        (
                            F32x4::load(o1),
                            F32x4::load(o1.add(4)),
                            F32x4::load(o1.add(8)),
                            F32x4::load(o1.add(12)),
                        )
                    } else if !res_ptr.is_null() {
                        let r1 = res_ptr.add((m + 1) * n + oc);
                        (
                            b0.add(F32x4::load(r1)),
                            b1.add(F32x4::load(r1.add(4))),
                            b2.add(F32x4::load(r1.add(8))),
                            b3.add(F32x4::load(r1.add(12))),
                        )
                    } else {
                        (b0, b1, b2, b3)
                    };
                    let (mut c20, mut c21, mut c22, mut c23) = if accumulate {
                        (
                            F32x4::load(o2),
                            F32x4::load(o2.add(4)),
                            F32x4::load(o2.add(8)),
                            F32x4::load(o2.add(12)),
                        )
                    } else if !res_ptr.is_null() {
                        let r2 = res_ptr.add((m + 2) * n + oc);
                        (
                            b0.add(F32x4::load(r2)),
                            b1.add(F32x4::load(r2.add(4))),
                            b2.add(F32x4::load(r2.add(8))),
                            b3.add(F32x4::load(r2.add(12))),
                        )
                    } else {
                        (b0, b1, b2, b3)
                    };
                    let (mut c30, mut c31, mut c32, mut c33) = if accumulate {
                        (
                            F32x4::load(o3),
                            F32x4::load(o3.add(4)),
                            F32x4::load(o3.add(8)),
                            F32x4::load(o3.add(12)),
                        )
                    } else if !res_ptr.is_null() {
                        let r3 = res_ptr.add((m + 3) * n + oc);
                        (
                            b0.add(F32x4::load(r3)),
                            b1.add(F32x4::load(r3.add(4))),
                            b2.add(F32x4::load(r3.add(8))),
                            b3.add(F32x4::load(r3.add(12))),
                        )
                    } else {
                        (b0, b1, b2, b3)
                    };

                    let mut wp = wb;
                    let mut ic = 0;
                    while ic + 4 <= k {
                        macro_rules! step16 {
                            ($idx:expr) => {
                                let w0 = F32x4::load(wp);
                                let w1 = F32x4::load(wp.add(4));
                                let w2 = F32x4::load(wp.add(8));
                                let w3 = F32x4::load(wp.add(12));
                                wp = wp.add(16);
                                let v0 = F32x4::load_splat(a0.add(ic + $idx));
                                c00 = c00.fma(v0, w0);
                                c01 = c01.fma(v0, w1);
                                c02 = c02.fma(v0, w2);
                                c03 = c03.fma(v0, w3);
                                let v1 = F32x4::load_splat(a1.add(ic + $idx));
                                c10 = c10.fma(v1, w0);
                                c11 = c11.fma(v1, w1);
                                c12 = c12.fma(v1, w2);
                                c13 = c13.fma(v1, w3);
                                let v2 = F32x4::load_splat(a2.add(ic + $idx));
                                c20 = c20.fma(v2, w0);
                                c21 = c21.fma(v2, w1);
                                c22 = c22.fma(v2, w2);
                                c23 = c23.fma(v2, w3);
                                let v3 = F32x4::load_splat(a3.add(ic + $idx));
                                c30 = c30.fma(v3, w0);
                                c31 = c31.fma(v3, w1);
                                c32 = c32.fma(v3, w2);
                                c33 = c33.fma(v3, w3);
                            };
                        }
                        step16!(0);
                        step16!(1);
                        step16!(2);
                        step16!(3);
                        ic += 4;
                    }
                    while ic < k {
                        let w0 = F32x4::load(wp);
                        let w1 = F32x4::load(wp.add(4));
                        let w2 = F32x4::load(wp.add(8));
                        let w3 = F32x4::load(wp.add(12));
                        wp = wp.add(16);
                        let v0 = F32x4::load_splat(a0.add(ic));
                        c00 = c00.fma(v0, w0);
                        c01 = c01.fma(v0, w1);
                        c02 = c02.fma(v0, w2);
                        c03 = c03.fma(v0, w3);
                        let v1 = F32x4::load_splat(a1.add(ic));
                        c10 = c10.fma(v1, w0);
                        c11 = c11.fma(v1, w1);
                        c12 = c12.fma(v1, w2);
                        c13 = c13.fma(v1, w3);
                        let v2 = F32x4::load_splat(a2.add(ic));
                        c20 = c20.fma(v2, w0);
                        c21 = c21.fma(v2, w1);
                        c22 = c22.fma(v2, w2);
                        c23 = c23.fma(v2, w3);
                        let v3 = F32x4::load_splat(a3.add(ic));
                        c30 = c30.fma(v3, w0);
                        c31 = c31.fma(v3, w1);
                        c32 = c32.fma(v3, w2);
                        c33 = c33.fma(v3, w3);
                        ic += 1;
                    }

                    c00.apply(act).store(o0);
                    c01.apply(act).store(o0.add(4));
                    c02.apply(act).store(o0.add(8));
                    c03.apply(act).store(o0.add(12));
                    c10.apply(act).store(o1);
                    c11.apply(act).store(o1.add(4));
                    c12.apply(act).store(o1.add(8));
                    c13.apply(act).store(o1.add(12));
                    c20.apply(act).store(o2);
                    c21.apply(act).store(o2.add(4));
                    c22.apply(act).store(o2.add(8));
                    c23.apply(act).store(o2.add(12));
                    c30.apply(act).store(o3);
                    c31.apply(act).store(o3.add(4));
                    c32.apply(act).store(o3.add(8));
                    c33.apply(act).store(o3.add(12));
                }
                m += 4;
            }

            while m < m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let o0 = out_ptr.add(m * n + oc);
                    let (mut c00, mut c01, mut c02, mut c03) = if accumulate {
                        (
                            F32x4::load(o0),
                            F32x4::load(o0.add(4)),
                            F32x4::load(o0.add(8)),
                            F32x4::load(o0.add(12)),
                        )
                    } else if !res_ptr.is_null() {
                        let r0 = res_ptr.add(m * n + oc);
                        (
                            b0.add(F32x4::load(r0)),
                            b1.add(F32x4::load(r0.add(4))),
                            b2.add(F32x4::load(r0.add(8))),
                            b3.add(F32x4::load(r0.add(12))),
                        )
                    } else {
                        (b0, b1, b2, b3)
                    };
                    let mut wp = wb;
                    for ic in 0..k {
                        let v0 = F32x4::load_splat(a0.add(ic));
                        c00 = c00.fma(v0, F32x4::load(wp));
                        c01 = c01.fma(v0, F32x4::load(wp.add(4)));
                        c02 = c02.fma(v0, F32x4::load(wp.add(8)));
                        c03 = c03.fma(v0, F32x4::load(wp.add(12)));
                        wp = wp.add(16);
                    }
                    c00.apply(act).store(o0);
                    c01.apply(act).store(o0.add(4));
                    c02.apply(act).store(o0.add(8));
                    c03.apply(act).store(o0.add(12));
                }
                m += 1;
            }

            oc += 16;
            w_off += k * 16;
        }

        // 8-channel block (used by SR 8-channel layers and SSD cls heads).
        if oc + 8 <= n {
            let wb = unsafe { w_ptr.add(w_off) };
            let b0 = unsafe { F32x4::load(bias_ptr.add(oc)) };
            let b1 = unsafe { F32x4::load(bias_ptr.add(oc + 4)) };

            let mut m = m_start;
            while m + 4 <= m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let a1 = in_ptr.add((m + 1) * k);
                    let a2 = in_ptr.add((m + 2) * k);
                    let a3 = in_ptr.add((m + 3) * k);
                    let o0 = out_ptr.add(m * n + oc);
                    let o1 = out_ptr.add((m + 1) * n + oc);
                    let o2 = out_ptr.add((m + 2) * n + oc);
                    let o3 = out_ptr.add((m + 3) * n + oc);

                    let (mut c00, mut c01, mut c10, mut c11, mut c20, mut c21, mut c30, mut c31) =
                        if accumulate {
                            (
                                F32x4::load(o0),
                                F32x4::load(o0.add(4)),
                                F32x4::load(o1),
                                F32x4::load(o1.add(4)),
                                F32x4::load(o2),
                                F32x4::load(o2.add(4)),
                                F32x4::load(o3),
                                F32x4::load(o3.add(4)),
                            )
                        } else if !res_ptr.is_null() {
                            let r0 = res_ptr.add(m * n + oc);
                            let r1 = res_ptr.add((m + 1) * n + oc);
                            let r2 = res_ptr.add((m + 2) * n + oc);
                            let r3 = res_ptr.add((m + 3) * n + oc);
                            (
                                b0.add(F32x4::load(r0)),
                                b1.add(F32x4::load(r0.add(4))),
                                b0.add(F32x4::load(r1)),
                                b1.add(F32x4::load(r1.add(4))),
                                b0.add(F32x4::load(r2)),
                                b1.add(F32x4::load(r2.add(4))),
                                b0.add(F32x4::load(r3)),
                                b1.add(F32x4::load(r3.add(4))),
                            )
                        } else {
                            (b0, b1, b0, b1, b0, b1, b0, b1)
                        };

                    let mut wp = wb;
                    for ic in 0..k {
                        let w0 = F32x4::load(wp);
                        let w1 = F32x4::load(wp.add(4));
                        wp = wp.add(8);
                        let v0 = F32x4::load_splat(a0.add(ic));
                        let v1 = F32x4::load_splat(a1.add(ic));
                        let v2 = F32x4::load_splat(a2.add(ic));
                        let v3 = F32x4::load_splat(a3.add(ic));
                        c00 = c00.fma(v0, w0);
                        c01 = c01.fma(v0, w1);
                        c10 = c10.fma(v1, w0);
                        c11 = c11.fma(v1, w1);
                        c20 = c20.fma(v2, w0);
                        c21 = c21.fma(v2, w1);
                        c30 = c30.fma(v3, w0);
                        c31 = c31.fma(v3, w1);
                    }
                    c00.apply(act).store(o0);
                    c01.apply(act).store(o0.add(4));
                    c10.apply(act).store(o1);
                    c11.apply(act).store(o1.add(4));
                    c20.apply(act).store(o2);
                    c21.apply(act).store(o2.add(4));
                    c30.apply(act).store(o3);
                    c31.apply(act).store(o3.add(4));
                }
                m += 4;
            }
            while m < m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let o0 = out_ptr.add(m * n + oc);
                    let (mut c00, mut c01) = if accumulate {
                        (F32x4::load(o0), F32x4::load(o0.add(4)))
                    } else if !res_ptr.is_null() {
                        let r0 = res_ptr.add(m * n + oc);
                        (b0.add(F32x4::load(r0)), b1.add(F32x4::load(r0.add(4))))
                    } else {
                        (b0, b1)
                    };
                    let mut wp = wb;
                    for ic in 0..k {
                        let v0 = F32x4::load_splat(a0.add(ic));
                        c00 = c00.fma(v0, F32x4::load(wp));
                        c01 = c01.fma(v0, F32x4::load(wp.add(4)));
                        wp = wp.add(8);
                    }
                    c00.apply(act).store(o0);
                    c01.apply(act).store(o0.add(4));
                }
                m += 1;
            }
            oc += 8;
            w_off += k * 8;
        }

        // Tail of 4 output channels (used by SSD cls heads with c_out = 12).
        if oc + 4 <= n {
            let wb = unsafe { w_ptr.add(w_off) };
            let b0 = unsafe { F32x4::load(bias_ptr.add(oc)) };
            let mut m = m_start;
            while m + 4 <= m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let a1 = in_ptr.add((m + 1) * k);
                    let a2 = in_ptr.add((m + 2) * k);
                    let a3 = in_ptr.add((m + 3) * k);
                    let o0 = out_ptr.add(m * n + oc);
                    let o1 = out_ptr.add((m + 1) * n + oc);
                    let o2 = out_ptr.add((m + 2) * n + oc);
                    let o3 = out_ptr.add((m + 3) * n + oc);

                    let (mut c0, mut c1, mut c2, mut c3) = if accumulate {
                        (
                            F32x4::load(o0),
                            F32x4::load(o1),
                            F32x4::load(o2),
                            F32x4::load(o3),
                        )
                    } else if !res_ptr.is_null() {
                        (
                            b0.add(F32x4::load(res_ptr.add(m * n + oc))),
                            b0.add(F32x4::load(res_ptr.add((m + 1) * n + oc))),
                            b0.add(F32x4::load(res_ptr.add((m + 2) * n + oc))),
                            b0.add(F32x4::load(res_ptr.add((m + 3) * n + oc))),
                        )
                    } else {
                        (b0, b0, b0, b0)
                    };

                    let mut wp = wb;
                    for ic in 0..k {
                        let w0 = F32x4::load(wp);
                        wp = wp.add(4);
                        c0 = c0.fma(F32x4::load_splat(a0.add(ic)), w0);
                        c1 = c1.fma(F32x4::load_splat(a1.add(ic)), w0);
                        c2 = c2.fma(F32x4::load_splat(a2.add(ic)), w0);
                        c3 = c3.fma(F32x4::load_splat(a3.add(ic)), w0);
                    }
                    c0.apply(act).store(o0);
                    c1.apply(act).store(o1);
                    c2.apply(act).store(o2);
                    c3.apply(act).store(o3);
                }
                m += 4;
            }
            while m < m_end {
                unsafe {
                    let a0 = in_ptr.add(m * k);
                    let o0 = out_ptr.add(m * n + oc);
                    let mut c0 = if accumulate {
                        F32x4::load(o0)
                    } else if !res_ptr.is_null() {
                        b0.add(F32x4::load(res_ptr.add(m * n + oc)))
                    } else {
                        b0
                    };
                    let mut wp = wb;
                    for ic in 0..k {
                        let w0 = F32x4::load(wp);
                        wp = wp.add(4);
                        c0 = c0.fma(F32x4::load_splat(a0.add(ic)), w0);
                    }
                    c0.apply(act).store(o0);
                }
                m += 1;
            }
        }

        m_start = m_end;
    }
}

/// NHWC depthwise 3x3 convolution with `stride` in {1, 2}, `dilation` in {1, 2}, and `pad == dilation`.
pub fn depthwise_conv3x3(
    input: &[f32],
    ih: usize,
    iw: usize,
    layer: &PackedDw3x3,
    stride: usize,
    dilation: usize,
    act: Activation,
    out: &mut [f32],
) -> (usize, usize) {
    let c = layer.channels;
    let pad = dilation;
    let oh = if stride == 1 { ih } else { ih.div_ceil(2) };
    let ow = if stride == 1 { iw } else { iw.div_ceil(2) };
    debug_assert_eq!(input.len(), ih * iw * c);
    debug_assert_eq!(out.len(), oh * ow * c);
    debug_assert!(c == 8 || c == 16 || c == 32);

    match c {
        8 => dw3x3_const::<8>(
            input, ih, iw, oh, ow, layer, stride, dilation, pad, act, out,
        ),
        16 => dw3x3_const::<16>(
            input, ih, iw, oh, ow, layer, stride, dilation, pad, act, out,
        ),
        32 => dw3x3_const::<32>(
            input, ih, iw, oh, ow, layer, stride, dilation, pad, act, out,
        ),
        _ => unreachable!(),
    }
    (oh, ow)
}

#[allow(clippy::too_many_arguments)]
fn dw3x3_const<const C: usize>(
    input: &[f32],
    ih: usize,
    iw: usize,
    oh: usize,
    ow: usize,
    layer: &PackedDw3x3,
    stride: usize,
    dilation: usize,
    pad: usize,
    act: Activation,
    out: &mut [f32],
) {
    let in_ptr = input.as_ptr();
    let out_ptr = out.as_mut_ptr();
    let w_ptr = layer.weights.as_ptr();
    let b_ptr = layer.bias.as_ptr();
    let row_stride = iw * C;
    let dil_x = dilation * C;
    let dil_y = dilation * row_stride;

    let ih_i = ih as isize;
    let iw_i = iw as isize;
    let stride_i = stride as isize;
    let dil_i = dilation as isize;
    let pad_i = pad as isize;

    // Precompute interior ox range where all 3 horizontal taps are strictly in bounds.
    let ox_lo = pad.div_ceil(stride).min(ow);
    let ox_hi = if iw > dilation {
        ((iw - 1 - dilation) / stride + 1).min(ow).max(ox_lo)
    } else {
        ox_lo
    };

    let border_pixel = |oy: usize, ox: usize| {
        let iy_center = oy as isize * stride_i;
        let ix_center = ox as isize * stride_i;
        let dst = unsafe { out_ptr.add((oy * ow + ox) * C) };
        let mut ch = 0;
        while ch < C {
            unsafe {
                let mut acc = F32x4::load(b_ptr.add(ch));
                for ky in 0..3isize {
                    let iy = iy_center + (ky - 1) * dil_i;
                    if iy < 0 || iy >= ih_i {
                        continue;
                    }
                    let row = in_ptr.add((iy as usize) * row_stride + ch);
                    for kx in 0..3isize {
                        let ix = ix_center + (kx - 1) * dil_i;
                        if ix < 0 || ix >= iw_i {
                            continue;
                        }
                        let k = (ky * 3 + kx) as usize;
                        acc = acc.fma(
                            F32x4::load(row.add((ix as usize) * C)),
                            F32x4::load(w_ptr.add(k * C + ch)),
                        );
                    }
                }
                acc.apply(act).store(dst.add(ch));
            }
            ch += 4;
        }
    };

    for oy in 0..oh {
        let iy_center = oy as isize * stride_i;
        if iy_center < pad_i || iy_center + dil_i >= ih_i {
            for ox in 0..ow {
                border_pixel(oy, ox);
            }
            continue;
        }

        for ox in 0..ox_lo {
            border_pixel(oy, ox);
        }

        let row_top = unsafe { in_ptr.add(((iy_center - pad_i) as usize) * row_stride) };
        for ox in ox_lo..ox_hi {
            let ix_left = ox * stride - pad;
            let top_left = unsafe { row_top.add(ix_left * C) };
            let dst = unsafe { out_ptr.add((oy * ow + ox) * C) };
            let mut ch = 0;
            while ch < C {
                unsafe {
                    let mut acc = F32x4::load(b_ptr.add(ch));
                    let r0 = top_left.add(ch);
                    let r1 = r0.add(dil_y);
                    let r2 = r1.add(dil_y);
                    acc = acc.fma(F32x4::load(r0), F32x4::load(w_ptr.add(ch)));
                    acc = acc.fma(F32x4::load(r0.add(dil_x)), F32x4::load(w_ptr.add(C + ch)));
                    acc = acc.fma(
                        F32x4::load(r0.add(2 * dil_x)),
                        F32x4::load(w_ptr.add(2 * C + ch)),
                    );
                    acc = acc.fma(F32x4::load(r1), F32x4::load(w_ptr.add(3 * C + ch)));
                    acc = acc.fma(
                        F32x4::load(r1.add(dil_x)),
                        F32x4::load(w_ptr.add(4 * C + ch)),
                    );
                    acc = acc.fma(
                        F32x4::load(r1.add(2 * dil_x)),
                        F32x4::load(w_ptr.add(5 * C + ch)),
                    );
                    acc = acc.fma(F32x4::load(r2), F32x4::load(w_ptr.add(6 * C + ch)));
                    acc = acc.fma(
                        F32x4::load(r2.add(dil_x)),
                        F32x4::load(w_ptr.add(7 * C + ch)),
                    );
                    acc = acc.fma(
                        F32x4::load(r2.add(2 * dil_x)),
                        F32x4::load(w_ptr.add(8 * C + ch)),
                    );
                    acc.apply(act).store(dst.add(ch));
                }
                ch += 4;
            }
        }

        for ox in ox_hi..ow {
            border_pixel(oy, ox);
        }
    }
}

/// Fused detector stem: input LUT + Conv 3x3 stride 2 pad 1 (1 -> 24) + folded BN + ReLU +
/// MaxPool 3x3 stride 2 ceil_mode=1, streaming through a 3-row L1 ring buffer.
#[allow(clippy::too_many_arguments)]
pub fn stem_conv3x3_relu_maxpool(
    gray: &[u8],
    h: usize,
    w: usize,
    lut: &[f32; 256],
    weights: &[f32; 9 * 24],
    bias: &[f32; 24],
    row_ring: &mut [f32],
    out: &mut [f32],
) -> (usize, usize) {
    let h1 = (h - 1) / 2 + 1;
    let w1 = (w - 1) / 2 + 1;
    let h2 = h1 / 2;
    let w2 = w1 / 2;
    let row_len = w1 * 24;
    debug_assert!(row_ring.len() >= 3 * row_len);
    debug_assert_eq!(out.len(), h2 * w2 * 24);

    let compute_stage1_row = |y1: usize, dst_row: &mut [f32]| {
        let iy_center = (y1 * 2) as isize;
        let y_interior = iy_center > 0 && iy_center + 1 < h as isize;
        let w_ptr = weights.as_ptr();
        let b_ptr = bias.as_ptr();
        let dst_ptr = dst_row.as_mut_ptr();

        let (b0, b1, b2, b3, b4, b5) = unsafe {
            (
                F32x4::load(b_ptr),
                F32x4::load(b_ptr.add(4)),
                F32x4::load(b_ptr.add(8)),
                F32x4::load(b_ptr.add(12)),
                F32x4::load(b_ptr.add(16)),
                F32x4::load(b_ptr.add(20)),
            )
        };
        let zero = F32x4::splat(0.0);

        let compute_border_x = |x1: usize| {
            let ix_center = (x1 * 2) as isize;
            let (mut a0, mut a1, mut a2, mut a3, mut a4, mut a5) = (b0, b1, b2, b3, b4, b5);
            for ky in 0..3isize {
                let iy = iy_center + ky - 1;
                if iy < 0 || iy >= h as isize {
                    continue;
                }
                let row_off = (iy as usize) * w;
                for kx in 0..3isize {
                    let ix = ix_center + kx - 1;
                    if ix < 0 || ix >= w as isize {
                        continue;
                    }
                    let k = (ky * 3 + kx) as usize;
                    let v = F32x4::splat(lut[gray[row_off + ix as usize] as usize]);
                    unsafe {
                        let wp = w_ptr.add(k * 24);
                        a0 = a0.fma(v, F32x4::load(wp));
                        a1 = a1.fma(v, F32x4::load(wp.add(4)));
                        a2 = a2.fma(v, F32x4::load(wp.add(8)));
                        a3 = a3.fma(v, F32x4::load(wp.add(12)));
                        a4 = a4.fma(v, F32x4::load(wp.add(16)));
                        a5 = a5.fma(v, F32x4::load(wp.add(20)));
                    }
                }
            }
            unsafe {
                let dp = dst_ptr.add(x1 * 24);
                a0.max(zero).store(dp);
                a1.max(zero).store(dp.add(4));
                a2.max(zero).store(dp.add(8));
                a3.max(zero).store(dp.add(12));
                a4.max(zero).store(dp.add(16));
                a5.max(zero).store(dp.add(20));
            }
        };

        if !y_interior || w1 <= 2 {
            for x1 in 0..w1 {
                compute_border_x(x1);
            }
            return;
        }

        compute_border_x(0);
        let x1_end = if (w1 - 1) * 2 + 1 < w { w1 } else { w1 - 1 };
        let y = iy_center as usize;
        let row0 = (y - 1) * w;
        let row1 = y * w;
        let row2 = (y + 1) * w;

        // Process 2 output pixels (x1, x1 + 1) simultaneously so each of the 9x6 weight vectors
        // is loaded once for both outputs.
        let mut x1 = 1usize;
        while x1 + 2 <= x1_end {
            let x = x1 * 2;
            let (mut a0, mut a1, mut a2, mut a3, mut a4, mut a5) = (b0, b1, b2, b3, b4, b5);
            let (mut c0, mut c1, mut c2, mut c3, mut c4, mut c5) = (b0, b1, b2, b3, b4, b5);

            macro_rules! tap2 {
                ($k:expr, $p0:expr, $p1:expr) => {
                    unsafe {
                        let va =
                            F32x4::splat(*lut.get_unchecked(*gray.get_unchecked($p0) as usize));
                        let vc =
                            F32x4::splat(*lut.get_unchecked(*gray.get_unchecked($p1) as usize));
                        let wp = w_ptr.add($k * 24);
                        let w0 = F32x4::load(wp);
                        a0 = a0.fma(va, w0);
                        c0 = c0.fma(vc, w0);
                        let w1 = F32x4::load(wp.add(4));
                        a1 = a1.fma(va, w1);
                        c1 = c1.fma(vc, w1);
                        let w2 = F32x4::load(wp.add(8));
                        a2 = a2.fma(va, w2);
                        c2 = c2.fma(vc, w2);
                        let w3 = F32x4::load(wp.add(12));
                        a3 = a3.fma(va, w3);
                        c3 = c3.fma(vc, w3);
                        let w4 = F32x4::load(wp.add(16));
                        a4 = a4.fma(va, w4);
                        c4 = c4.fma(vc, w4);
                        let w5 = F32x4::load(wp.add(20));
                        a5 = a5.fma(va, w5);
                        c5 = c5.fma(vc, w5);
                    }
                };
            }
            tap2!(0, row0 + x - 1, row0 + x + 1);
            tap2!(1, row0 + x, row0 + x + 2);
            tap2!(2, row0 + x + 1, row0 + x + 3);
            tap2!(3, row1 + x - 1, row1 + x + 1);
            tap2!(4, row1 + x, row1 + x + 2);
            tap2!(5, row1 + x + 1, row1 + x + 3);
            tap2!(6, row2 + x - 1, row2 + x + 1);
            tap2!(7, row2 + x, row2 + x + 2);
            tap2!(8, row2 + x + 1, row2 + x + 3);

            unsafe {
                let dp = dst_ptr.add(x1 * 24);
                a0.max(zero).store(dp);
                a1.max(zero).store(dp.add(4));
                a2.max(zero).store(dp.add(8));
                a3.max(zero).store(dp.add(12));
                a4.max(zero).store(dp.add(16));
                a5.max(zero).store(dp.add(20));
                let dp2 = dp.add(24);
                c0.max(zero).store(dp2);
                c1.max(zero).store(dp2.add(4));
                c2.max(zero).store(dp2.add(8));
                c3.max(zero).store(dp2.add(12));
                c4.max(zero).store(dp2.add(16));
                c5.max(zero).store(dp2.add(20));
            }
            x1 += 2;
        }

        while x1 < w1 {
            compute_border_x(x1);
            x1 += 1;
        }
    };

    if h2 == 0 || w2 == 0 {
        return (h2, w2);
    }

    let mut computed_up_to = 0usize;
    for y2 in 0..h2 {
        let y_start = y2 * 2;
        let y_end = (y_start + 3).min(h1);
        while computed_up_to < y_end {
            let slot = computed_up_to % 3;
            compute_stage1_row(
                computed_up_to,
                &mut row_ring[slot * row_len..(slot + 1) * row_len],
            );
            computed_up_to += 1;
        }

        let r0 = &row_ring[(y_start % 3) * row_len..((y_start % 3) + 1) * row_len];
        let r1 = if y_start + 1 < h1 {
            &row_ring[((y_start + 1) % 3) * row_len..(((y_start + 1) % 3) + 1) * row_len]
        } else {
            r0
        };
        let r2 = if y_start + 2 < h1 {
            &row_ring[((y_start + 2) % 3) * row_len..(((y_start + 2) % 3) + 1) * row_len]
        } else {
            r1
        };

        let p0 = r0.as_ptr();
        let p1 = r1.as_ptr();
        let p2 = r2.as_ptr();
        let dst_row = unsafe { out.as_mut_ptr().add(y2 * w2 * 24) };

        for x2 in 0..w2 {
            let x0 = x2 * 2;
            let x1 = (x0 + 1).min(w1 - 1);
            let x2_c = (x0 + 2).min(w1 - 1);
            let o0 = x0 * 24;
            let o1 = x1 * 24;
            let o2 = x2_c * 24;
            let dp = unsafe { dst_row.add(x2 * 24) };

            let mut ch = 0;
            while ch < 24 {
                unsafe {
                    let m0 = F32x4::load(p0.add(o0 + ch))
                        .max(F32x4::load(p0.add(o1 + ch)))
                        .max(F32x4::load(p0.add(o2 + ch)));
                    let m1 = F32x4::load(p1.add(o0 + ch))
                        .max(F32x4::load(p1.add(o1 + ch)))
                        .max(F32x4::load(p1.add(o2 + ch)));
                    let m2 = F32x4::load(p2.add(o0 + ch))
                        .max(F32x4::load(p2.add(o1 + ch)))
                        .max(F32x4::load(p2.add(o2 + ch)));
                    m0.max(m1).max(m2).store(dp.add(ch));
                }
                ch += 4;
            }
        }
    }

    (h2, w2)
}

/// First layer of super-resolution: Conv 3x3 s1 p1 (1 -> 32) + LeakyReLU(alpha) directly from u8.
#[allow(clippy::too_many_arguments)]
pub fn sr_conv3x3_lrelu(
    gray: &[u8],
    h: usize,
    w: usize,
    lut: &[f32; 256],
    weights: &[f32; 9 * 32],
    bias: &[f32; 32],
    alpha: f32,
    out: &mut [f32],
) {
    debug_assert_eq!(out.len(), h * w * 32);
    let w_ptr = weights.as_ptr();
    let b_ptr = bias.as_ptr();
    let out_ptr = out.as_mut_ptr();
    let alpha_v = F32x4::splat(alpha);

    for y in 0..h {
        let y_interior = y > 0 && y + 1 < h;
        for x in 0..w {
            let x_interior = x > 0 && x + 1 < w;
            let dp = unsafe { out_ptr.add((y * w + x) * 32) };
            let mut acc = [F32x4::splat(0.0); 8];
            for (i, a) in acc.iter_mut().enumerate() {
                *a = unsafe { F32x4::load(b_ptr.add(i * 4)) };
            }

            if y_interior && x_interior {
                let r0 = (y - 1) * w + (x - 1);
                let r1 = y * w + (x - 1);
                let r2 = (y + 1) * w + (x - 1);
                let vals = unsafe {
                    [
                        *lut.get_unchecked(*gray.get_unchecked(r0) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r0 + 1) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r0 + 2) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r1) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r1 + 1) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r1 + 2) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r2) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r2 + 1) as usize),
                        *lut.get_unchecked(*gray.get_unchecked(r2 + 2) as usize),
                    ]
                };
                for (k, &val) in vals.iter().enumerate() {
                    let v = F32x4::splat(val);
                    let wp = unsafe { w_ptr.add(k * 32) };
                    for (i, a) in acc.iter_mut().enumerate() {
                        *a = a.fma(v, unsafe { F32x4::load(wp.add(i * 4)) });
                    }
                }
            } else {
                for ky in 0..3isize {
                    let iy = y as isize + ky - 1;
                    if iy < 0 || iy >= h as isize {
                        continue;
                    }
                    let row_off = (iy as usize) * w;
                    for kx in 0..3isize {
                        let ix = x as isize + kx - 1;
                        if ix < 0 || ix >= w as isize {
                            continue;
                        }
                        let k = (ky * 3 + kx) as usize;
                        let v = F32x4::splat(lut[gray[row_off + ix as usize] as usize]);
                        let wp = unsafe { w_ptr.add(k * 32) };
                        for (i, a) in acc.iter_mut().enumerate() {
                            *a = a.fma(v, unsafe { F32x4::load(wp.add(i * 4)) });
                        }
                    }
                }
            }

            for (i, a) in acc.iter().enumerate() {
                unsafe { a.leaky_relu(alpha_v).store(dp.add(i * 4)) };
            }
        }
    }
}

/// Fused SR tail: Depthwise ConvTranspose 3x3 s2 p1 (32ch) + LeakyReLU(alpha) +
/// Conv 1x1 (32 -> 1) + nearest-neighbor skip connection + u8 quantization.
#[allow(clippy::too_many_arguments)]
pub fn sr_upsample_fused(
    input: &[f32],
    gray: &[u8],
    ih: usize,
    iw: usize,
    lut: &[f32; 256],
    deconv_w: &[f32; 9 * 32],
    deconv_b: &[f32; 32],
    rec_w: &[f32; 32],
    rec_b: f32,
    alpha: f32,
) -> (Vec<u8>, usize, usize) {
    let oh = 2 * ih - 1;
    let ow = 2 * iw - 1;
    let mut pixels = vec![0u8; oh * ow];

    let in_ptr = input.as_ptr();
    let dw_ptr = deconv_w.as_ptr();
    let db_ptr = deconv_b.as_ptr();
    let rw_ptr = rec_w.as_ptr();
    let alpha_v = F32x4::splat(alpha);
    let row_stride = iw * 32;

    let mut rw = [F32x4::splat(0.0); 8];
    let mut db = [F32x4::splat(0.0); 8];
    for i in 0..8 {
        rw[i] = unsafe { F32x4::load(rw_ptr.add(i * 4)) };
        db[i] = unsafe { F32x4::load(db_ptr.add(i * 4)) };
    }

    let finish = |acc: [F32x4; 8], skip: f32| -> u8 {
        let mut sum0 = F32x4::splat(0.0);
        let mut sum1 = F32x4::splat(0.0);
        for i in 0..4 {
            sum0 = sum0.fma(acc[i].leaky_relu(alpha_v), rw[i]);
            sum1 = sum1.fma(acc[i + 4].leaky_relu(alpha_v), rw[i + 4]);
        }
        let val = rec_b + sum0.add(sum1).hsum() + skip;
        (val * 255.0).clamp(0.0, 255.0) as u8
    };

    for oy in 0..oh {
        let iy = oy >> 1;
        let odd_y = oy & 1 != 0;
        let out_row = &mut pixels[oy * ow..(oy + 1) * ow];
        let gray_row = &gray[iy * iw..(iy + 1) * iw];

        if !odd_y {
            let r0 = unsafe { in_ptr.add(iy * row_stride) };
            for ox in 0..ow {
                let ix = ox >> 1;
                let skip = lut[gray_row[ix] as usize];
                let mut acc = db;
                if ox & 1 == 0 {
                    let p = unsafe { r0.add(ix * 32) };
                    let w = unsafe { dw_ptr.add(4 * 32) };
                    for i in 0..8 {
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p.add(i * 4)) }, unsafe {
                            F32x4::load(w.add(i * 4))
                        });
                    }
                } else {
                    let p0 = unsafe { r0.add(ix * 32) };
                    let p1 = unsafe { r0.add((ix + 1) * 32) };
                    let w5 = unsafe { dw_ptr.add(5 * 32) };
                    let w3 = unsafe { dw_ptr.add(3 * 32) };
                    for i in 0..8 {
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p0.add(i * 4)) }, unsafe {
                            F32x4::load(w5.add(i * 4))
                        });
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p1.add(i * 4)) }, unsafe {
                            F32x4::load(w3.add(i * 4))
                        });
                    }
                }
                out_row[ox] = finish(acc, skip);
            }
        } else {
            let r0 = unsafe { in_ptr.add(iy * row_stride) };
            let r1 = unsafe { in_ptr.add((iy + 1) * row_stride) };
            for ox in 0..ow {
                let ix = ox >> 1;
                let skip = lut[gray_row[ix] as usize];
                let mut acc = db;
                if ox & 1 == 0 {
                    let p0 = unsafe { r0.add(ix * 32) };
                    let p1 = unsafe { r1.add(ix * 32) };
                    let w7 = unsafe { dw_ptr.add(7 * 32) };
                    let w1 = unsafe { dw_ptr.add(32) };
                    for i in 0..8 {
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p0.add(i * 4)) }, unsafe {
                            F32x4::load(w7.add(i * 4))
                        });
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p1.add(i * 4)) }, unsafe {
                            F32x4::load(w1.add(i * 4))
                        });
                    }
                } else {
                    let p00 = unsafe { r0.add(ix * 32) };
                    let p01 = unsafe { r0.add((ix + 1) * 32) };
                    let p10 = unsafe { r1.add(ix * 32) };
                    let p11 = unsafe { r1.add((ix + 1) * 32) };
                    let w8 = unsafe { dw_ptr.add(8 * 32) };
                    let w6 = unsafe { dw_ptr.add(6 * 32) };
                    let w2 = unsafe { dw_ptr.add(2 * 32) };
                    let w0 = dw_ptr;
                    for i in 0..8 {
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p00.add(i * 4)) }, unsafe {
                            F32x4::load(w8.add(i * 4))
                        });
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p01.add(i * 4)) }, unsafe {
                            F32x4::load(w6.add(i * 4))
                        });
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p10.add(i * 4)) }, unsafe {
                            F32x4::load(w2.add(i * 4))
                        });
                        acc[i] = acc[i].fma(unsafe { F32x4::load(p11.add(i * 4)) }, unsafe {
                            F32x4::load(w0.add(i * 4))
                        });
                    }
                }
                out_row[ox] = finish(acc, skip);
            }
        }
    }

    (pixels, ow, oh)
}

#[inline]
pub fn dot_128(a: &[f32], b: &[f32]) -> f32 {
    debug_assert_eq!(a.len(), 128);
    debug_assert_eq!(b.len(), 128);
    let mut s0 = F32x4::splat(0.0);
    let mut s1 = F32x4::splat(0.0);
    let mut s2 = F32x4::splat(0.0);
    let mut s3 = F32x4::splat(0.0);
    let ap = a.as_ptr();
    let bp = b.as_ptr();
    let mut i = 0;
    while i < 128 {
        unsafe {
            s0 = s0.fma(F32x4::load(ap.add(i)), F32x4::load(bp.add(i)));
            s1 = s1.fma(F32x4::load(ap.add(i + 4)), F32x4::load(bp.add(i + 4)));
            s2 = s2.fma(F32x4::load(ap.add(i + 8)), F32x4::load(bp.add(i + 8)));
            s3 = s3.fma(F32x4::load(ap.add(i + 12)), F32x4::load(bp.add(i + 12)));
        }
        i += 16;
    }
    s0.add(s1).add(s2.add(s3)).hsum()
}
