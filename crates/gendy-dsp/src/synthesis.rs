use super::Distribution;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthesisSettings {
    pub enabled: bool,
    pub separate_distributions: bool,
    pub amplitude_distribution: Distribution,
    pub time_distribution: Distribution,
    pub amplitude_limit: f32,
    pub duration_min: f32,
    pub duration_max: f32,
    pub amplitude_step: f32,
    pub time_step: f32,
    pub amplitude_inertia: f32,
    pub time_inertia: f32,
    pub coupling: f32,
    pub update_probability: f32,
    pub freeze_amplitude: bool,
    pub freeze_time: bool,
    pub seed: u32,
    pub retrigger: bool,
    pub amplitude_bias: f32,
    pub time_bias: f32,
    pub sine_pull: f32,
    pub time_evolution: bool,
}
impl Default for SynthesisSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            separate_distributions: false,
            amplitude_distribution: Distribution::Uniform,
            time_distribution: Distribution::Uniform,
            amplitude_limit: 1.,
            duration_min: 0.25,
            duration_max: 2.,
            amplitude_step: 1.,
            time_step: 1.,
            amplitude_inertia: 0.,
            time_inertia: 0.,
            coupling: 0.,
            update_probability: 1.,
            freeze_amplitude: false,
            freeze_time: false,
            seed: 1,
            retrigger: false,
            amplitude_bias: 0.,
            time_bias: 0.,
            sine_pull: 0.,
            time_evolution: false,
        }
    }
}
