//! A second, independently evolving oscillator that modulates the first one.
//! One amount sets everything; all of it starts at nothing, so 0 is the single oscillator.
use super::{
    fast_tanh, render::Cursor, Displacement, Distribution, Groups, Oscillator, Settings, Walk,
    BLOCK, MAX_POINTS, NOTES, OVERSAMPLING,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Interaction {
    #[default]
    Fm,
    Pm,
    PhaseDistortion,
    /// The two waves are multiplied.
    Ring,
    /// Oscillator 2 keeps the note and restarts oscillator 1, which runs faster.
    Sync,
    /// Each oscillator moves the other one's phase.
    Cross,
    /// Oscillator 2's wave pushes oscillator 1's points, once per cycle.
    Shared,
}
impl Interaction {
    /// FM, PM and phase distortion are three depths of one patch and slide into each other.
    /// The others each run the two oscillators in a way of their own.
    fn own(self) -> bool {
        !matches!(self, Self::Fm | Self::Pm | Self::PhaseDistortion)
    }
}
/// Seconds in which a mode with a way of its own takes over from another mode.
const CROSSFADE: f32 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SecondOscillator {
    pub amplitude: f32,
    pub time: f32,
    pub rate: f32,
    pub points: usize,
    pub curve: f32,
    pub freeze: bool,
    pub distribution: Distribution,
    pub walk: Walk,
}
impl Default for SecondOscillator {
    fn default() -> Self {
        Self {
            amplitude: 0.24,
            time: 0.18,
            rate: 0.35,
            points: 12,
            curve: 0.55,
            freeze: false,
            distribution: Distribution::Uniform,
            walk: Walk::default(),
        }
    }
}
impl SecondOscillator {
    pub(crate) fn apply(&self, s: &mut Settings) {
        s.amplitude = self.amplitude;
        s.time = self.time;
        s.rate = self.rate;
        s.points = self.points;
        s.curve = self.curve;
        s.freeze |= self.freeze;
        s.distribution = self.distribution;
        s.walk = self.walk;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct InteractSettings {
    /// 0 is the first oscillator alone.
    pub amount: f32,
    pub mode: Interaction,
    pub second: SecondOscillator,
}

/// What follows from the amount and the mode, for one sample of all voices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    /// Modulation depth.
    pub depth: f32,
    /// Share of the second oscillator in what is heard.
    pub mix: f32,
    /// Its frequency relative to the note.
    pub ratio: f32,
    /// How fast the modulation may move, as the coefficient of a one-pole low-pass.
    pub coefficient: f64,
    /// Target weights of FM, PM and phase distortion.
    pub mode: [f32; 3],
    pub kind: Interaction,
    /// 0..=1, not shaped.
    pub amount: f32,
    /// Makes up for what the two waves of Cross take from each other.
    pub gain: f32,
}
impl Link {
    /// None at an amount of 0: the second oscillator then doesn't run at all.
    pub fn new(s: &InteractSettings, sr: f32) -> Option<Self> {
        let x = s.amount.clamp(0., 1.);
        if x == 0. {
            return None;
        }
        // Slow, soft modulation at first; towards the end as fast as the waves themselves.
        let bandwidth = 60. * (16000f32 / 60.).powf(x);
        let osr = (sr * OVERSAMPLING as f32) as f64;
        // A slightly detuned unison, which FM and phase distortion leave past the middle.
        let far = ((x - 0.5) * 2.).clamp(0., 1.);
        let far = far * far * (3. - 2. * far);
        let (cents, reach, mode) = match s.mode {
            Interaction::Fm => (-3., 3.71f32, [1., 0., 0.]),
            Interaction::Pm => (5., 1., [0., 1., 0.]),
            Interaction::PhaseDistortion => (4., 2.37, [0., 0., 1.]),
            Interaction::Ring => (4., 2.76, [0.; 3]),
            Interaction::Sync => (0., 1., [0.; 3]),
            Interaction::Cross => (-4., 1.5, [0.; 3]),
            Interaction::Shared => (6., 1.5, [0.; 3]),
        };
        Some(Self {
            depth: x * x,
            mix: 0.2 * (x * 5.).min(1.),
            ratio: 2f32.powf(cents / 1200. + far * reach.log2()),
            coefficient: 1. - (-std::f64::consts::TAU * bandwidth as f64 / osr).exp(),
            mode,
            kind: s.mode,
            amount: x,
            gain: if s.mode == Interaction::Cross {
                10f32.powf((1.5 * x + 4.5 * x.powi(4)) / 20.)
            } else {
                1.
            },
        })
    }
}

/// What a link remembers between two samples.
#[derive(Clone, Copy, Default)]
struct Memory {
    /// Oscillator 2 on its way to oscillator 1.
    low: [f64; 2],
    /// Oscillator 1 on its way back to oscillator 2 (Cross).
    back: [f64; 2],
    /// Weights of FM, PM and phase distortion, on their way to the chosen mode.
    mode: [f32; 3],
}
/// Both oscillators as they were when the mode changed. They play on while they fade out.
#[derive(Clone)]
struct Leaving {
    oscillators: [Oscillator; 2],
    memory: Memory,
    link: Link,
}

#[derive(Clone)]
pub(crate) struct SecondVoice {
    pub oscillator: Oscillator,
    memory: Memory,
    /// The last one used.
    link: Link,
    leaving: Leaving,
    /// The share of `leaving` in what is heard: 1 to 0.
    fade: f32,
    running: bool,
}
impl SecondVoice {
    pub fn new(seed: u64) -> Self {
        let oscillator = Oscillator::new(seed ^ 0x71D629A38BEF405D);
        let silent = Link {
            depth: 0.,
            mix: 0.,
            ratio: 1.,
            coefficient: 0.,
            mode: [0.; 3],
            kind: Interaction::Fm,
            amount: 0.,
            gain: 1.,
        };
        Self {
            leaving: Leaving {
                oscillators: [oscillator.clone(), oscillator.clone()],
                memory: Memory::default(),
                link: silent,
            },
            oscillator,
            memory: Memory::default(),
            link: silent,
            fade: 0.,
            running: false,
        }
    }
    /// The first oscillator goes on alone.
    pub fn clear(&mut self, first: &mut Oscillator) {
        self.running = false;
        self.fade = 0.;
        first.let_go();
    }
    /// Get both oscillators ready for the mode of `link`.
    fn enter(&mut self, first: &mut Oscillator, link: &Link) {
        self.memory = Memory {
            mode: link.mode,
            ..Memory::default()
        };
        first.let_go();
        if link.kind == Interaction::Sync {
            // In step from the start, so that nothing jumps at a low amount.
            self.oscillator.go_to(first.phase);
        }
    }
    /// Take over `link`, and say which one to use now. A new mode waits until the last
    /// change has faded out.
    #[inline(always)]
    fn follow(&mut self, first: &mut Oscillator, link: &Link) -> Link {
        if !self.running {
            self.running = true;
            self.fade = 0.;
            self.enter(first, link);
        } else if self.link.kind != link.kind && (self.link.kind.own() || link.kind.own()) {
            if self.fade > 0. {
                return self.link;
            }
            self.change(first, link);
        }
        self.link = *link;
        *link
    }
    #[cold]
    fn change(&mut self, first: &mut Oscillator, link: &Link) {
        self.leaving.oscillators[0].clone_from(first);
        self.leaving.oscillators[1].clone_from(&self.oscillator);
        self.leaving.memory = self.memory;
        self.leaving.link = self.link;
        self.fade = 1.;
        first.go_to(first.phase);
        self.oscillator.go_to(self.oscillator.phase);
        self.enter(first, link);
    }
    #[inline]
    pub fn sample(
        &mut self,
        first: &mut Oscillator,
        hz: f32,
        sr: f32,
        s1: &Settings,
        s2: &Settings,
        link: &Link,
    ) -> [f32; OVERSAMPLING] {
        let link = self.follow(first, link);
        let second = &mut self.oscillator;
        let mut out = play([first, second], &mut self.memory, hz, sr, [s1, s2], &link);
        if self.fade > 0. {
            let Leaving {
                oscillators: [first, second],
                memory,
                link,
            } = &mut self.leaving;
            let old = play([first, second], memory, hz, sr, [s1, s2], link);
            let step = 1. / (CROSSFADE * sr * OVERSAMPLING as f32);
            for (out, old) in out.iter_mut().zip(old) {
                *out += (old - *out) * self.fade;
                self.fade = (self.fade - step).max(0.);
            }
        }
        out
    }

    /// Whether `render` would play the whole block in a mode of which several notes can go
    /// together. Gets the oscillators ready for it.
    pub fn can_wait(&mut self, first: &mut Oscillator, link: &Link) -> bool {
        if matches!(link.kind, Interaction::Ring | Interaction::Shared) {
            return false;
        }
        let now = self.follow(first, link);
        self.fade == 0. && (now.kind.own() || self.memory.mode == now.mode)
    }
    pub fn pair<'a>(
        &'a mut self,
        first: &'a mut Oscillator,
        hz: f32,
        settings: [&'a Settings; 2],
        link: &'a Link,
        out: &'a mut [f32],
    ) -> Pair<'a> {
        Pair {
            oscillators: [first, &mut self.oscillator],
            memory: &mut self.memory,
            hz,
            settings,
            link,
            out,
        }
    }
    /// `sample` for a whole block of at most `BLOCK` frames, at one pitch.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        first: &mut Oscillator,
        hz: f32,
        sr: f32,
        s1: &Settings,
        s2: &Settings,
        link: &Link,
        out: &mut [f32],
        groups: Groups,
    ) {
        for at in (0..out.len()).step_by(OVERSAMPLING) {
            let now = self.follow(first, link);
            // While one mode takes over from another, both play, sample by sample.
            if self.fade == 0. && (now.kind.own() || self.memory.mode == now.mode) {
                let pair = [first, &mut self.oscillator];
                let out = &mut out[at..];
                return play_block::<{ BLOCK * OVERSAMPLING }>(
                    pair,
                    &mut self.memory,
                    hz,
                    sr,
                    [s1, s2],
                    &now,
                    out,
                    groups,
                );
            }
            out[at..at + OVERSAMPLING].copy_from_slice(&self.sample(first, hz, sr, s1, s2, link));
        }
    }
}

