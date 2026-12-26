//! One spring of SPRING A and B: low chirps from `m_lf` stretched allpasses
//! (a + z^-K)/(1 + a z^-K) in a loop, high chirps from first-order allpasses in a shorter,
//! quieter loop. The springs of a tank run together, a block at a time: the same sums in the same
//! order as one sample after the other, but four samples (low) or eight allpasses (high) at once.

use crate::dsp::{Biquad, Kind, Rng};
use crate::reverb::{fast_tanh, Delay, BLK, REF_SR};
use std::f32::consts::TAU;

pub struct Spring {
    k: usize,
    m_lf: usize,
    /// What went into each low allpass, and what came out of the last one: the last `k` samples,
    /// then room for a block (`row` in all).
    low: Vec<f32>,
    row: usize,
    pub a_lf: f32,
    lp: Biquad,
    looped: Delay,
    td: f32,
    pub g_lf: f32,
    st: Vec<f32>,
    a_hf: f32,
    loop2: Delay,
    d2: usize,
    g_hf: f32,
    drift: f32,
    wob: f32,
    rng: Rng,
    sr: f32,
    fc: f32,
    /// Fix soft_hf: a one-pole low-pass inside the high-chirp loop, and its mix.
    hf_lp: f32,
    hf_a: f32,
    hf_mix: f32,
    pub clean_in: bool,
}

impl Spring {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sr: f32,
        td: f32,
        k: usize,
        m_lf: usize,
        a_hf: f32,
        m_hf: usize,
        g_hf: f32,
        td_hf: f32,
        fc: f32,
        wob: f32,
        seed: u32,
    ) -> Self {
        let k = ((k as f32 * sr / REF_SR).round() as usize).max(1);
        let max = ((td * sr) + 60.) as usize;
        // The last samples are kept eight at a time.
        let row = k.next_multiple_of(8) + BLK;
        Self {
            k,
            m_lf,
            low: vec![0.; (m_lf + 1) * row],
            row,
            a_lf: -0.6,
            lp: Biquad::new(Kind::Lp, sr, fc, 0.8, 0.),
            looped: Delay::new(max),
            td: td * sr,
            g_lf: -0.75,
            st: vec![0.; m_hf],
            a_hf,
            loop2: Delay::new((td_hf * sr) as usize + 4),
            // Longer than a block at any sample rate there is.
            d2: ((td_hf * sr) as usize).max(BLK),
            g_hf,
            drift: 0.,
            wob,
            rng: Rng::new(seed),
            sr,
            fc,
            hf_lp: 0.,
            hf_a: 0.,
            hf_mix: 0.12,
            clean_in: false,
        }
    }
    /// Fix soft_hf: damp the high-chirp loop (0 = as before) and set how loud it is.
    pub fn set_hf(&mut self, damp_hz: Option<f32>, mix: f32) {
        self.hf_a = damp_hz.map_or(0., |f| (-TAU * f / self.sr).exp());
        self.hf_mix = mix;
    }
    pub fn reset(&mut self) {
        self.hf_lp = 0.;
        self.low.fill(0.);
        self.st.fill(0.);
        self.looped.reset();
        self.loop2.reset();
        self.lp.reset();
        self.drift = 0.;
    }
    /// The loop's top end, scaled from the spring's own `fc` by `tone` (1 = as in the ear test).
    pub fn set_tone(&mut self, tone: f32) {
        self.lp.set(
            Kind::Lp,
            self.sr,
            (self.fc * tone).clamp(1_200., 9_000.),
            0.8,
            0.,
        );
    }
    pub fn set_wobble(&mut self, wob: f32) {
        self.wob = wob;
    }
    /// Loop gain for a tail of `rt60` seconds.
    pub fn set_decay(&mut self, rt60: f32) {
        self.g_lf = -(10f32.powf(-3. * self.td / (rt60.max(0.05) * self.sr))).min(0.9);
    }
    /// The slow random stretch of the loop, a sample further.
    #[inline(always)]
    pub fn wander(&mut self) {
        self.drift = 0.9995 * self.drift + 0.0005 * self.rng.bipolar();
    }
    /// All springs of a tank for one block. They must have the same number of allpasses.
    pub fn run_block<const N: usize>(tank: &mut [Self; N], inp: &[f32], out: &mut [[f32; BLK]; N]) {
        let len = inp.len();
        let mut wave = [[0f32; BLK]; N];
        for ((s, out), wave) in tank.iter_mut().zip(out.iter_mut()).zip(&mut wave) {
            for t in 0..len {
                s.wander();
                let d = s.td + s.wob * s.drift * 40. * s.sr / REF_SR;
                let fb = s.looped.frac_ahead(t, d);
                let x = inp[t];
                out[t] = fb;
                wave[t] = if s.clean_in { x } else { fast_tanh(x * 1.2) } + s.g_lf * fb;
            }
        }
        // Four samples reach `k` back, so not into themselves.
        let fours = if tank[0].k >= 4 { len & !3 } else { 0 };
        for at in (0..fours).step_by(4) {
            low::<N, 4>(tank, &mut wave, at);
        }
        for at in fours..len {
            low::<N, 1>(tank, &mut wave, at);
        }
        for (s, wave) in tank.iter_mut().zip(&mut wave) {
            for row in s.low.chunks_exact_mut(s.row) {
                for at in (0..s.k).step_by(8) {
                    let last: [f32; 8] = row[len + at..len + at + 8].try_into().unwrap();
                    row[at..at + 8].copy_from_slice(&last);
                }
            }
            for v in &mut wave[..len] {
                *v = s.lp.run(*v);
                s.looped.push(*v);
            }
        }
        for ((s, out), wave) in tank.iter_mut().zip(out.iter_mut()).zip(&mut wave) {
            for t in 0..len {
                let mut fb2 = s.loop2.tap_ahead(t, s.d2);
                if s.hf_a > 0. {
                    s.hf_lp = (1. - s.hf_a) * fb2 + s.hf_a * s.hf_lp;
                    fb2 = s.hf_lp;
                }
                out[t] += s.hf_mix * fb2;
                wave[t] = inp[t] + s.g_hf * fb2;
            }
        }
        let count = tank[0].st.len();
        let eights = count & !7;
        for from in (0..eights).step_by(8) {
            high::<N, 8>(tank, &mut wave, from, len);
        }
        for from in eights..count {
            high::<N, 1>(tank, &mut wave, from, len);
        }
        for (s, wave) in tank.iter_mut().zip(&wave) {
            for v in &wave[..len] {
                s.loop2.push(*v);
            }
        }
    }
}

