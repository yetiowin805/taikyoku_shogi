//! Exact byte dot products for the first dense layer, with a portable fallback.

/// Rounds accumulator sums to the first layer's inputs, `0..=127`.
pub(super) fn activate(sums: &[i32], out: &mut [u8]) {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: runtime detection guarantees AVX2.
        unsafe { activate_avx2(sums, out) };
        return;
    }
    activate_portable(sums, out);
}

// The same loop, compiled for AVX2 even when the rest of the build is not.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn activate_avx2(sums: &[i32], out: &mut [u8]) {
    activate_portable(sums, out);
}

#[inline(always)]
fn activate_portable(sums: &[i32], out: &mut [u8]) {
    for (d, &a) in out.iter_mut().zip(sums) {
        // Exact i32 form of ((a*127+2048)/4096).clamp(0,127): below -16 the
        // quotient is <= 0 and above 4128 it is >= 127, so pre-clamping a
        // keeps the product in i32 and lets the loop vectorize.
        let a = a.clamp(-16, 4128);
        *d = ((a * 127 + 2048) / 4096).clamp(0, 127) as u8;
    }
}

fn scalar(x: &[u8], weights: &[i8]) -> i32 {
    x.iter()
        .zip(weights)
        .map(|(&a, &b)| i32::from(a) * i32::from(b))
        .sum()
}

// The caller supplies at most 8192 inputs, each in 0..=127. Thus maddubs'
// pair sums are in [-32512, 32258], so its saturating step is exact. The full
// dot product also fits i32. Unaligned loads require no allocation alignment.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2(x: &[u8], weights: &[i8]) -> i32 {
    use std::arch::x86_64::*;
    let mut acc = _mm256_setzero_si256();
    let ones = _mm256_set1_epi16(1);
    for i in (0..x.len()).step_by(32) {
        let a = _mm256_loadu_si256(x.as_ptr().add(i).cast());
        let b = _mm256_loadu_si256(weights.as_ptr().add(i).cast());
        let pairs = _mm256_maddubs_epi16(a, b);
        acc = _mm256_add_epi32(acc, _mm256_madd_epi16(pairs, ones));
    }
    let mut lanes = [0i32; 8];
    _mm256_storeu_si256(lanes.as_mut_ptr().cast(), acc);
    lanes.into_iter().sum()
}

// All 32 first-layer outputs. VNNI's vpdpbusd adds four exact u8*i8 products
// per lane without saturation, so it matches the scalar sum exactly.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx512f,avx512bw,avx512vnni")]
unsafe fn vnni32(x: &[u8], h1: &[i8], out: &mut [i32; 32]) {
    use std::arch::x86_64::*;
    let n = x.len();
    for j in (0..32).step_by(4) {
        let (mut a0, mut a1, mut a2, mut a3) = (
            _mm512_setzero_si512(),
            _mm512_setzero_si512(),
            _mm512_setzero_si512(),
            _mm512_setzero_si512(),
        );
        let r = h1.as_ptr().add(j * n);
        for i in (0..n).step_by(64) {
            let xa = _mm512_loadu_si512(x.as_ptr().add(i).cast());
            a0 = _mm512_dpbusd_epi32(a0, xa, _mm512_loadu_si512(r.add(i).cast()));
            a1 = _mm512_dpbusd_epi32(a1, xa, _mm512_loadu_si512(r.add(n + i).cast()));
            a2 = _mm512_dpbusd_epi32(a2, xa, _mm512_loadu_si512(r.add(2 * n + i).cast()));
            a3 = _mm512_dpbusd_epi32(a3, xa, _mm512_loadu_si512(r.add(3 * n + i).cast()));
        }
        out[j] = _mm512_reduce_add_epi32(a0);
        out[j + 1] = _mm512_reduce_add_epi32(a1);
        out[j + 2] = _mm512_reduce_add_epi32(a2);
        out[j + 3] = _mm512_reduce_add_epi32(a3);
    }
}

// AVX-VNNI also provides exact byte dot products on CPUs without AVX-512.
// Reuse each input vector across four output rows to reduce load overhead.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,avxvnni")]
unsafe fn avx_vnni32(x: &[u8], h1: &[i8], out: &mut [i32; 32]) {
    use std::arch::x86_64::*;
    let n = x.len();
    for j in (0..32).step_by(4) {
        let mut acc = [_mm256_setzero_si256(); 4];
        for i in (0..n).step_by(32) {
            let input = _mm256_loadu_si256(x.as_ptr().add(i).cast());
            for (k, a) in acc.iter_mut().enumerate() {
                let weights = _mm256_loadu_si256(h1.as_ptr().add((j + k) * n + i).cast());
                *a = _mm256_dpbusd_avx_epi32(*a, input, weights);
            }
        }
        // hadd operates independently in each 128-bit half. The first stage
        // pairs adjacent lanes within rows 0/1 and rows 2/3; the second stage
        // leaves one partial sum per row in each half. Adding the halves gives
        // the four complete dot products in output order, without four
        // independent reductions or changing the weight layout.
        let pair01 = _mm256_hadd_epi32(acc[0], acc[1]);
        let pair23 = _mm256_hadd_epi32(acc[2], acc[3]);
        let halves = _mm256_hadd_epi32(pair01, pair23);
        let sums = _mm_add_epi32(
            _mm256_castsi256_si128(halves),
            _mm256_extracti128_si256::<1>(halves),
        );
        _mm_storeu_si128(out.as_mut_ptr().add(j).cast(), sums);
    }
}