/// Two oscillators in Cross, for one block.
pub(crate) struct Pair<'a> {
    oscillators: [&'a mut Oscillator; 2],
    memory: &'a mut Memory,
    hz: f32,
    settings: [&'a Settings; 2],
    link: &'a Link,
    out: &'a mut [f32],
}
impl Pair<'_> {
    fn crosses(&self) -> bool {
        self.link.kind == Interaction::Cross
    }
}
/// Several of them, the same as one after the other.
pub(crate) fn play_together<'a>(sr: f32, groups: Groups, pairs: impl Iterator<Item = Pair<'a>>) {
    let mut group: [Option<Pair>; NOTES] = [const { None }; NOTES];
    let mut count = 0;
    for (place, pair) in group.iter_mut().zip(pairs) {
        *place = Some(pair);
        count += 1;
    }
    if count == 0 {
        return;
    }
    let crosses = group.iter().flatten().all(Pair::crosses);
    let alike = crosses || !group.iter().flatten().any(Pair::crosses);
    let mut group = group.into_iter().flatten();
    if !alike {
        // While Cross comes or goes.
        for pair in group {
            together(sr, groups, pair.crosses(), &mut [pair]);
        }
        return;
    }
    let mut next = || group.next().unwrap();
    match count {
        1 => together(sr, groups, crosses, &mut [next()]),
        2 => together(sr, groups, crosses, &mut [next(), next()]),
        3 => together(sr, groups, crosses, &mut [next(), next(), next()]),
        _ => together(sr, groups, crosses, &mut [next(), next(), next(), next()]),
    }
}
fn together<const N: usize>(sr: f32, groups: Groups, crosses: bool, pairs: &mut [Pair; N]) {
    if crosses {
        cross_together(sr, pairs);
    } else if pairs.iter().all(|pair| pair.out.len() <= 8 * OVERSAMPLING) {
        // The short steps of `render_modulated`, with less to clear.
        modulate_together::<N, { 8 * OVERSAMPLING }>(sr, pairs, groups);
    } else {
        modulate_together::<N, { BLOCK * OVERSAMPLING }>(sr, pairs, groups);
    }
}
/// Each oscillator waits for the other one's last step, so the pairs take turns, step by step:
/// while one waits, the chip gets on with the others.
fn cross_together<const N: usize>(sr: f32, pairs: &mut [Pair; N]) {
    struct Way {
        cursors: [Cursor; 2],
        low: [[f64; 2]; 2],
        depth: f32,
        share: f32,
        hz2: f32,
        steps: [f32; 2],
        keep: f64,
    }
    let osr = sr * OVERSAMPLING as f32;
    let mut ways: [Way; N] = std::array::from_fn(|n| {
        let Pair {
            oscillators: [first, second],
            memory,
            hz,
            link,
            ..
        } = &pairs[n];
        let hz2 = (hz * link.ratio).clamp(0.001, osr * 0.45);
        Way {
            cursors: [Cursor::new(first), Cursor::new(second)],
            low: [memory.low, memory.back],
            depth: 1.7 * link.depth,
            share: 0.5 * (link.amount * 2.).min(1.),
            hz2,
            steps: [hz / osr, hz2 / osr].map(|step| step.clamp(0., 0.45)),
            keep: 1. - link.coefficient,
        }
    });
    let len = pairs.iter().map(|pair| pair.out.len()).max().unwrap_or(0);
    for t in 0..len {
        for (way, pair) in ways.iter_mut().zip(pairs.iter_mut()) {
            let Some(out) = pair.out.get_mut(t) else {
                continue;
            };
            let [first, second] = &mut pair.oscillators;
            let [s1, s2] = pair.settings;
            let (c, keep, depth) = (pair.link.coefficient, way.keep, way.depth);
            #[allow(clippy::manual_clamp)]
            let [m, back] = way.low.map(|low| low[1].max(-1.).min(1.) as f32);
            let [one, two] = &mut way.cursors;
            let [b, b_wave] = two.tick(second, way.hz2, way.steps[1], osr, s2, back * depth);
            let [a, a_wave] = one.tick(first, pair.hz, way.steps[0], osr, s1, m * depth);
            for (low, wave) in way.low.iter_mut().zip([b_wave, a_wave]) {
                let kept = low[0] * keep;
                // Written so that the new wave, which everything waits for, comes in last.
                low[1] = (low[1] * keep + c * kept) + c * c * wave as f64;
                low[0] = kept + c * wave as f64;
            }
            *out = (a + (b - a) * way.share) * pair.link.gain;
        }
    }
    for (way, pair) in ways.iter().zip(pairs) {
        for (cursor, oscillator) in way.cursors.iter().zip(&mut pair.oscillators) {
            cursor.store(oscillator);
        }
        [pair.memory.low, pair.memory.back] = way.low;
    }
}

