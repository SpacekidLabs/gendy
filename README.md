# GENDY

**A living waveform instrument.** A Rust VST3 / CLAP synthesizer inspired by Iannis Xenakis's dynamic stochastic synthesis. Pastel instrument panels, bold ink outlines, and a waveform you can watch becoming something else.

![GENDY v0.5.1 Play page, with waveform display, mutation field, and character knobs](docs/screenshots/gendy-play.png)

## New in 0.5.1

Dual and Advanced now use the same rotary knobs, mint/coral accents, cards, and
segmented controls as Play. Acoustic is organized into Body / Impact, Touch /
Texture, and Motion / Keys; Pitch has a contour preview; each oscillator's
stochastic controls have Random Walks and Limits / Behavior pages. Dual separates
Cross-modulation from Oscillators. Every page fits without scrolling.

The editor now forwards musical QWERTY keys to its parent DAW while controls have
mouse focus. Text entry still captures typing, and navigation keys remain available
to focused menus. A held key's release follows the same route as its press. Your
DAW's computer MIDI keyboard must be enabled. The synth itself does not synthesize
notes from keyboard letters in standalone mode.

## New in 0.5

**DUAL** adds a second independent GENDY oscillator and directional linear FM, PM,
and continuous phase distortion. Dual starts off; the original single-oscillator
sound and old sessions retain the original signal path. Enable **Dual oscillators**
in the Dual tab, or select one of six new factory presets: Coupled Reeds, Stochastic
Brass, Chaotic Metallic, Organic Drift, Broken Digital, and Living Oscillators.

Both oscillators follow the same microtuned note, glide, pitch bend, and pitch
envelope before their independent ratios and fine tuning. Each has its own level,
breakpoints, amplitude/time drift, evolution, interpolation, probability, and freeze.
**Advanced** has separate pages for their complete stochastic controls. Acoustic
layers, body resonances, Tone, Space, and the original performance controls remain
available. Global Freeze holds both oscillators.

Choose **Mode**, **Direction**, and **Depth**. Set **Mix to oscillator 2** to 0% with
2 > 1 routing to hear oscillator 1 while oscillator 2 only modulates it. Levels affect
the output mixer, not modulation. Modulation bandwidth uses a true logarithmic
0.1 Hz–18 kHz range, with a smoothed two-pole low-pass. Narrow settings suppress
rapid modulation; they do not convert the modulator into an LFO or normalize its level.

Amplitude and time **Correlation** separately combine common and independent
random driving values. 0% is independent; 100% supplies the same uniform drive
sequence, indexed by mutation number and breakpoint, at each oscillator's own
update rate. Different settings can still produce different waveforms. Partial
correlation uses equal-power weights; the measured correlation matches the control
for uniform independent steps. Gaussian/Cauchy independent distributions have
different variances, so the numerical correlation may differ at intermediate settings.
This shares random steps, never crossfades audio. Each oscillator retains its own
waveform, random generator, and mutation history.

FM uses bipolar, analytically DC-corrected modulation and linear frequency
excursions, clamped to positive frequencies at extreme depths (not through-zero FM).
PM displaces interpolated phase reads without changing the carrier clock.
Phase distortion uses a continuous, monotonic sinusoidal phase warp. Routing is
strictly one-way, with no feedback. The dual path runs at 8× sample rate with a
fourth-order low-pass before downsampling; extreme shapes can still alias. Zero
depth removes modulation but retains the dual mixer and its antialias filter.
Dual off uses the original 4× path; disabling it cannot undo waveform history
accumulated while playing. All new parameters are saved and automatable.

## New in 0.4

**ACOUSTIC ON/OFF** is now a direct toggle. First use loads a subtle blend; later
clicks bypass and restore your adjustments. Open **ADVANCED** for the Acoustic,
Pitch envelope, and Stochastic synthesis pages. The new sections have independent
enable switches and default to bypass.

