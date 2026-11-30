# GENDY

**A living waveform instrument (VST3 / CLAP, macOS), after Iannis Xenakis's dynamic stochastic synthesis.** You see one cycle of a waveform, and every cycle its points take a small random step. Keep the steps tiny for a tone that breathes, or let them run until it breaks into noise.

![GENDY's Play page: waveform, mutation field and character knobs](docs/screenshots/gendy-play.png)

Listen: demo renders are attached to the [release](https://github.com/SpacekidLabs/gendy/releases).

## Install

You need a Mac with macOS 11 or later (Apple Silicon or Intel) and a DAW that hosts VST3 or CLAP instruments.

1. Download `GENDY-<version>-universal.pkg` from [Releases](https://github.com/SpacekidLabs/gendy/releases).
2. Open it. The installer isn't signed with an Apple developer certificate, so macOS blocks it the first time. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**. On macOS 14 or earlier you can instead right-click the file and choose **Open**.
3. Restart your DAW or rescan its plugins. GENDY shows up as an instrument, by *Gendy Instruments*.

It installs these two plugins and nothing else:

- `/Library/Audio/Plug-Ins/VST3/GENDY.vst3`
- `/Library/Audio/Plug-Ins/CLAP/GENDY.clap`

**To uninstall**, delete those two files and restart your DAW. If you also copied an earlier build into `~/Library/Audio/Plug-Ins/` by hand, remove it, or your DAW may list GENDY twice.

## Not supported

- Logic Pro and GarageBand: there is no Audio Unit
- Scala files and MIDI tuning SysEx (use an [MTS-ESP](#microtuning-mts-esp) master for tunings)
- Windows and Linux: no builds yet

## Start here

1. Load GENDY on an instrument track and hold a note, or press **HOLD TO PLAY**.
2. Pick a factory preset with the ◀ ▶ buttons at the top. Try **Glass garden**, **Slow weather** and **Copper wire**; numbers 06–11 use two oscillators.
3. Drag in the **Mutation field**. Right makes the timing of the points drift more, up makes their height drift more. Start near the lower left and move slowly toward the upper right.
4. Turn **Evolution** to set how far the waveform walks each cycle. **FREEZE** holds the shape you have now.
5. Press **DUAL** for the second oscillator, then **DUAL OSCILLATORS** to turn it on. Press **ACOUSTIC OFF** to add a subtle blend of body and attack, and find its controls under **ADVANCED**.

Drag knobs vertically or horizontally, or scroll over them. Shift gives fine control and double-click resets. Every sound control is automatable and saved with your session.

## Microtuning (MTS-ESP)

GENDY follows an MTS-ESP master, such as the free [MTS-ESP Mini](https://oddsound.com/mtsespmini.php), as soon as one is running in your DAW. The top-right indicator shows **LINKED** when connected, **WAITING** when there is no master, and **12-TET** when MTS-ESP is off. Without a master it plays A4 = 440 Hz equal temperament.

[More about tuning](#tuning-in-detail)

## Controls

### Play

- **Points** chooses 3–24 breakpoints. Changes apply at the next cycle.
- **Roundness** moves from straight segments to smooth curves.
- **Tone** is a two-pole low-pass filter.
- **Space** adds a dark, cross-fed stereo echo.
- **Attack / Release** shape each note. Release is the time to fade by 60 dB.
- **Probability** chooses the random steps. **Uniform** spreads them evenly, **Gaussian** favours small ones, and **Cauchy** adds occasional larger moves.
- **DRONE** holds a note without MIDI. Choose its pitch beside the button.
- **Stereo width** spreads MIDI voices. The dry drone stays centered.
- **Output** sets the final level before a soft saturation stage.

Eight MIDI voices plus the independent drone. GENDY responds to sustain (CC64), pitch bend (±2 semitones per channel), all notes off (CC123) and all sound off (CC120). Transpose (±24 semitones) is in the host's parameter list.

Loading a preset keeps your output level, transpose, drone, Mono, Glide and MTS-ESP settings.

### Mono and Glide

**MONO** plays one MIDI voice with last-note priority. Overlapping notes are legato: the envelope continues, and releasing the newest note returns to the most recent key still held or sustained. The drone can still sound alongside.

**Glide** runs from Off to 2000 ms and is linear in pitch, also between microtonal notes. The first note after silence starts at its own pitch. Glide also applies to drone pitch changes in Mono mode; Poly has no portamento.

### Dual

**Dual** adds a second GENDY oscillator with its own ratio, fine tune, level, points, drift, evolution, interpolation, probability and freeze. It starts off, and the original sound is unchanged until you enable it. Both oscillators follow the same note, glide, bend and pitch envelope.

- Choose FM, PM or phase distortion, the direction (1 > 2 or 2 > 1) and **Depth**. Routing is one-way, with no feedback.
- Set **Osc 2 mix** to 0% with 2 > 1 routing to hear oscillator 1 while oscillator 2 only modulates it. Levels affect the output mix, not the modulation.
- **Bandwidth** (0.1 Hz–18 kHz) low-passes the modulation. Narrow settings suppress rapid modulation; they don't turn the modulator into an LFO.
- **Amplitude link** and **Time link** make the two random walks share their steps. 0% is independent, 100% uses the same sequence. The two waveforms can still differ when their settings do.

### Acoustic

Optional, off by default, and in **ADVANCED → Acoustic**. The **ACOUSTIC** button loads a subtle blend the first time; later clicks bypass and restore your settings.

- **Body / Impact:** six body resonances, spectral damping, box tone, decay and sustain after the attack, a strike layer and transient drive.
- **Touch / Texture:** velocity response, legato texture, and three filtered onset puffs. Negative timing puts the noise up to 20 ms before the note.
- **Motion / Keys:** slow drift of pitch, tone and roundness, key tracking, per-key timbre and detuning. **Pitch-independent walk** evens out evolution across the keyboard.

The blend includes tiny pitch drift and key detuning. Set both to zero for exact tuning.

### Pitch envelope and stochastic synthesis

Both are in **ADVANCED** and start bypassed.

- **Pitch envelope:** depth in semitones, attack, decay, sustain, release, decay curve, velocity and optional legato retrigger. It offsets the tuned note. Zero sustain returns to it.
- **Stochastic:** separate amplitude and time distributions, step sizes, reflecting boundaries, bias, inertia, coupling, sine attraction, mutation probability, freezes, pitch compensation and seed. Dual has the full set for each oscillator.

### Tuning in detail

Tuning is read at note-on and once per audio block for held notes and release tails. Per-channel tuning tables and unmapped keys are respected, and live map changes release unmapped notes. The drone and Hold to Play use MIDI channel 1. Pitch bend and Transpose stay 12-TET semitone offsets on top of the tuned frequency. If you install the MTS-ESP runtime while your DAW is open, restart the DAW.

## How it works

Each oscillator keeps a list of amplitudes and positive segment durations, and both walk randomly between reflecting barriers. Durations are normalized to one cycle, so the pitch holds while the inside of the cycle deforms. Old and new curves morph across the cycle to keep the wrap continuous.

This is a **musically tuned variant**, not a bit-exact GENDY1: cycle length is pitch-normalized, the waveform morphs between generations, and roundness is adjustable.

The oscillator runs at 4× sample rate with box averaging (Dual at 8× with a fourth-order low-pass). That reduces aliasing but isn't fully band-limited, so aggressive shapes at high pitches can alias. FM is linear and stays at positive frequencies, PM displaces phase reads without changing the carrier clock, and phase distortion is a continuous, monotonic warp.

The audio thread uses fixed voice arrays and preallocated echo buffers, takes no locks and allocates nothing. A fixed seed makes offline rendering reproducible. Waveform history and effect tails aren't saved, so a recalled session starts with a fresh history.

## Developers

You need stable Rust and, on macOS, the Xcode Command Line Tools.

```sh
cargo xtask bundle gendy --release --locked      # VST3, CLAP and the standalone app in target/bundled/
cargo test --workspace --locked
scripts/test-mts-integration.sh                  # isolated MTS-ESP runtime, never touches an installed one
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --release -p gendy-dsp --example render -- target/gendy-demo.wav             # 24-second demo
cargo run --release -p gendy-dsp --example render -- target/gendy-acoustic-demo.wav --acoustic
```

`scripts/install-macos.sh` copies the bundles from `target/bundled/` into your user plugin folders and `~/Applications`. It refuses to overwrite an existing installation unless passed `--replace`.

To build the universal installer: `rustup target add aarch64-apple-darwin x86_64-apple-darwin` once, then `scripts/make-pkg.sh` (output in `target/pkg/`).

The **standalone app** isn't in the release. `cargo run --release --bin gendy -- --help` lists its audio-device and MIDI-port options; it uses CoreAudio on macOS. It doesn't play notes from keyboard letters. In a DAW, the editor passes those keys on to the host's computer MIDI keyboard.

- `src/lib.rs`: plugin exports, host parameters, MIDI and automation
- `src/editor.rs`, `src/panels.rs`: the egui interface and factory presets
- `src/acoustic.rs`, `src/advanced.rs`, `src/dual.rs`: optional parameters and state migration
- `src/tuning.rs`: thread-exclusive MTS-ESP client wrapper
- `crates/gendy-dsp`: dependency-free engine, tests and the demo renderer
- `tests/mts_runtime_fixture.cpp`: isolated MTS runtime for the integration test
- `vendor/`: the official MTS-ESP client (unmodified) and egui-baseview with a keyboard patch

[What is tested, and what isn't](docs/validation.md) · [Changelog](CHANGELOG.md)

## Credits and license

Built with [NIH-plug](https://github.com/robbert-vdh/nih-plug), [egui](https://github.com/emilk/egui) and the official [ODDSound MTS-ESP client](https://github.com/ODDSound/MTS-ESP), whose runtime is loaded if installed and isn't bundled. [SuperCollider's Gendy1 documentation](https://doc.sccode.org/Classes/Gendy1.html) is a useful introduction to the method. No SuperCollider source is copied.

GPL-3.0-or-later, as the pinned VST3 binding requires. Dependencies keep their own licenses: see [THIRD_PARTY.md](THIRD_PARTY.md).
