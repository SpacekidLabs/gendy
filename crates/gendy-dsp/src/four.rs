//! Four numbers side by side, on ARM and on Intel. Left to itself, the compiler works out most
//! of these loops one number after the other. Every operation rounds as it does for one `f32`.
use std::ops::{Add, Mul, Sub};

#[cfg(target_arch = "aarch64")]
mod chip {
    use std::arch::aarch64::*;
    pub type Lanes = float32x4_t;
    // SAFETY, for all of these: every 64-bit ARM chip has NEON.
    #[inline(always)]
    pub fn load(x: &[f32; 4]) -> Lanes {
        unsafe { vld1q_f32(x.as_ptr()) }
    }
    #[inline(always)]
    pub fn store(x: Lanes, to: &mut [f32; 4]) {
        unsafe { vst1q_f32(to.as_mut_ptr(), x) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> Lanes {
        unsafe { vdupq_n_f32(x) }
    }
    #[inline(always)]
    pub fn add(a: Lanes, b: Lanes) -> Lanes {
        unsafe { vaddq_f32(a, b) }
    }
    #[inline(always)]
    pub fn sub(a: Lanes, b: Lanes) -> Lanes {
        unsafe { vsubq_f32(a, b) }
    }
    #[inline(always)]
    pub fn mul(a: Lanes, b: Lanes) -> Lanes {
        unsafe { vmulq_f32(a, b) }
    }
    #[inline(always)]
    pub fn unit(x: Lanes) -> Lanes {
        unsafe { vminq_f32(vmaxq_f32(x, all(0.)), all(1.)) }
    }
    #[inline(always)]
    pub fn backwards(x: Lanes) -> Lanes {
        unsafe {
            let x = vrev64q_f32(x);
            vextq_f32::<2>(x, x)
        }
    }
    #[inline(always)]
    pub fn within(x: Lanes, low: Lanes, high: Lanes) -> bool {
        unsafe { vminvq_u32(vandq_u32(vcgeq_f32(x, low), vcltq_f32(x, high))) != 0 }
    }
}
#[cfg(target_arch = "x86_64")]
mod chip {
    use std::arch::x86_64::*;
    pub type Lanes = __m128;
    // SAFETY, for all of these: every 64-bit Intel chip has SSE.
    #[inline(always)]
    pub fn load(x: &[f32; 4]) -> Lanes {
        unsafe { _mm_loadu_ps(x.as_ptr()) }
    }
    #[inline(always)]
    pub fn store(x: Lanes, to: &mut [f32; 4]) {
        unsafe { _mm_storeu_ps(to.as_mut_ptr(), x) }
    }
    #[inline(always)]
    pub fn all(x: f32) -> Lanes {
        unsafe { _mm_set1_ps(x) }
    }
    #[inline(always)]
    pub fn add(a: Lanes, b: Lanes) -> Lanes {
        unsafe { _mm_add_ps(a, b) }
    }
    #[inline(always)]
    pub fn sub(a: Lanes, b: Lanes) -> Lanes {
        unsafe { _mm_sub_ps(a, b) }
    }
    #[inline(always)]
    pub fn mul(a: Lanes, b: Lanes) -> Lanes {
        unsafe { _mm_mul_ps(a, b) }
    }
    #[inline(always)]
    pub fn unit(x: Lanes) -> Lanes {
        unsafe { _mm_min_ps(_mm_max_ps(x, all(0.)), all(1.)) }
    }
    #[inline(always)]
    pub fn backwards(x: Lanes) -> Lanes {
        unsafe { _mm_shuffle_ps::<0b00_01_10_11>(x, x) }
    }
    #[inline(always)]
    pub fn within(x: Lanes, low: Lanes, high: Lanes) -> bool {
        unsafe { _mm_movemask_ps(_mm_and_ps(_mm_cmpge_ps(x, low), _mm_cmplt_ps(x, high))) == 15 }
    }
}
#[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
mod chip {
    use std::array::from_fn;
    pub type Lanes = [f32; 4];
    pub fn load(x: &[f32; 4]) -> Lanes {
        *x
    }
    pub fn store(x: Lanes, to: &mut [f32; 4]) {
        *to = x;
    }
    pub fn all(x: f32) -> Lanes {
        [x; 4]
    }
    pub fn add(a: Lanes, b: Lanes) -> Lanes {
        from_fn(|l| a[l] + b[l])
    }
    pub fn sub(a: Lanes, b: Lanes) -> Lanes {
        from_fn(|l| a[l] - b[l])
    }
    pub fn mul(a: Lanes, b: Lanes) -> Lanes {
        from_fn(|l| a[l] * b[l])
    }
    pub fn unit(x: Lanes) -> Lanes {
        x.map(|x| x.clamp(0., 1.))
    }
    pub fn backwards(x: Lanes) -> Lanes {
        [x[3], x[2], x[1], x[0]]
    }
    pub fn within(x: Lanes, low: Lanes, high: Lanes) -> bool {
        (0..4).all(|l| x[l] >= low[l] && x[l] < high[l])
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Four(chip::Lanes);
impl Four {
    #[inline(always)]
    pub fn new(x: [f32; 4]) -> Self {
        Self(chip::load(&x))
    }
    #[inline(always)]
    pub fn all(x: f32) -> Self {
        Self(chip::all(x))
    }
    /// The first four of a slice.
    #[inline(always)]
    pub fn of(x: &[f32]) -> Self {
        Self(chip::load(x[..4].try_into().unwrap()))
    }
    #[inline(always)]
    pub fn array(self) -> [f32; 4] {
        let mut out = [0.; 4];
        chip::store(self.0, &mut out);
        out
    }
    /// Kept within 0..=1.
    #[inline(always)]
    pub fn unit(self) -> Self {
        Self(chip::unit(self.0))
    }
    /// Whether all four are at or above `low` and below `high`.
    #[inline(always)]
    pub fn within(self, low: f32, high: f32) -> bool {
        chip::within(self.0, chip::all(low), chip::all(high))
    }
    /// The last one first.
    #[inline(always)]
    pub fn backwards(self) -> Self {
        Self(chip::backwards(self.0))
    }
}
impl Add for Four {
    type Output = Self;
    #[inline(always)]
    fn add(self, other: Self) -> Self {
        Self(chip::add(self.0, other.0))
    }
}
impl Sub for Four {
    type Output = Self;
    #[inline(always)]
    fn sub(self, other: Self) -> Self {
        Self(chip::sub(self.0, other.0))
    }
}
impl Mul for Four {
    type Output = Self;
    #[inline(always)]
    fn mul(self, other: Self) -> Self {
        Self(chip::mul(self.0, other.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_at_once_are_the_same_as_one_by_one() {
        let (a, b) = ([0.1, -2.7, 3.3e-9, 0.7], [1.3, 0.9, -7.1, 1e7]);
        let (x, y) = (Four::new(a), Four::new(b));
        let each = |f: fn(f32, f32) -> f32| std::array::from_fn::<f32, 4, _>(|l| f(a[l], b[l]));
        assert_eq!((x + y).array(), each(|a, b| a + b));
        assert_eq!((x - y).array(), each(|a, b| a - b));
        assert_eq!((x * y).array(), each(|a, b| a * b));
        assert_eq!(x.unit().array(), a.map(|a| a.clamp(0., 1.)));
        assert_eq!(y.unit().array(), b.map(|b| b.clamp(0., 1.)));
        assert_eq!(x.backwards().array(), [a[3], a[2], a[1], a[0]]);
        assert_eq!(Four::of(&b).array(), Four::new(b).array());
        for (low, high) in [(-3., 1.), (-2.7, 1.), (-2.6, 1.), (-3., 0.7), (0.5, 9.)] {
            let all = a.iter().all(|a| (low..high).contains(a));
            assert_eq!(x.within(low, high), all);
        }
        assert_eq!(Four::all(0.3).array(), [0.3; 4]);
    }
}