/// FM, PM, phase distortion and Sync: oscillator 2, slowed down by a filter, moves oscillator 1.
/// In the filter every step waits for the last one, so several pairs share it.
fn modulate_together<const N: usize, const STEPS: usize>(
    sr: f32,
    pairs: &mut [Pair; N],
    groups: Groups,
) {
    let osr = sr * OVERSAMPLING as f32;
    let inv_osr = 1. / osr;
    let most = osr * 0.45;
    let mut b = [[0f32; STEPS]; N];
    let mut m = [[0f32; STEPS]; N];
    let mut begins = [0.; N];
    for (((pair, b), wave), begin) in pairs.iter_mut().zip(&mut b).zip(&mut m).zip(&mut begins) {
        let (hz, link, n) = (pair.hz, pair.link, pair.out.len());
        let sync = link.kind == Interaction::Sync;
        let hz2 = (hz * link.ratio).clamp(0.001, most);
        let hz2 = if sync { hz } else { hz2 };
        let second = &mut *pair.oscillators[1];
        *begin = second.phase;
        let (b, wave, s2) = (&mut b[..n], Some(&mut wave[..n]), pair.settings[1]);
        second.render_const_freq(hz2, inv_osr, osr, s2, b, wave, None, groups);
    }
    smooth(pairs, &mut m);
    for (((pair, b), m), begin) in pairs.iter_mut().zip(&b).zip(&mut m).zip(begins) {
        let Pair {
            oscillators: [first, _],
            hz,
            settings: [s1, _],
            link,
            out,
            ..
        } = pair;
        let (hz, n) = (*hz, out.len());
        let x = link.amount;
        let (b, m) = (&b[..n], &mut m[..n]);
        match link.kind {
            Interaction::Fm => {
                for m in m.iter_mut() {
                    *m = (hz * (1. + 2. * *m * link.depth)).clamp(0.001, most);
                }
                first.render_var_freq(m, inv_osr, osr, s1, out);
            }
            Interaction::Pm => {
                for m in m.iter_mut() {
                    *m = *m * link.depth * 0.5;
                }
                first.render_displaced::<STEPS>(hz.clamp(0.001, most), osr, s1, m, None, out);
            }
            Interaction::PhaseDistortion => {
                for m in m.iter_mut() {
                    // Below 1, so the phase never runs backwards.
                    *m = 0.98 * fast_tanh(2. * (*m * link.depth));
                }
                let still = [0f32; STEPS];
                first.render_displaced::<STEPS>(
                    hz.clamp(0.001, most),
                    osr,
                    s1,
                    &still,
                    Some(m),
                    out,
                );
            }
            _ => {
                // Two octaves and a half; oscillator 2's wave bends the speed on the way.
                let octaves = 2f32.powf(2.5 * x);
                for m in m.iter_mut() {
                    *m = (hz * (octaves * (1. + 0.6 * x * *m))).clamp(0.001, most);
                }
                // From one restart to the next.
                let step = (hz * inv_osr).clamp(0., 0.45);
                let (mut phase, mut from) = (begin, 0);
                for k in 0..n {
                    phase += step;
                    if phase >= 1. {
                        phase -= 1.;
                        first.render_var_freq(&m[from..=k], inv_osr, osr, s1, &mut out[from..=k]);
                        from = k + 1;
                        let ago = (phase / (hz * inv_osr)).clamp(0., 1.);
                        let was = first.corners.0[0];
                        first.sync(ago, m[k] * inv_osr, s1.curve);
                        out[k] += first.corners.0[0] - was;
                    }
                }
                first.render_var_freq(&m[from..], inv_osr, osr, s1, &mut out[from..]);
            }
        }
        for (out, b) in out.iter_mut().zip(b) {
            *out += (*b - *out) * link.mix;
        }
    }
}
/// Oscillator 2's waves on their way to oscillator 1, for a whole block, in place.
#[inline(always)]
fn smooth<const N: usize, const STEPS: usize>(
    pairs: &mut [Pair; N],
    waves: &mut [[f32; STEPS]; N],
) {
    let mut low = std::array::from_fn::<_, N, _>(|n| pairs[n].memory.low);
    let c = std::array::from_fn::<_, N, _>(|n| pairs[n].link.coefficient);
    let keep = c.map(|c| 1. - c);
    let mut step = |n: usize, x: &mut f32| {
        let [one, two] = &mut low[n];
        *one = *one * keep[n] + c[n] * *x as f64;
        *two = *two * keep[n] + c[n] * *one;
        *x = two.clamp(-1., 1.) as f32;
    };
    let shared = pairs.iter().map(|pair| pair.out.len()).min().unwrap_or(0);
    for t in 0..shared {
        for (n, wave) in waves.iter_mut().enumerate() {
            step(n, &mut wave[t]);
        }
    }
    // A note may end within the block.
    for (n, (pair, wave)) in pairs.iter().zip(waves).enumerate() {
        for x in &mut wave[shared..pair.out.len()] {
            step(n, x);
        }
    }
    for (pair, low) in pairs.iter_mut().zip(low) {
        pair.memory.low = low;
    }
}