The pitch envelope has bipolar semitone depth, attack, decay, sustain, release,
decay curve, velocity response, and optional legato retrigger. It offsets the tuned
note rather than changing the tuning table. Zero sustain returns to the tuned pitch.

The stochastic page exposes separate amplitude/time distributions, step scales,
reflecting boundaries, bias, inertia, coupling, sine attraction, mutation probability,
independent freezes, pitch compensation, and seed/retrigger controls. The original
Mutation field, Evolution, Points, Roundness, and Probability controls still apply.
Factory presets reset all optional sections. Existing v0.3 Acoustic settings and
older host state remain compatible. The one-click blend includes tiny pitch drift
and key detuning; both can be set to zero in Advanced for exact tuning.

## New in 0.3

An optional **Acoustic** panel adds envelopes, body resonances, transient texture,
key and velocity response, drift, coloration, and pitch-independent evolution.
Everything starts bypassed, preserving the original sound.

## New in 0.2

**MTS-ESP microtuning**, **Mono mode**, and **Glide**. The original host parameter IDs and plugin IDs are unchanged; old sessions default to Poly, Glide off, and MTS-ESP enabled (12-TET if no master is present).

## Play

Built bundles are in `target/bundled/`:

- **GENDY.vst3** — stereo MIDI instrument for VST3 hosts.
- **GENDY.clap** — stereo MIDI instrument for CLAP hosts.
- **GENDY.app** — standalone macOS instrument.

Open the app and hold **HOLD TO PLAY**, or enable **DRONE**. Choose its pitch beside the drone button. In a DAW, load GENDY on an instrument track and send MIDI notes. Eight MIDI voices plus an independent drone; sustain (CC64), channel pitch bend (±2 semitones), all notes off (CC123), and all sound off (CC120) are supported.

Drag the **mutation field**: right increases segment-duration drift; up increases amplitude drift. Start near the lower left and move slowly toward the upper right. **Freeze** stops the random walk at its current shape. Release Freeze to let it evolve again.

- **Evolution** controls how far the waveform walks each cycle.
- **Points** chooses 3–24 breakpoints. Changes are applied at the next cycle boundary.
- **Roundness** moves from straight segments to smooth interpolation.
- **Tone** softens the sound with a two-pole low-pass filter.
- **Space** adds a dark, cross-fed stereo echo.
- **Attack / Release** shape each note. Release is the time to fade by 60 dB.
- **Width** spreads MIDI voices across the stereo field. The dry drone is centered.
- **Output** sets the final level before a soft saturation stage.

Drag knobs vertically or horizontally, or scroll over them; hold Shift for fine control; double-click to reset. All sound controls are automatable and saved in host state. Transpose (±24 semitones) is also available through the host's parameter list. The factory menu retains five original starting points: First light, Glass garden, Fault lines, Slow weather, and Copper wire. Loading a starting point preserves your output level, transpose, and drone performance controls.

**Uniform** makes evenly spread random steps. **Gaussian** is a bounded, bell-shaped approximation made from four uniform draws. **Cauchy** uses a truncated heavy-tailed distribution for occasional larger moves.

## Microtuning and mono playing

**MTS-ESP** is on by default. Load an MTS-ESP master in your DAW and GENDY follows its tuning automatically. The top-right indicator shows **LINKED** when connected, **WAITING** when enabled without a master, or **12-TET** when bypassed. Without a master, tuning falls back to A4 = 440 Hz equal temperament. If the MTS-ESP runtime was installed after launching the host, restart the host so the official client can load it.

Tuning is queried at note-on and once per audio block for active notes, release tails, and held keys. Per-channel tuning tables and unmapped keys are respected. Live map changes release unmapped notes. The drone and Hold to Play use MIDI channel 1 (API channel 0). Pitch bend and Transpose remain relative 12-TET semitone offsets on top of the tuned frequency. This is MTS-ESP client support; direct Scala-file loading and MIDI Tuning Standard SysEx input are not implemented.

