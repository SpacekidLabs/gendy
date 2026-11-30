# Validation

What has been checked, and what hasn't. CI runs the automatic part on every push (`.github/workflows/ci.yml` and `pluginval.yml`).

## Automatic

- **Formatting, clippy (`-D warnings`) and the test suite.**
- **Legacy sound.** The five original factory presets match pre-0.3 float32 recordings sample for sample at 44.1, 48 and 96 kHz. The event sequence covers polyphony, voice stealing, sustain, bend, freeze, breakpoint changes, mono glide, tuned notes, drone and effect tails. The recordings are Apple Silicon floating-point output. See `crates/gendy-dsp/tests/fixtures`.
- **Optional layers.** Disabled or neutral Acoustic, Advanced and Dual settings leave the original path unchanged. Zero Dual depth gives identical output in every mode, direction and bandwidth.
- **Stability.** Finite, bounded output under combined extreme settings and routing automation at 22.05, 44.1, 48 and 96 kHz with eight voices.
- **Behaviour.** Seeded evolution, freeze, sustain, mono priority, legato, glide timing, drive correlation at 0, 50 and 100%, mutation timing, bandwidth mapping, and loading older host state.
- **MTS-ESP.** `scripts/test-mts-integration.sh` connects the vendored client to a substitute runtime: global and per-channel tuning, note filtering, live retuning, bypass, disconnecting, several instances. The substitute exists only in the test process; an installed runtime or an active master is never touched.
- **pluginval** at strictness level 5 on the VST3: audio processing, automation, state and buses. The editor tests are skipped there; they last passed by hand on 0.5 (Apple Silicon, 2026-10-08).

## Not checked

- The CLAP in a CLAP host.
- Windows and Linux.
- The Steinberg VST3 validator.
- A specific MTS-ESP master running in a DAW.
- Sound quality. The tests establish DSP behaviour and numerical stability, not how it sounds.

## Known limits

- The single oscillator runs at 4× with box averaging, and Dual at 8× with a fourth-order low-pass. Neither is fully band-limited, so aggressive shapes at high pitches can alias.
- FM is positive-frequency linear FM, not through-zero.
- Dual correlation shares random steps. It uses equal-power weights, so with Gaussian or Cauchy distributions the measured correlation can differ from the control at intermediate settings.
- Random history and effect tails aren't saved. Turning options off can't undo waveform history built up while they were on.
