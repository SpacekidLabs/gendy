# GENDY

**A living waveform instrument (VST3 / CLAP / AU, macOS), after Iannis Xenakis's dynamic stochastic synthesis.** You see one cycle of a waveform, and every cycle its points take a small random step. Keep the steps tiny for a tone that breathes, or let them run until it breaks into noise.

![GENDY's Play page: waveform, mutation field and sound knobs](docs/screenshots/gendy-play.png)

![GENDY's MOD page: seven sources, fifteen targets and a dot for every connection](docs/screenshots/gendy-mod.png)

Watch and listen: [GENDY playing a Liszt étude through eight factory sounds](https://www.youtube.com/watch?v=V3UkVUlkzYE).

## Install

You need a Mac with macOS 11 or later (Apple Silicon or Intel) and a DAW that hosts VST3, CLAP or AU instruments (AU is for Logic Pro and GarageBand).

1. Download `GENDY-<version>-universal.pkg` from [Releases](https://github.com/SpacekidLabs/gendy/releases).
2. Open it and follow the installer. It is signed with SpaceKidLabs' Apple Developer ID and notarized by Apple.
3. Restart your DAW or rescan its plugins. GENDY shows up as an instrument, by *SpaceKidLabs*.

It installs these three plugins and nothing else:

- `/Library/Audio/Plug-Ins/VST3/GENDY-1.vst3`
- `/Library/Audio/Plug-Ins/CLAP/GENDY-1.clap`
- `/Library/Audio/Plug-Ins/Components/GENDY-1.component` (AU)

**If you have GENDY 0.5.1** (`GENDY.vst3`, `GENDY.clap`), keep it: it is a separate plugin, and old sessions load it. Both show up as GENDY in the DAW; the interface shows the version at the bottom right.

**To uninstall**, delete those three files and restart your DAW. If you also copied an earlier build into `~/Library/Audio/Plug-Ins/` by hand, remove it, or your DAW may list GENDY twice.

## Not supported

- Scala files and MIDI tuning SysEx (use an [MTS-ESP](#microtuning-mts-esp) master for tunings)

Windows and Linux: free beta builds at [spacekidlabs.com/beta](https://spacekidlabs.com/beta).

## Start here

1. Load GENDY on an instrument track and hold a note, or press **DRONE**.
2. Pick a factory preset with the ◀ ▶ buttons at the top. Try **Glass garden**, **Slow weather** and **Copper wire**. The menu lists the sounds by kind; many use two oscillators, or move by themselves with the MOD page.
3. Drag in the **Mutation field**. Right makes the timing of the points drift more, up makes their height drift more. Start near the lower left and move slowly toward the upper right.
4. Turn **Evolution** to set how far the waveform walks each cycle. **FREEZE** holds the shape you have now.
5. Turn up **Interact** for the second oscillator.

Drag knobs vertically or horizontally, or scroll over them. Shift gives fine control and double-click resets. Every sound control is automatable and saved with your session.

## Microtuning (MTS-ESP)

GENDY follows an MTS-ESP master, such as the free [MTS-ESP Mini](https://oddsound.com/mtsespmini.php), as soon as one is running in your DAW. The indicator beside **MTS-ESP** shows **LINKED** when connected, **WAITING** when there is no master, and **12-TET** when MTS-ESP is off. Without a master it plays A4 = 440 Hz equal temperament.

[More about tuning](#tuning-in-detail)

## Controls

### Play

- **Shape** chooses where the wave starts: sine, triangle, saw, pulse, random (a new one every time) or noise. Choosing a shape or a preset, or pressing **RESET**, starts all voices over from it; after that they keep evolving from note to note. Reset can be automated.
- **Points** chooses 3–24 breakpoints. Changes apply at the next cycle.
- **Roundness** moves from straight segments to smooth curves.
- **Tone** is a two-pole low-pass filter.
- **Attack / Release** shape each note. Release is the time to fade by 60 dB. Decay and Sustain are on the Detail page.
- **Walk** chooses where the steps come from. Random: **Uniform** spreads them evenly, **Gaussian** favours small ones, and **Cauchy** adds occasional larger moves. Chaotic: the **Logistic map** swings back and forth, so larger steps add the octave below; in the **Hénon map**, the time of each point follows its height.
- **REFLECT / WRAP / FOLD** choose what happens when a walk steps beyond its limits: it bounces back, comes in at the other end, or folds softly and clings to the limit. Larger steps make the choice clearer.
- **DRONE** holds the last note you played, or C3 if there was none, and keeps it while you play over it. To change its pitch, switch it off, play the note and switch it on. It follows the MTS-ESP tuning, and its pitch is saved with the session.
- **Width** spreads MIDI voices. The dry drone stays centered.
- **Output** sets the final level before a soft saturation stage.

Sixteen MIDI voices plus the independent drone. GENDY responds to the mod wheel (CC1), sustain (CC64), pitch bend (per channel), all notes off (CC123) and all sound off (CC120). Transpose (±24 semitones) is in the host's parameter list.

### Detail

- **Smoothness** lets a point keep moving the way it went. At 0% every step is new.
- **Range** sets how far a point may go from where its starting shape put it. At 100% it may go anywhere between the full limits; lower values keep the sound near the shape.
- **Oscillator two** has the same two macros, and its own drift, evolution, points, roundness, drive and freeze.
- **Playing** chooses how far the mod wheel moves the mutation, how much further hard notes walk than soft ones, how much soft notes are squeezed (another tone at about the same level: waves with few turns get squarer and rougher, jagged ones smoother; frozen waves and the drone are left alone), the bend range (0 to 24 semitones), and the **Decay** and **Sustain** of the volume. Sustain starts at 100%, where a held note doesn't fall; the drone never does.
- **Repeatability**, for both oscillators: the **Seed** of the walks, a switch that starts every note over from the shape with the same walk, and one that makes low notes change as fast as high ones.

### MOD

The **MOD** page is a grid: seven sources on the left, fifteen targets across the top.

- **Sources:** LFO, envelope, a slow random walk, velocity, mod wheel, key and pressure (channel and poly). Every note has its own LFO, envelope and walk.
- **Targets:** Time, Amplitude, Points, Roundness, Evolution, Smoothness, Range, Interact, Pitch (100% is an octave), Tone, Width, Output, and the phaser's Centre and the Mix of the delay and the reverb (these three follow the newest note).
- **Click** a place to add 50%. **Drag** or scroll it for any amount; below 0 turns it round and draws a ring. **Double-click** removes it.
- Click a source to see it and set it below the grid. The LFO and the walk can follow the song's tempo (**SYNC**) or run free in Hz.

The routes are saved with your sounds, sessions and presets, and every amount can be automated.

### FX

The **FX** page runs the sound through five SpaceKidLabs signature effects, left to right: **DIODE** (two diodes clip the wave, with a blend to odd harmonics), **PHASER** (Free, Sync to the DAW's tempo, or Hits), **CHORUS** (Golden or Plain), **DELAY** (Tape, BBD, Dub, Reverse, Bounce) and **REVERB** (Room, Hall, Room Hall, Spring A and B, Bloom, Moving). They all start off, so older presets sound as they did. Every strip has a picture that follows its knobs. Click **OFF / ON** at the top of a strip to switch an effect in, and drag a strip by its name to move it. The effects are saved with your sessions and presets, and **PANIC** cuts their tails.

### Presets

The menu at the top lists **Init** (a still sine to start from), the factory sounds by kind, then your own. It shows the preset you chose, and whether you changed it since; choosing it again brings it back. **Save as…**, **Rename…** and **Delete…** are in the menu. Your presets are small files in `~/Library/Application Support/GENDY/Presets` (on Windows `%APPDATA%\SpaceKidLabs\GENDY\Presets`), one per sound, which updates don't touch. Share them as files: **Open presets folder** shows them, and a file put there appears in the menu under its file name. A preset holds the settings, not the evolved wave.

The die finds a new sound, and the arrow beside it returns to the ones before it, up to 100 steps. Right-click the die to choose what it rolls: the sound only, which clears the MOD page and the effects, or also **MOD** routes, **FX**, or both.

Loading a preset or a random sound keeps your output level, transpose, drone, Mono, Glide, MTS-ESP, mod wheel, velocity and bend range settings.

### Themes

![The six themes, with the menu that chooses them](docs/screenshots/gendy-themes.png)

Click the GENDY name to choose **Day**, **Night**, **Score**, **Machine**, **Clay** or **Lilac**. The choice is for every GENDY window. A new instance opens at the size you last gave a window.

### Mono and Glide

**MONO** plays one MIDI voice with last-note priority. Overlapping notes are legato: the envelope continues, and releasing the newest note returns to the most recent key still held or sustained. The drone can still sound alongside.

**Glide** runs from Off to 2000 ms and is linear in pitch, also between microtonal notes. The first note after silence starts at its own pitch. Glide also applies to drone pitch changes in Mono mode; Poly has no portamento.

### Interact

A second GENDY oscillator meets the first one in seven ways. One amount sets how strong it is, and at 0% the second oscillator doesn't run. Both follow the same note, glide and bend.

- **FM**, **PM** and **PD** (phase distortion): the second bends the first. The amount also sets how much of the second you hear and its pitch: a slightly detuned unison at first, further away past the middle (except in PM).
- **Ring** multiplies the two waves.
- **Sync** restarts a faster first oscillator at every cycle of the second.
- **Cross** lets both modulate each other.
- **Shared** lets the second push the points of the first.

The second oscillator's own walk is on the **DETAIL** page.

### Tuning in detail

Tuning is read at note-on and once per audio block for held notes and release tails. Per-channel tuning tables and unmapped keys are respected, and live map changes release unmapped notes. The drone keeps the MIDI channel of its note. Pitch bend and Transpose stay 12-TET semitone offsets on top of the tuned frequency. If you install the MTS-ESP runtime while your DAW is open, restart the DAW.

## How it works

Each oscillator keeps a list of amplitudes and positive segment durations, and both walk randomly between reflecting barriers. Durations are normalized to one cycle, so the pitch holds while the inside of the cycle deforms. Old and new curves morph across the cycle to keep the wrap continuous.

This is a **musically tuned variant**, not a bit-exact GENDY1: cycle length is pitch-normalized, the waveform morphs between generations, and roundness is adjustable.

The oscillators run at 4× the sample rate with band-limited corners (polyBLAMP), and one 128-tap filter brings the sum of all voices down (16 samples of delay). Interact's modulation can still alias at extreme depths on high notes. FM is linear and stays at positive frequencies, PM displaces phase reads without changing the carrier clock, and phase distortion is a continuous, monotonic warp.

The audio thread uses fixed voice arrays, takes no locks and allocates nothing. A fixed seed makes offline rendering reproducible. Waveform history isn't saved, so a recalled session starts with a fresh history.

## Developers

You need stable Rust and, on macOS, the Xcode Command Line Tools.

```sh
cargo xtask bundle gendy1 --release --locked      # VST3, CLAP and the standalone app in target/bundled/
scripts/make-component.sh target/bundled/GENDY-1.clap target/bundled/GENDY-1.component   # the AU
cargo test --workspace --locked
scripts/test-mts-integration.sh                  # isolated MTS-ESP runtime, never touches an installed one
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run --release -p gendy-dsp --example render -- target/gendy-demo.wav             # 24-second demo
cargo run --release -p gendy-dsp --example measure                                     # clicks, bass, aliasing and CPU in numbers
```

`scripts/install-macos.sh` copies the bundles from `target/bundled/` into your user plugin folders and `~/Applications`. It refuses to overwrite an existing installation unless passed `--replace`.

To build the universal installer: `rustup target add aarch64-apple-darwin x86_64-apple-darwin` once, then `scripts/make-pkg.sh` (output in `target/pkg/`).

The **standalone app** isn't in the release. `cargo run --release --bin gendy1 -- --help` lists its audio-device and MIDI-port options; it uses CoreAudio on macOS. It doesn't play notes from keyboard letters. In a DAW, the editor passes those keys on to the host's computer MIDI keyboard.

- `src/lib.rs`: plugin exports, host parameters, MIDI and automation
- `src/editor.rs`, `src/play.rs`, `src/detail.rs`, `src/mod_page.rs`, `src/fx_page.rs`: the egui interface (Play, Detail, MOD and FX pages)
- `src/modulation.rs`, `src/mod_sounds.json`: the MOD page's routes, and the factory sounds that use them
- `src/fx.rs`, `engines/`: the five free SpaceKidLabs signature effects
- `src/advanced.rs`, `src/interact.rs`: the optional parameters
- `src/sound.rs`: which parameters make up a sound
- `src/presets.rs`, `src/browser.rs`: user presets and the preset menu
- `src/theme.rs`: the six themes
- `src/dice.rs`: what the die rolls besides the sound
- `src/tuning.rs`: thread-exclusive MTS-ESP client wrapper
- `crates/gendy-dsp`: dependency-free engine, tests and the demo renderer
- `tests/mts_runtime_fixture.cpp`: isolated MTS runtime for the integration test
- `vendor/`: the official MTS-ESP client (unmodified) and patched copies of egui-baseview, nih_plug, nih_plug_egui and clap-wrapper (each has its notes)

[What is tested, and what isn't](docs/validation.md) · [Changelog](CHANGELOG.md)

## Credits and license

Built with [NIH-plug](https://github.com/robbert-vdh/nih-plug), [egui](https://github.com/emilk/egui) and the official [ODDSound MTS-ESP client](https://github.com/ODDSound/MTS-ESP), whose runtime is loaded if installed and isn't bundled. [SuperCollider's Gendy1 documentation](https://doc.sccode.org/Classes/Gendy1.html) is a useful introduction to the method. No SuperCollider source is copied.

GPL-3.0-or-later, as the pinned VST3 binding requires. Dependencies keep their own licenses: see [THIRD_PARTY.md](THIRD_PARTY.md).