/// One base-rate sample of the two oscillators and what they do to each other.
fn play(
    [first, second]: [&mut Oscillator; 2],
    memory: &mut Memory,
    hz: f32,
    sr: f32,
    [s1, s2]: [&Settings; 2],
    link: &Link,
) -> [f32; OVERSAMPLING] {
    if link.kind.own() || memory.mode == link.mode {
        let mut out = [0.; OVERSAMPLING];
        let pair = [first, second];
        play_block::<OVERSAMPLING>(pair, memory, hz, sr, [s1, s2], link, &mut out, Groups::Any);
        return out;
    }
    // FM, PM and phase distortion cross over in 10 ms.
    let slide = 1. / (0.01 * sr);
    for (weight, target) in memory.mode.iter_mut().zip(link.mode) {
        *weight += (target - *weight).clamp(-slide, slide);
    }
    let osr = sr * OVERSAMPLING as f32;
    let inv_osr = 1. / osr;
    let hz2 = (hz * link.ratio).clamp(0.001, osr * 0.45);
    let [fm, pm, pd] = memory.mode;
    let has_pd = pd != 0.;
    let has_pm = pm != 0.;
    let mut out = [0.; OVERSAMPLING];
    if !has_pm && !has_pd {
        for out in &mut out {
            let b = second.tick_plain(hz2, inv_osr, osr, s2);
            memory.low[0] += link.coefficient * (b.centered as f64 - memory.low[0]);
            memory.low[1] += link.coefficient * (memory.low[0] - memory.low[1]);
            let m = memory.low[1].clamp(-1., 1.) as f32 * link.depth;
            let frequency = (hz * (1. + 2. * m * fm)).clamp(0.001, osr * 0.45);
            let a = first.tick_plain(frequency, inv_osr, osr, s1);
            *out = a.audio + (b.audio - a.audio) * link.mix;
        }
    } else {
        for out in &mut out {
            let b = second.tick_plain(hz2, inv_osr, osr, s2);
            memory.low[0] += link.coefficient * (b.centered as f64 - memory.low[0]);
            memory.low[1] += link.coefficient * (memory.low[0] - memory.low[1]);
            let m = memory.low[1].clamp(-1., 1.) as f32 * link.depth;
            let frequency = (hz * (1. + 2. * m * fm)).clamp(0.001, osr * 0.45);
            let shift = Displacement {
                offset: m * 0.5 * pm,
                // Below 1, so the phase never runs backwards.
                warp: if has_pd {
                    0.98 * fast_tanh(2. * m * pd)
                } else {
                    0.
                },
            };
            let a = first.tick(frequency, osr, s1, shift);
            *out = a.audio + (b.audio - a.audio) * link.mix;
        }
    }
    out
}
/// Shared points: what oscillator 2 does to the next cycle of oscillator 1.
fn push(first: &mut Oscillator, second: &Oscillator, curve: f32, link: &Link) {
    let mut push = [[0f32; MAX_POINTS], [1f32; MAX_POINTS]];
    #[allow(clippy::needless_range_loop)]
    for i in 0..first.count {
        // Where oscillator 2 will be when oscillator 1 gets to this point.
        let phase = (second.phase + i as f32 / first.count as f32 * link.ratio).rem_euclid(1.);
        let v = second.peek(phase, curve);
        push[0][i] = 1.3 * link.amount * v;
        push[1][i] = 4f32.powf(link.amount * v);
    }
    first.push = Some(push);
}