/// `W` samples from `at` on through every low allpass.
#[inline(always)]
fn low<const N: usize, const W: usize>(
    tank: &mut [Spring; N],
    wave: &mut [[f32; BLK]; N],
    at: usize,
) {
    let (k, m, row) = (tank[0].k, tank[0].m_lf, tank[0].row);
    let a = std::array::from_fn::<_, N, _>(|i| tank[i].a_lf);
    let mut rows = tank
        .each_mut()
        .map(|s| s.low[..(m + 1) * row].chunks_exact_mut(row));
    let read = |row: &[f32], at: usize| -> [f32; W] { row[at..at + W].try_into().unwrap() };
    let mut v = std::array::from_fn::<_, N, _>(|i| read(&wave[i], at));
    // What went in `k` samples ago.
    let mut before = std::array::from_fn::<_, N, _>(|i| {
        let row = rows[i].next().unwrap();
        row[k + at..k + at + W].copy_from_slice(&v[i]);
        read(row, at)
    });
    for _ in 0..m {
        for i in 0..N {
            let row = rows[i].next().unwrap();
            let after = read(row, at);
            let y: [f32; W] =
                std::array::from_fn(|j| a[i] * v[i][j] + before[i][j] - a[i] * after[j]);
            row[k + at..k + at + W].copy_from_slice(&y);
            v[i] = y;
            before[i] = after;
        }
    }
    for (wave, v) in wave.iter_mut().zip(&v) {
        wave[at..at + W].copy_from_slice(v);
    }
}
/// A block through `W` high allpasses: each works on the sample before the one that the allpass
/// in front of it works on, so none waits for another.
#[inline(always)]
fn high<const N: usize, const W: usize>(
    tank: &mut [Spring; N],
    wave: &mut [[f32; BLK]; N],
    from: usize,
    len: usize,
) {
    let a = std::array::from_fn::<_, N, _>(|i| tank[i].a_hf);
    let mut st: [[f32; W]; N] =
        std::array::from_fn(|i| tank[i].st[from..from + W].try_into().unwrap());
    let mut y = [[0f32; W]; N];
    for t in 0..len + W - 1 {
        let all = t + 1 >= W && t < len;
        for i in 0..N {
            let mut u = [0f32; W];
            u[1..].copy_from_slice(&y[i][..W - 1]);
            u[0] = if t < len { wave[i][t] } else { 0. };
            let now: [f32; W] = std::array::from_fn(|j| a[i] * u[j] + st[i][j]);
            let next: [f32; W] = std::array::from_fn(|j| u[j] - a[i] * now[j]);
            if all {
                st[i] = next;
            } else {
                // At both ends of the block some have nothing to do.
                for j in 0..W {
                    if t >= j && t - j < len {
                        st[i][j] = next[j];
                    }
                }
            }
            y[i] = now;
            if t + 1 >= W {
                wave[i][t + 1 - W] = now[W - 1];
            }
        }
    }
    for (s, st) in tank.iter_mut().zip(&st) {
        s.st[from..from + W].copy_from_slice(st);
    }
}