Choose **MONO** for one MIDI voice with last-note priority. Overlapping notes are legato: the envelope continues, and releasing the newest note returns to the most recent key still held or sustained. Releasing the sustain pedal removes pedal-held notes and returns to any remaining physical key. Switching Mono/Poly rebuilds the held notes, including their current tuning.

**Glide** runs from Off to 2000 ms and is linear in pitch (logarithmic in frequency), including between microtonal notes. The first note after silence starts at its tuned pitch; a new note while the voice is still active glides from its current pitch. Changing the time takes effect on the next pitch target; setting Off ends an in-progress glide. Glide also applies to drone pitch changes in Mono mode. Poly mode has no portamento, and the independent drone can still sound alongside the mono MIDI voice.

The Mono, Glide, and MTS-ESP controls are automated and saved by the host. Factory sound selection preserves all three performance settings.

The official [ODDSound MTS-ESP client](https://github.com/ODDSound/MTS-ESP) is vendored at a fixed revision under `vendor/mts-esp`; its system runtime is dynamically loaded, not bundled. ODDSound's [MTS-ESP Mini](https://oddsound.com/mtsespmini.php) is a free compatible master.

## Optional acoustic controls (v0.3)

Open **ADVANCED**, then **Acoustic**. The original parameter IDs, ranges,
and defaults remain unchanged. **Acoustic** is off by default. Its toggle loads the subtle blend when no layers
are configured; custom settings are retained across off/on clicks. All 29 new parameters
are automatable and saved in host state.

- **Envelope and impact:** optional Decay/Sustain after the existing Attack,
  a separate Strike layer, and transient-only Drive. Enable the envelope and lower
  Sustain for notes that decay while held.
- **Instrument body:** six short resonances with Mix, Size, and Body damping.
  Spectral damping darkens the source with time and shortens higher resonances.
  Box tone adds gentle irregular EQ. The original Space echo remains separate.
- **Key tracking:** per-voice brightness, level, and decay/release tracking use
  actual tuned frequency, with middle C as the reference. Tone stays in its original
  position as a final shared filter; optional brightness filters precede it.
- **Playing dynamics:** independent velocity amounts for brightness, strike, and
  mutation. Legato texture adds a short noise puff on overlapping mono notes.
- **Transient texture:** three filtered onset puffs with brightness, timing, and
  per-hit variation. Negative timing delays the pitched onset by up to 20 ms so
  noise precedes it; positive timing delays only noise. Zero Transient noise
  introduces no onset delay.
- **Slow movement:** smooth per-voice pitch, Tone, and Roundness drift with a
  rate control. Pitch drift is measured in cents and is separate from mutation.
- **Key identity:** deterministic note-seeded timbre and optional cents detuning.
  Key detuning and Pitch drift default to zero, preserving MTS-ESP tuning targets.
  Pitch-independent evolution compensates per-cycle random-walk step size for
  frequency, approximately equalizing variation per second; it is not a fixed-rate LFO.

Zero amounts bypass their layers; envelope and evolution have explicit switches.
The master bypass retains settings. **Reset / off** restores all new
defaults and disables the master. Loading an original factory starting point also
resets the optional controls. Older host states explicitly receive neutral defaults
for missing options, including when loaded into a previously edited instance.
Random history and effect tails remain unserialized, as in the original engine.

Regression tests compare all five original factory sounds sample for sample against
pre-change recordings at 44.1, 48, and 96 kHz, including MIDI, mono glide, tuning,
freeze, drone, and effect tails. This verifies unchanged sound with options bypassed;
bypassing mutation or pitch options after using them cannot undo accumulated waveform
history.

Render an optional-engine demo with:

```sh
cargo run --release -p gendy-dsp --example render -- artifacts/gendy-acoustic-demo.wav --acoustic
```

See the [v0.3 validation report](artifacts/VALIDATION-v0.3.md),
[VST3 log](artifacts/pluginval-v0.3.txt), and
[optional-engine demo](artifacts/gendy-acoustic-demo.wav).

## Install on macOS


Copy `target/bundled/GENDY.vst3` into `~/Library/Audio/Plug-Ins/VST3/`, and optionally `GENDY.clap` into `~/Library/Audio/Plug-Ins/CLAP/`. Copy `GENDY.app` anywhere convenient, then rescan plugins in your DAW. `scripts/install-macos.sh` performs these copies and refuses to overwrite an existing installation unless passed `--replace`.

The local build targets **Apple Silicon**. Intel Macs, Windows, and Linux need their own builds. The app and bundles are locally ad-hoc signed, not notarized for public distribution. Logic requires Audio Units, which this project does not export.

## Build

Requires stable Rust and the platform's audio/windowing build dependencies. On macOS, install Xcode Command Line Tools. Dependencies are pinned by `Cargo.lock`; NIH-plug is pinned to a specific Git revision.

```sh
cargo xtask bundle gendy --release --locked
cargo test --workspace --locked
scripts/test-mts-integration.sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --release -p gendy-dsp --example render -- artifacts/gendy-demo.wav
```

`cargo run --release --bin gendy -- --help` lists standalone audio-device and MIDI-port options. The standalone wrapper selects CoreAudio on macOS; use its CLI options to choose a specific device or MIDI input.

## Validation

See [the 0.2 validation report](artifacts/VALIDATION-v0.2.md) and [VST3 log](artifacts/pluginval-v0.2.txt). The test suite now covers mono priority, legato, microtonal glide timing, live retuning, mapping filters, sustain, and mode changes. The isolated MTS integration test substitutes a test runtime in its own process; it never changes the installed runtime or an active master. The [original 24-second demo](artifacts/gendy-demo.wav) remains available.

## Under the panel

`crates/gendy-dsp` is a dependency-free engine. Each oscillator keeps arrays of amplitudes and positive segment durations. Independent random walks reflect at amplitude and duration barriers. Durations normalize to one cycle, preserving the fundamental frequency while the interior of the cycle deforms. Old and new curves morph across the cycle to keep the wrap continuous. Changing point count resamples the existing shape.

This is a **musically tuned Gendy-inspired variant**, not a bit-exact GENDY1 emulation: cycle length is pitch-normalized, the waveform morphs between generations, and interpolation roundness is adjustable. The oscillator runs at 4× sample rate and uses box averaging before the tone filter; this reduces aliasing but is not a fully band-limited oscillator. Aggressive shapes at high pitches can alias.

The audio thread uses fixed voice/point arrays, preallocated echo buffers, and atomic GUI telemetry. It takes no locks and performs no heap allocation during processing. Debug plugin builds enable NIH-plug's allocation guard. A fixed RNG seed makes offline rendering reproducible; active random-walk history and effect tails are not serialized, so recalled settings restart with a fresh waveform history.

- `src/lib.rs`: plugin exports, host parameters, MIDI and automation.
- `src/editor.rs`: native egui interface and factory starting points.
- `src/acoustic.rs`: optional parameters, state migration, and Acoustic panel.
- `crates/gendy-dsp/src/acoustic.rs`: optional per-voice resonances, texture, and drift.
- `src/tuning.rs`: owned, thread-exclusive MTS-ESP client wrapper.
- `tests/mts_runtime_fixture.cpp`: isolated MTS runtime fixture for integration tests.
- `crates/gendy-dsp/src/lib.rs`: stochastic oscillator, voice engine, stereo echo, tests.
- `crates/gendy-dsp/examples/render.rs`: deterministic sound demo.

## Foundations

Built with [NIH-plug](https://github.com/robbert-vdh/nih-plug) and [egui](https://github.com/emilk/egui). The synthesis approach draws on Xenakis's dynamic stochastic synthesis; [SuperCollider's Gendy1 documentation](https://doc.sccode.org/Classes/Gendy1.html) is a useful introduction to amplitude and duration random walks. No SuperCollider source is copied.

Project code is GPL-3.0-or-later, consistent with the GPL requirements of the pinned VST3 binding. Dependency licenses remain their own. See `THIRD_PARTY.md`.