/// The same for up to `STEPS` oversampled steps, while no weight is moving.
#[allow(clippy::too_many_arguments)]
fn play_block<const STEPS: usize>(
    [first, second]: [&mut Oscillator; 2],
    memory: &mut Memory,
    hz: f32,
    sr: f32,
    [s1, s2]: [&Settings; 2],
    link: &Link,
    out: &mut [f32],
    groups: Groups,
) {
    let osr = sr * OVERSAMPLING as f32;
    let inv_osr = 1. / osr;
    let most = osr * 0.45;
    let hz2 = (hz * link.ratio).clamp(0.001, most);
    let x = link.amount;
    let n = out.len();
    let mut b = [0f32; STEPS];
    let b = &mut b[..n];
    match link.kind {
        Interaction::Fm | Interaction::Pm | Interaction::PhaseDistortion | Interaction::Sync => {
            let pair = Pair {
                oscillators: [first, second],
                memory,
                hz,
                settings: [s1, s2],
                link,
                out,
            };
            modulate_together::<1, STEPS>(sr, &mut [pair], groups);
        }
        Interaction::Ring => {
            let (mut mean_a, mut mean_b) = ([0f32; STEPS], [0f32; STEPS]);
            second.render_const_freq(
                hz2,
                inv_osr,
                osr,
                s2,
                b,
                None,
                Some(&mut mean_b[..n]),
                groups,
            );
            first.render_const_freq(
                hz,
                inv_osr,
                osr,
                s1,
                out,
                None,
                Some(&mut mean_a[..n]),
                groups,
            );
            let wet = x * (2. - x);
            for (((out, b), a_mean), b_mean) in out.iter_mut().zip(b).zip(mean_a).zip(mean_b) {
                let ring = 1.9 * (*out - a_mean) * (*b - b_mean);
                *out += (ring - *out) * wet;
            }
        }
        Interaction::Cross => {
            let pair = Pair {
                oscillators: [first, second],
                memory,
                hz,
                settings: [s1, s2],
                link,
                out,
            };
            cross_together(sr, &mut [pair]);
        }
        Interaction::Shared => {
            let step = (hz * inv_osr).clamp(0., 0.45);
            let mut from = 0;
            while from < n {
                // Up to where the next cycle of oscillator 1 begins.
                let (mut to, mut phase, mut begins) = (from, first.phase, false);
                while to < n && !begins {
                    begins = phase + hz * inv_osr >= 1.;
                    phase += step;
                    to += 1;
                }
                second.render_const_freq(
                    hz2,
                    inv_osr,
                    osr,
                    s2,
                    &mut b[from..to],
                    None,
                    None,
                    groups.from(from),
                );
                if begins {
                    push(first, second, s2.curve, link);
                }
                first.render_const_freq(
                    hz,
                    inv_osr,
                    osr,
                    s1,
                    &mut out[from..to],
                    None,
                    None,
                    groups.from(from),
                );
                from = to;
            }
        }
    }
}
