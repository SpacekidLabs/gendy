//! The factory sounds.
use super::{Distribution, InteractSettings, Interaction, SecondOscillator, Settings};

pub const FACTORY_NAMES: [&str; 11] = [
    "First light",
    "Glass garden",
    "Fault lines",
    "Slow weather",
    "Copper wire",
    "Coupled Reeds",
    "Stochastic Brass",
    "Chaotic Metallic",
    "Organic Drift",
    "Broken Digital",
    "Living Oscillators",
];
#[allow(clippy::too_many_arguments)]
fn sound(
    amplitude: f32,
    time: f32,
    rate: f32,
    points: usize,
    curve: f32,
    tone: f32,
    attack: f32,
    release: f32,
    distribution: Distribution,
) -> Settings {
    Settings {
        amplitude,
        time,
        rate,
        points,
        curve,
        tone,
        attack,
        release,
        distribution,
        ..Settings::default()
    }
}
/// The first five use one oscillator, the others two.
pub fn factory_preset(index: usize) -> Settings {
    use Distribution::{Cauchy, Gaussian, Uniform};
    use Interaction::{Fm, PhaseDistortion, Pm};
    let mut s = match index {
        1 => sound(0.14, 0.12, 0.22, 16, 0.85, 10500., 0.008, 1.8, Gaussian),
        2 => sound(0.88, 0.76, 0.82, 7, 0.08, 4200., 0.004, 0.35, Cauchy),
        3 => sound(0.32, 0.4, 0.12, 18, 0.92, 2400., 1.2, 3.8, Gaussian),
        4 => sound(0.52, 0.28, 0.54, 5, 0.2, 8200., 0.006, 0.65, Uniform),
        5 => sound(0.18, 0.12, 0.18, 14, 0.8, 6500., 0.05, 0.5, Uniform),
        6 => sound(0.35, 0.22, 0.25, 7, 0.25, 6500., 0.04, 0.5, Uniform),
        7 => sound(0.6, 0.5, 0.65, 7, 0.15, 11000., 0.003, 0.8, Uniform),
        8 => sound(0.2, 0.25, 0.1, 18, 0.92, 4000., 0.5, 3., Uniform),
        9 => sound(0.85, 0.8, 0.9, 5, 0., 8000., 0.002, 0.25, Uniform),
        10 => sound(0.28, 0.22, 0.25, 12, 0.6, 6500., 0.1, 1.2, Uniform),
        _ => Settings::default(),
    };
    // The amounts give about the depths that the six had as Dual presets in 0.5.1.
    let (amount, mode, [amplitude, time, rate, curve], points) = match index {
        5 => (0.28, Pm, [0.16, 0.09, 0.15, 0.8], 10),
        6 => (0.42, Fm, [0.3, 0.2, 0.3, 0.4], 9),
        7 => (0.9, Fm, [0.55, 0.65, 0.75, 0.12], 9),
        8 => (0.19, Fm, [0.17, 0.26, 0.13, 0.9], 17),
        9 => (1., PhaseDistortion, [0.9, 0.85, 0.8, 0.], 4),
        10 => (0.16, Pm, [0.3, 0.23, 0.24, 0.65], 13),
        _ => return s,
    };
    s.interact = InteractSettings {
        amount,
        mode,
        second: SecondOscillator {
            amplitude,
            time,
            rate,
            points,
            curve,
            ..Default::default()
        },
    };
    s
}
