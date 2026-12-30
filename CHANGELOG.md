# Changelog

## 1.3.1 (2026-12-30)

Fixes only. The sound is the same, and your projects and presets work as before.

- Clicking, scrolling, typing or closing the window at the exact moment a knob moves can no longer crash the DAW.
- Presets saved in a DAW that runs in a sandbox, such as GarageBand, now go in the same folder as from every other DAW, so they show up everywhere. The ones you saved before are still listed.
- On Windows, GENDY now tells you when Windows can't use a name, such as “CON”.
- In the AU (Logic Pro, GarageBand, Ableton Live), the DAW now shows the right knob values after a project loads. Before, it could show the ones from before. The sound was right all along.
- In the AU, knob moves from the DAW always arrive. Before, some could get lost while sound was playing, one made just before saving could be missing from the project, and one made just before loading could change the loaded project.
- On rare occasions, letters or digits in the window could stay invisible. They now come back by themselves.

## 1.3.0 (2026-12-26)

Four new ways for the two oscillators to meet, 16 notes at once, a volume envelope with Decay and Sustain, six themes, and much less CPU. Sessions, presets and automation from 1.2.2 work as before.

- **Interact:** four new modes next to FM, PM and phase distortion.
  - **Ring** multiplies the two waves, **Sync** restarts a faster first oscillator at every cycle of the second, **Cross** lets both modulate each other, and **Shared** lets the second push the points of the first.
  - The seven modes are one bar, under a wider picture of the second oscillator. Changing to or from a new mode while a note sounds fades over in 20 ms.
- **16 notes at once** instead of 8. A song that already went past 8, with long releases for example, now keeps the notes that used to be cut off.
- **Decay and Sustain** for the volume, on the Detail page. Sustain starts at 100%, as before.
- **MOD:** Pitch is a target, the fifteenth. 100% is an octave.
- **Themes:** click the GENDY name to choose Day (as before), Night, Score, Machine, Clay or Lilac. The choice is for every GENDY window and is remembered.
- **The die:** right-click it to choose what it rolls: the sound only (as before), or also MOD routes, effects, or both. The arrow beside it brings back the sound before, with its routes and effects.
- **Presets:** Init, a still sine to start from, is at the top of the menu, and the factory sounds are listed by kind.
- **Window:** a new instance opens at the size you last gave a window. The coloured line on the knobs runs over the ring of dots.
- **Less CPU:** eight notes take about a quarter less than in 1.2.2, turning a knob about half, PM and phase distortion less than a third, and the open window draws only when something moves.
- **Fixed:** removing GENDY from a project while it still had work waiting could crash the DAW.

## 1.2.2 (2026-12-22)

A MOD page, a new Detail page, live pictures on Play and FX, and small tidying of the window. Sounds without modulation are the same.

- **MOD (new page):** what moves what, as a grid of dots.
  - **Seven sources:** LFO, envelope, a slow random walk, velocity, mod wheel, key and pressure (channel and poly). Every note has its own LFO, envelope and walk.
  - **Fourteen targets:** Time, Amplitude, Points, Roundness, Evolution, Smoothness, Range, Interact, Tone, Width, Output, and the phaser's Centre and Mix of the delay and the reverb (these three follow the newest note).
  - Click a place to add 50%, drag or scroll it for any amount (below 0 turns it round), double-click to remove it.
  - The LFO and the walk follow the song's tempo and place, or run free in Hz.
  - Routes are saved with sounds, sessions and presets, and every amount can be automated. The die clears them.
- **26 new factory sounds** that use the MOD page, numbers 12 to 37: basses, keys, pads, rhythms, leads and textures. Many of them use the built-in effects too. The first 11 are as they were.

- **Play:** the value rings on the WAVE knobs show (they were green on green). The mutation field names its axes and shows Time and Amplitude in %. A lamp in INTERACT's title row says whether oscillator 2 is on. Thin dotted lines group the SOUND knobs.
  - **INTERACT:** oscillator 2's live wave, grey while it's off.
  - **SOUND:** pictures of the note's level (Attack, Release), of the tone curve, and of where every sounding voice sits between left and right.
