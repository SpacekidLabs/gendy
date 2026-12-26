//! Whole blocks of the oscillators at once: what a voice needs from one step to the next stays
//! in registers until a breakpoint, a new cycle or a declick comes along.
use super::four::Four;
use super::{fast_sin_tau, Displacement, Oscillator, Settings, OVERSAMPLING, TAU};

/// An oscillator between two breakpoints of its old and its new shape.
pub(crate) struct Cursor {
    pub phase: f32,
    displacement: f32,
    /// Whole cycles between the read position and the shape.
    turn: f32,
    /// How far the read position can go without meeting a breakpoint.
    low: f32,
    high: f32,
    old: Segment,
    new: Segment,
    corners: [f32; 4],
    last: f32,
    mean: f32,
    mean_step: f32,
}
#[derive(Clone, Copy)]
struct Segment {
    edge: f32,
    inv_width: f32,
    height: f32,
    step: f32,
}
#[allow(clippy::manual_clamp)]
impl Segment {
    #[inline(always)]
    fn read(&self, position: f32, curve: f32) -> f32 {
        // `max` and `min` where `clamp` would do: in Cross everything waits for this.
        let t = ((position - self.edge) * self.inv_width).max(0.).min(1.);
        let t = t + (t * t * (3. - 2. * t) - t) * curve;
        self.height + self.step * t
    }
    /// `read` for four positions.
    #[inline(always)]
    fn read_four(&self, positions: Four, curve: Four) -> Four {
        let t = ((positions - Four::all(self.edge)) * Four::all(self.inv_width)).unit();
        let t = t + (t * t * (Four::all(3.) - Four::all(2.) * t) - t) * curve;
        Four::all(self.height) + Four::all(self.step) * t
    }
}
#[allow(clippy::manual_clamp)]
impl Cursor {
    #[inline(always)]
    pub fn new(o: &Oscillator) -> Self {
        let [i, j] = o.segments;
        let from = o.phase + o.displacement;
        let turn = from.floor();
        let low = o.old_edges[i].max(o.edges[j]);
        let mut high = o.old_edges[i + 1].min(o.edges[j + 1]);
        // A declick runs, or the position was moved by hand: one step the long way.
        if o.glue || o.jump != 0. || !(low..high).contains(&(from - turn)) {
            high = f32::NEG_INFINITY;
        }
        Self {
            phase: o.phase,
            displacement: o.displacement,
            turn,
            low,
            high,
            old: Segment {
                edge: o.old_edges[i],
                inv_width: o.old_inv_widths[i],
                height: o.old_amp_ext[i],
                step: o.old_amp_diff[i],
            },
            new: Segment {
                edge: o.edges[j],
                inv_width: o.inv_widths[j],
                height: o.amp_ext[j],
                step: o.amp_diff[j],
            },
            corners: o.corners.0,
            last: o.last,
            mean: o.old_mean,
            mean_step: o.mean - o.old_mean,
        }
    }
    #[inline(always)]
    pub fn store(&self, o: &mut Oscillator) {
        o.phase = self.phase;
        o.displacement = self.displacement;
        o.corners.0 = self.corners;
        o.last = self.last;
    }
    /// The same as `Oscillator::tick`. Returns the sound, and the modulator.
    #[inline(always)]
    pub fn tick(
        &mut self,
        o: &mut Oscillator,
        frequency: f32,
        dt: f32,
        sr: f32,
        settings: &Settings,
        offset: f32,
    ) -> [f32; 2] {
        let phase = self.phase + dt;
        let position = phase + offset - self.turn;
        if phase < 1. && position >= self.low && position < self.high {
            let a = self.old.read(position, settings.curve);
            let b = self.new.read(position, settings.curve);
            let value = a + (b - a) * phase;
            let mean = self.mean + self.mean_step * phase;
            self.phase = phase;
            self.displacement = offset;
            self.last = value;
            let [_, c1, c2, c3] = self.corners;
            self.corners = [c1, c2, c3 + value, 0.];
            return [c1, ((value - mean) * 0.5).max(-1.).min(1.)];
        }
        self.slow(
            o,
            frequency,
            sr,
            settings,
            Displacement { offset, warp: 0. },
        )
    }
    #[inline(never)]
    fn slow(
        &mut self,
        o: &mut Oscillator,
        frequency: f32,
        sr: f32,
        settings: &Settings,
        shift: Displacement,
    ) -> [f32; 2] {
        self.store(o);
        let sample = o.tick(frequency, sr, settings, shift);
        *self = Self::new(o);
        [sample.audio, sample.centered]
    }
}
impl Oscillator {
    /// `tick_plain` for whole output samples at one frequency, bit for bit. `at` says with which
    /// settings and ceiling each of them is played.
    #[inline]
    pub(crate) fn render_plain<'a>(
        &mut self,
        frequency: f32,
        sr: f32,
        at: impl Fn(usize) -> (&'a Settings, f32),
        out: &mut [f32],
    ) {
        let inv_sr = 1. / sr;
        let dt = (frequency * inv_sr).clamp(0., 0.45);
        let mut c = Cursor::new(self);
        for (f, out) in out.chunks_exact_mut(OVERSAMPLING).enumerate() {
            let settings = at(f).0;
            let p0 = c.phase + dt;
            let p1 = p0 + dt;
            let p2 = p1 + dt;
            let p3 = p2 + dt;
            if p3 < c.high && p3 < 1. && c.displacement == 0. {
                let phases = Four::new([p0, p1, p2, p3]);
                let curve = Four::all(settings.curve);
                let a = c.old.read_four(phases, curve);
                let b = c.new.read_four(phases, curve);
                let v = (a + (b - a) * phases).array();
                let [_, c1, c2, c3] = c.corners;
                out.copy_from_slice(&[c1, c2, c3 + v[0], v[1]]);
                c.corners = [v[1], v[2], v[3], 0.];
                c.last = v[3];
                c.phase = p3;
            } else {
                c.store(self);
                self.ceiling = at(f).1;
                for x in out {
                    *x = self.tick_plain(frequency, inv_sr, sr, settings).audio;
                }
                c = Cursor::new(self);
            }
        }
        c.store(self);
    }
    /// `tick` for up to `STEPS` steps at one frequency. `offsets` and `warps` move the read position.
    pub(crate) fn render_displaced<const STEPS: usize>(
        &mut self,
        frequency: f32,
        sr: f32,
        settings: &Settings,
        offsets: &[f32],
        warps: Option<&[f32]>,
        out: &mut [f32],
    ) {
        let len = out.len();
        let dt = (frequency / sr).clamp(0., 0.45);
        // Where the carrier will be is known beforehand, so the warps go four at a time.
        let mut phases = [0f32; STEPS];
        let mut phase = self.phase;
        // Four without a new cycle need no look at every single one: that look is what takes time.
        for four in phases[..len].chunks_mut(4) {
            let one = phase + dt;
            let two = one + dt;
            let three = two + dt;
            let last = three + dt;
            if let (true, [a, b, c, d]) = (last < 1., &mut *four) {
                (*a, *b, *c, *d) = (one, two, three, last);
                phase = last;
                continue;
            }
            for p in four {
                phase += dt;
                if phase >= 1. {
                    phase -= 1.;
                }
                *p = phase;
            }
        }
        let mut warped = [0f32; STEPS];
        let mut shifts = &offsets[..len];
        if let Some(warps) = warps {
            warped[..len].copy_from_slice(shifts);
            for ((shift, warp), phase) in warped[..len].iter_mut().zip(warps).zip(&phases) {
                *shift += warp * fast_sin_tau(*phase) * (1. / TAU);
            }
            shifts = &warped[..len];
        }
        let curve = settings.curve;
        let mut c = Cursor::new(self);
        let mut k = 0;
        while k < len {
            if k + 4 <= len && 4. * dt < 1. && phases[k + 3] >= c.phase {
                let (now, shift) = (Four::of(&phases[k..]), Four::of(&shifts[k..]));
                let at = now + shift - Four::all(c.turn);
                if at.within(c.low, c.high) {
                    let curve = Four::all(curve);
                    let a = c.old.read_four(at, curve);
                    let b = c.new.read_four(at, curve);
                    let values = (a + (b - a) * now).array();
                    let [_, c1, c2, c3] = c.corners;
                    out[k..k + 4].copy_from_slice(&[c1, c2, c3 + values[0], values[1]]);
                    c.corners = [values[1], values[2], values[3], 0.];
                    c.last = values[3];
                    c.phase = phases[k + 3];
                    c.displacement = shifts[k + 3];
                    k += 4;
                    continue;
                }
            }
            let position = phases[k] + shifts[k] - c.turn;
            if c.phase + dt < 1. && position >= c.low && position < c.high {
                let a = c.old.read(position, curve);
                let b = c.new.read(position, curve);
                let value = a + (b - a) * phases[k];
                let [_, c1, c2, c3] = c.corners;
                out[k] = c1;
                c.corners = [c1, c2, c3 + value, 0.];
                c.last = value;
                c.phase = phases[k];
                c.displacement = shifts[k];
            } else {
                let shift = Displacement {
                    offset: offsets[k],
                    warp: warps.map_or(0., |warps| warps[k]),
                };
                out[k] = c.slow(self, frequency, sr, settings, shift)[0];
            }
            k += 1;
        }
        c.store(self);
    }
}
