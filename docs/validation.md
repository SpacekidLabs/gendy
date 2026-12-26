# Validation

What has been checked, and what hasn't. CI runs the automatic part on every push (`.github/workflows/ci.yml` and `pluginval.yml`).

## Automatic

- **Formatting, clippy (`-D warnings`) and the test suite.**
- **Optional layers.** Neutral macros (Smoothness 0%, Range 100%) leave the sound unchanged, and at an Interact amount of 0 the second oscillator doesn't run. Moving the amount or the mode doesn't click.
- **Stability.** Finite, bounded output under combined extreme settings and routing automation at 22.05, 44.1, 48 and 96 kHz with every voice playing.
- **Clicks.** Restrike, legato, voice steal, mode switch and retrigger: the largest sample step at the event stays near the waveform's own, at 60 phases.
- **Aliasing.** An extreme frozen shape with straight segments: at C6 and C7, what isn't on a harmonic stays 70 dB below the harmonics (below 20 kHz, 48 kHz).
- **Behaviour.** Seeded evolution, freeze, sustain, mono priority, legato, glide timing, mutation timing.
- **Presets.** Saving, loading, renaming, deleting and sharing, in temporary folders; files from other versions and broken files; one host gesture per parameter.
- **Randomise.** 150 random sounds at two pitches: level within 15 dB below and 9 dB above the default sound, peaks below -3 dB. Back restores the stored values bit for bit. With MOD and FX ticked in the die's menu: 240 rolls (72 of them in the test) stay within 15 dB below and 9 dB above the same sound without them, peaks below -3 dB; without ticks the roll is bit for bit what it was.
- **Identity.** The plugin IDs, bundle names and package names differ from 0.5.1's.
- **MTS-ESP.** `scripts/test-mts-integration.sh` connects the vendored client to a substitute runtime: global and per-channel tuning, note filtering, live retuning, bypass, disconnecting, several instances. The substitute exists only in the test process; an installed runtime or an active master is never touched.
- **Voices.** Sixteen notes sound at once and the seventeenth takes the oldest. With up to eight notes the factory sounds were the same, bit for bit, as in 1.2.2, until the block renderers (`src/render.rs`): rounding now differs, by at most -121 dB over 60 rolls of the dice and every Interact mode at three amounts.
- **CPU.** `cargo run --release --example mode_cpu` and `play_cpu` in `crates/gendy-dsp`, and `--example fx_cpu` for the FX page. Speed pass of 2026-12-26, on an Apple Silicon Mac, % of a core before and after: 8 notes 0.75 to 0.54, with a knob moving 1.73 to 0.80, all five effects with one note 3.22 to 2.84 and in silence 2.81 to 1.22. Cross went to half and SPRING A and B to about a fifth of what they cost.
- **The same sound after the speed pass,** compared bit for bit with the version before it: 1760 engine cases (every Interact mode, knobs moving, MOD routes and modes switching while notes sound, stolen voices, mono, drone, 44.1 to 192 kHz, odd block sizes), 858 effect cases, 92 with a long silence, and 45 random performances through the built AU. A third of the engine cases and all 858 effect cases were also compared on Intel (Rosetta). The one difference: an effect falls asleep once it is below 1e-34 (-680 dB), so the very end of a tail is 0 there.
- **Projects from 1.2.2.** 48 random projects saved by the released 1.2.2 AU and opened in this version: the same sound to -68 dB or better (median -109 dB) with up to eight notes, while automation goes through the three Interact modes of 1.2.2. With more than eight, notes that 1.2.2 cut off ring on.
- **Dice, presets and Undo** send the host only the parameters that change: about 20 of 187.
- **Window.** New instances open at the last size, saved sessions at their own. Redraws are planned by `vendor/egui-baseview/src/pace.rs`; measured on an Apple Silicon Mac against 1.2.2 (2026-12-26): at rest 2 pictures and 31 million instructions a second instead of 67 and 380 million, while notes play 33 and 203 million instead of 67 and 380 million. Since then shapes that stand still keep their triangles: 33 and 125 million while notes play.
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
- Random history isn't saved. Turning options off can't undo waveform history built up while they were on.