pub(super) fn affine32(x: &[u8], h1: &[i8], out: &mut [i32; 32]) {
    let n = x.len();
    assert_eq!(h1.len(), 32 * n);
    assert_eq!(n % 64, 0);
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx512vnni") && is_x86_feature_detected!("avx512bw") {
        // SAFETY: runtime detection; lengths asserted above.
        unsafe { vnni32(x, h1, out) };
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avxvnni") && is_x86_feature_detected!("avx2") {
        // SAFETY: runtime detection; validated row lengths are multiples of 64.
        unsafe { avx_vnni32(x, h1, out) };
        return;
    }
    for (j, o) in out.iter_mut().enumerate() {
        *o = dot(x, &h1[j * n..(j + 1) * n]);
    }
}

pub(super) fn dot(x: &[u8], weights: &[i8]) -> i32 {
    assert_eq!(x.len(), weights.len());
    assert_eq!(x.len() % 32, 0);
    debug_assert!(x.len() <= 8192 && x.iter().all(|&a| a <= 127));
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") {
        // SAFETY: runtime detection guarantees AVX2; lengths and input bounds
        // come from the validated network and the clamped activation vector.
        return unsafe { avx2(x, weights) };
    }
    scalar(x, weights)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activation_matches_the_exact_formula_in_every_lane() {
        let sums: Vec<i32> = (-200..5000)
            .chain([i32::MIN, i32::MAX, -1_000_000, 1_000_000])
            .collect();
        let expected: Vec<u8> = sums
            .iter()
            .map(|&a| ((i64::from(a) * 127 + 2048) / 4096).clamp(0, 127) as u8)
            .collect();
        for skip in 0..8 {
            let mut out = vec![0; sums.len() - skip];
            activate(&sums[skip..], &mut out);
            assert_eq!(out, expected[skip..]);
        }
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn batched_vnni_reduction_preserves_rows_and_every_vector_lane() {
        if !is_x86_feature_detected!("avx2") || !is_x86_feature_detected!("avxvnni") {
            return;
        }
        for n in [32, 64, 96, 128, 384, 512, 768, 1024, 1536, 2048, 4096, 8192] {
            for mode in 0..11 {
                let x: Vec<_> = (0..n)
                    .map(|i| match mode {
                        0 => (i * 13 + 7) as u8 % 128,
                        1 | 2 => 127,
                        // Only one of each vector's eight four-byte dot-product
                        // lanes contributes, testing both 128-bit halves.
                        _ => {
                            if i / 4 % 8 == mode - 3 {
                                127
                            } else {
                                0
                            }
                        }
                    })
                    .collect();
                let weights: Vec<_> = (0..32 * n)
                    .map(|i| match mode {
                        1 => -128,
                        2 => 127,
                        _ => ((i / n * 17 + i % n * 73) % 256) as u8 as i8,
                    })
                    .collect();
                let mut out = [0i32; 32];
                // SAFETY: runtime detection above; all input/weight rows are
                // valid multiples of 32, and activations lie in 0..=127.
                unsafe { avx_vnni32(&x, &weights, &mut out) };
                for (j, &got) in out.iter().enumerate() {
                    assert_eq!(
                        got,
                        scalar(&x, &weights[j * n..(j + 1) * n]),
                        "n={n}, mode={mode}, row={j}"
                    );
                }
            }
        }
    }

    #[test]
    fn packed_and_scalar_agree_at_extremes_and_supported_widths() {
        for width in [32, 512, 768, 1024, 1536, 2048, 4096] {
            for mode in 0..4 {
                let x: Vec<_> = (0..2 * width)
                    .map(|i| if mode == 0 { (i % 128) as u8 } else { 127 })
                    .collect();
                let weights: Vec<_> = (0..x.len())
                    .map(|i| match mode {
                        0 => ((i * 73) % 256) as u8 as i8,
                        1 => -128,
                        2 => 127,
                        _ => {
                            if i % 2 == 0 {
                                -128
                            } else {
                                127
                            }
                        }
                    })
                    .collect();
                assert_eq!(dot(&x, &weights), scalar(&x, &weights));
                let h1: Vec<i8> = (0..32)
                    .flat_map(|j| {
                        weights.iter().map(move |&b| {
                            if j % 3 == 0 {
                                b
                            } else {
                                b.wrapping_mul(j as i8 | 1)
                            }
                        })
                    })
                    .collect();
                let mut got = [0i32; 32];
                affine32(&x, &h1, &mut got);
                for j in 0..32 {
                    assert_eq!(got[j], scalar(&x, &h1[j * x.len()..(j + 1) * x.len()]));
                }
            }
        }
    }
}
