# Validation

What has been checked, and what hasn't. CI runs the automatic part on every push (`.github/workflows/ci.yml` and `pluginval.yml`).

## Automatic

- **Formatting, clippy (`-D warnings`) and the test suite.**
- **Optional layers.** Disabled or neutral Stochastic and Dual settings leave the original path unchanged. Zero Dual depth gives identical output in every mode, direction and bandwidth.
- **Stability.** Finite, bounded output under combined extreme settings and routing automation at 22.05, 44.1, 48 and 96 kHz with eight voices.
- **Clicks.** Restrike, legato, voice steal, mode switch and retrigger: the largest sample step at the event stays near the waveform's own, at 60 phases.
- **Aliasing.** An extreme frozen shape with straight segments: at C6 and C7, what isn't on a harmonic stays 70 dB below the harmonics (below 20 kHz, 48 kHz).
- **Behaviour.** Seeded evolution, freeze, sustain, mono priority, legato, glide timing, drive correlation at 0, 50 and 100%, mutation timing, and bandwidth mapping.
- **Identity.** The plugin IDs, bundle names and package names differ from 0.5.1's.
- **MTS-ESP.** `scripts/test-mts-integration.sh` connects the vendored client to a substitute runtime: global and per-channel tuning, note filtering, live retuning, bypass, disconnecting, several instances. The substitute exists only in the test process; an installed runtime or an active master is never touched.
- **pluginval** at strictness level 5 on the VST3: audio processing, automation, state and buses. The editor tests are skipped there; they last passed by hand on 0.5 (Apple Silicon, 2026-10-08).

## Not checked

- The CLAP in a CLAP host.
- Windows and Linux.
- The Steinberg VST3 validator.
- A specific MTS-ESP master running in a DAW.
- 0.5.1 and this version installed together in a DAW.
- Sound quality. The tests establish DSP behaviour and numerical stability, not how it sounds.

## Known limits

- Corners are band-limited, but modulation between the oscillators (FM, PM, phase distortion) still adds partials without a limit, so extreme depths at high pitches can alias.
- FM is positive-frequency linear FM, not through-zero.
- Dual correlation shares random steps. It uses equal-power weights, so with Gaussian or Cauchy distributions the measured correlation can differ from the control at intermediate settings.
- Random history isn't saved. Turning options off can't undo waveform history built up while they were on.
