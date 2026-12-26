//! A new sound by chance, within ranges that stay usable.
use super::{
    Barrier, Distribution, InteractSettings, Interaction, Rng, SecondOscillator, Settings, Shape,
    MAX_POINTS,
};

/// Numbers by chance, the same ones for the same seed.
pub struct Dice(Rng);
impl Dice {
    pub fn new(seed: u64) -> Self {
        let mut d = Self(Rng((seed ^ 0x9e3779b97f4a7c15)
            .wrapping_mul(0xA71391F281CA39)
            .max(1)));
        for _ in 0..16 {
            d.0.next();
        }
        d
    }
    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.0.next()
    }
    /// Even in octaves.
    pub fn ratio(&mut self, low: f32, high: f32) -> f32 {
        low * (high / low).powf(self.0.next())
    }
    pub fn chance(&mut self, probability: f32) -> bool {
        self.0.next() < probability
    }
    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[((self.0.next() * from.len() as f32) as usize).min(from.len() - 1)]
    }
    fn points(&mut self) -> usize {
        (self.ratio(3., MAX_POINTS as f32 + 1.) as usize).min(MAX_POINTS)
    }
    fn drive(&mut self) -> Distribution {
        self.pick(&[
            Distribution::Uniform,
            Distribution::Gaussian,
            Distribution::Cauchy,
            Distribution::Logistic,
            Distribution::Henon,
        ])
    }
}
/// The detailed stochastic controls stay neutral, and the playing settings at their
/// defaults: the caller keeps its own.
pub fn random_sound(seed: u64) -> Settings {
    let mut d = Dice::new(seed);
    let mut s = Settings {
        amplitude: d.ratio(0.04, 0.9),
        time: d.ratio(0.04, 0.9),
        rate: d.between(0.08, 0.85),
        points: d.points(),
        curve: d.between(0., 1.),
        tone: d.ratio(1500., 13000.),
        width: d.between(0.3, 1.),
        attack: if d.chance(0.75) {
            d.ratio(0.002, 0.08)
        } else {
            d.ratio(0.08, 0.8)
        },
        release: d.ratio(0.1, 4.),
        distribution: d.drive(),
        barrier: d.pick(&[
            Barrier::Reflect,
            Barrier::Reflect,
            Barrier::Wrap,
            Barrier::Fold,
        ]),
        shape: d.pick(&Shape::ALL),
        ..Settings::default()
    };
    if d.chance(0.5) {
        s.interact = InteractSettings {
            amount: d.between(0.08, 0.95),
            mode: d.pick(&[
                Interaction::Fm,
                Interaction::Pm,
                Interaction::PhaseDistortion,
            ]),
            second: SecondOscillator {
                amplitude: d.ratio(0.04, 0.9),
                time: d.ratio(0.04, 0.9),
                rate: d.between(0.08, 0.85),
                points: d.points(),
                curve: d.between(0., 1.),
                distribution: d.drive(),
                ..Default::default()
            },
        };
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Engine;

    /// Level of a held note after its attack, and the peak, in dB at the default output.
    fn level(s: &Settings, note: u8) -> (f32, f32) {
        let mut e = Engine::new(48000.);
        e.restart_shapes(s.shape, s.points);
        e.note_on(0, note, 0.8);
        for _ in 0..(s.attack * 48000.) as usize + 4800 {
            e.sample(s);
        }
        let (mut energy, mut peak) = (0., 0f32);
        for _ in 0..36000 {
            let x = e.sample(s)[0];
            assert!(x.is_finite());
            energy += x * x / 36000.;
            peak = peak.max(x.abs());
        }
        (10. * energy.log10(), 20. * peak.log10())
    }
    #[test]
    fn most_random_sounds_are_audible_and_none_is_painfully_loud() {
        let default = level(&Settings::default(), 60).0;
        let (mut usable, mut total, mut loudest) = (0, 0, -99f32);
        for seed in 0..150 {
            let s = random_sound(seed);
            for note in [36, 60] {
                let (rms, peak) = level(&s, note);
                loudest = loudest.max(rms);
                assert!(rms < default + 9., "{seed}: {rms} against {default}");
                assert!(peak < -3., "{seed}: {peak}");
                total += 1;
                usable += usize::from(rms > default - 15.);
            }
        }
        println!("default {default:.1} dB, loudest {loudest:.1} dB, {usable} of {total} usable");
        assert!(usable * 100 >= total * 95, "{usable} of {total}");
    }
    #[test]
    fn random_sounds_differ_and_stay_in_range() {
        let mut seen = [[false; 6]; 3];
        for seed in 0..500 {
            let s = random_sound(seed);
            let t = random_sound(seed + 1);
            assert_ne!(s.amplitude, t.amplitude);
            assert_eq!(s.amplitude, random_sound(seed).amplitude);
            assert!((3..=24).contains(&s.points) && (3..=24).contains(&s.interact.second.points));
            assert!((0. ..=1.).contains(&s.interact.amount) && !s.freeze);
            assert_eq!(s.gain, Settings::default().gain);
            seen[0][Shape::ALL.iter().position(|x| *x == s.shape).unwrap()] = true;
            seen[1][s.distribution as usize] = true;
            seen[2][s.barrier as usize] = true;
        }
        assert!(seen[0].iter().all(|x| *x));
        assert!(seen[1][..5].iter().all(|x| *x));
        assert!(seen[2][..3].iter().all(|x| *x));
    }
}