- **Pictures** are drawn with plain lines: no glow around the waves or the mutation field's dot.
- **Top bar:** the preset box is wider and an edited sound has a dot after its name instead of a cut-off "(changed)". POLY and MONO are one switch. DRONE and FREEZE are neutral while they're off.
- **Detail:** redrawn as four panels, each with a picture of what its knobs do, with every control it had.
  - **WALK:** a picture per oscillator. Drag its dashed limits to set Range; it follows Range up to 100% (it stopped changing at 50%).
  - **OSCILLATOR TWO:** its live wave, grey while it's off.
  - **PLAYING:** what soft and hard notes, the mod wheel and the bend wheel do.
  - **REPEATABILITY:** whether notes repeat the same walk or go on, and how fast at each pitch.
- **FX:** every effect has a picture that follows its knobs and its mode. The phaser's notches move with its sweep. ON/OFF is at the top of each strip. Feedback and Pre-delay are written in full.
- **Delay and reverb:** Mix slides without steps while it moves.
- **Footer:** the voice dots and the level meter no longer look lit when nothing plays.

## 1.2.1 (2026-12-22)

Fixes for the AU (Logic Pro, GarageBand, Ableton Live). The sound is the same.

- The AU opens its window when the VST3 is loaded in the same session (#40). Before, it stayed without a window.
- The AU no longer crashes when a host asks for a control's current value as text.

## 1.2.0 (2026-12-19)

Built-in FX page, and much lower CPU.

- **FX page:** a new **FX** tab next to Play and Detail with the five free SpaceKidLabs signature effects: **DIODE**, **PHASER**, **CHORUS**, **DELAY** and **REVERB**. All five sit on screen in tall strips, bypassed by default; drag any strip by its header to reorder the chain. Each strip has its mode menu, four controls, Mix and on/off switch. Effect settings and order are saved with your session and presets, and **PANIC** clears delay and reverb tails.
- **Much lower CPU:** block-level voice rendering, register-cached oscillator loops, precomputed lookup tables and cache-friendly effect pipelines cut synth CPU by 3–5× (over 20× lower at idle) and cut FX CPU by 2–3× with the exact same sound.
- **Presets and folders:** clearer "Your presets" section and "Open presets folder" in the preset menu; Linux presets move to `~/.local/share/SpaceKidLabs/GENDY/Presets` while still reading older files, and Windows opens the folder in Explorer (#37).
- **Update check:** asks for this OS's build (`macos`, `windows` or `linux`).

Existing sessions and presets from 1.1.x keep their sound and load with all five effects off.

## 1.1.6 (2026-12-14)

New header, and a signed installer.

- The installer is signed with SpaceKidLabs' Apple Developer ID and notarized by Apple, so macOS opens it without the "unidentified developer" warning.
- The SpaceKidLabs logo in the header, after GENDY with a thin line between, in the header's ink. The four dots before GENDY and the two description lines (A LIVING WAVEFORM / DYNAMIC STOCHASTIC SYNTHESIS) are gone.
- A tidier top bar: ◀ preset ▶ in one box, and Save, Random and Back as icons in one box beside it (a floppy saves the sound as a preset — before, Save was only in the preset menu; a die finds a random sound; an arrow goes back to the sound before). The ? button is gone.
- A tidier Detail page: one WALK panel holds Smoothness and Range for both oscillators and draws both walks in one picture (oscillator 1 green, oscillator 2 coral). Oscillator Two keeps its own sound knobs, with the walk types and Freeze beside them. Shorter labels (Wheel, Velocity, Squeeze, Bend, RESTART ON EACH NOTE, EVEN ACROSS PITCH); the explanation lines moved into the hover hints.
- The hint line in the middle of the footer (PLAY MIDI OR PRESS DRONE · SHIFT + DRAG FOR FINE CONTROL) is gone.

The sound and the parameters are the same as 1.1.5.

## 1.1.5 (2026-12-13)

- Every button, switch and preset works in Cubase (macOS), the first click after Live counts once, *Output* at the very bottom is silence, and the installer removes older copies from ~/Library/Audio/Plug-Ins.

## 1.1.4 (2026-12-06)

- AU: resizing the window in Live left the editor at its old size, cut off. The AU now follows the new size (clap-wrapper patched, see vendor/clap-wrapper/PATCH.md).

The sound and the parameters are the same as 1.1.3. The VST3 and CLAP don't change.

## 1.1.3 (2026-12-05)

- AU (Audio Unit) version, so GENDY runs in Logic Pro and GarageBand. The installer puts `GENDY-1.component` in /Library/Audio/Plug-Ins/Components next to the VST3 and CLAP (#27).

The sound and the parameters are the same as 1.1.2.

## 1.1.1 (2026-12-03)

- When a newer version is out, a banner at the bottom of the window says so and links to its release page. It checks spacekidlabs.com at most once a day, never while the audio runs, and shows nothing when you're offline. **Not now** hides it until the next version; **Stop checking** turns it off.

The sound and the parameters are the same as 1.1.0.

## 1.1.0 (2026-12-03)

- A resizable window: drag the grip in the bottom-right corner. An outline and the new size show while you drag, and the window resizes when you let go. It keeps its shape, from 70% to 200%, the interface zooms to fit, and the size is saved with your project.
- Cmd + and Cmd − no longer zoom the interface on their own.

The sound and the parameters are the same as 1.0.0.

## 1.0.0 (2026-12-02)

A new, simpler plugin beside 0.5.1. It has its own plugin IDs and file names (`GENDY-1`), so both can be installed and old sessions keep loading 0.5.1. (0.6.0 was never released.)

- One installer for Apple Silicon and Intel Macs (VST3 and CLAP).
- Removed: the Acoustic layer, the pitch envelope and the Space echo.
- Restrikes, legato velocity changes, voice stealing and switching between Mono and Poly no longer click. Notes held by the pedal are no longer stolen before notes held by a key.
- Bass no longer depends on the sample rate (the DC blocker now sits at 5 Hz everywhere).
- Much less aliasing on high notes: the corners of the wave are band-limited.
- Barriers: reflect, wrap or fold when a walk reaches its limit.
- Chaotic drive: the logistic and Hénon maps beside the three random distributions.
- Drone is one button that holds the last note played (C3 if none). The note menu and Hold to Play are gone.
- The mod wheel moves the mutation, harder notes can walk further, and the bend range is adjustable.
- Starting shapes (sine, triangle, saw, pulse, random, noise) and a Reset that can be automated.
- Dual is now Interact: one amount and a mode (FM, PM or phase distortion).
- Two pages, Play and Detail, instead of Play, Advanced and Interact.
- Two macros per oscillator, Smoothness and Range, replace step sizes, limits, bias, inertia and coupling. Also removed: separate amplitude and time distributions, sine attraction, update chance, holding one walk, and the switch that bypassed them all.
- Velocity squeeze gives soft notes a tone of their own.
- Seed, restarting on each note and even evolution across pitch are shared by both oscillators.
- User presets: save, rename, delete and share them as files. The menu remembers the chosen preset and shows whether it was changed.
- Random finds a new sound, and Back returns to the earlier ones.

## 0.5.1

- Dual and Advanced use the same knobs, cards and segmented controls as Play. Acoustic is split into Body / Impact, Touch / Texture and Motion / Keys, Pitch has a contour preview, and stochastic controls have Random Walks and Limits / Behavior pages. Every page fits without scrolling.
- The editor passes musical QWERTY keys on to the DAW while its controls have mouse focus. Text entry still captures typing.

## 0.5

- **Dual:** a second independent oscillator with one-way linear FM, PM and continuous phase distortion. Off by default.
- Six factory presets: Coupled Reeds, Stochastic Brass, Chaotic Metallic, Organic Drift, Broken Digital and Living Oscillators.

## 0.4

- Acoustic on/off is a direct toggle. The first use loads a subtle blend.
- Pitch envelope, and a stochastic page with separate amplitude and time distributions, step scales, boundaries, bias, inertia, coupling, sine attraction, mutation probability, freezes and seed controls.

## 0.3

- Optional **Acoustic** layer: envelopes, body resonances, transient texture, key and velocity response, drift, coloration and pitch-independent evolution.

## 0.2

- MTS-ESP microtuning, Mono mode and Glide.

## 0.1

- First version: eight voices, drone, mutation field and five factory presets.

Versions 0.1 to 0.5.1 share their parameter and plugin IDs, so a session from any of them loads in 0.5.1.
