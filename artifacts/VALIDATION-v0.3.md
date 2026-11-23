# GENDY 0.3 — optional acoustic controls

Validated on 2026-10-07, Apple Silicon macOS.

- All ten proposed acoustic additions are exposed through 29 optional parameters,
  including a master bypass. Defaults and original factory presets keep the optional engine bypassed
  (Acoustic enabled = false). Original plugin and parameter IDs are preserved.
- `cargo test --workspace --locked`: 19 passed; one isolated MTS test intentionally
  excluded from the general run. `scripts/test-mts-integration.sh`: that additional
  test passed with its isolated runtime.
- Legacy compatibility: all five factory sounds match pre-change float32 output
  bit for bit at 44.1, 48, and 96 kHz. The event sequence covers polyphony, stealing,
  sustain, bend, freeze, breakpoint changes, mono glide, tuned notes, drone and tails.
- Disabled extreme acoustic controls and enabled neutral controls also match the
  original path. Tests verify audible-path differences for 21 independent layer
  configurations, determinism, held-note percussion, frequency-based decay,
  note-seeded identity, opt-in detuning, draining body tails, panic/reset, and finite
  bounded output under combined extreme controls at 22.05/44.1/48/96 kHz.
- State migration fills absent new parameters with neutral defaults without
  overwriting saved values. Tests check original parameter order and unique IDs.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
  Cargo separately reports the existing upstream future-compatibility notice for
  `block 0.1.6`.
- `cargo fmt --all --check`: passed.
- Release VST3, CLAP, and standalone app built. All three macOS signatures verified
  using `codesign --verify --deep --strict`.
- Tracktion pluginval strictness level 5: **SUCCESS** on the final VST3, including
  state, editor, automation and processing checks. See `pluginval-v0.3.txt`.
- Native UI inspected in a separate final-build instance: neutral startup, panel
  opening, full-width scrolling to the final controls, readable labels, parameter
  editing, and reset restoring master bypass and zero detuning were verified.
- Optional-engine demo: 24 s stereo, 48 kHz; peak -16.94 dBFS, RMS -42.44 dBFS;
  rendered in 0.63 s. This is a demonstration patch, not a perceptual quality test.

Final VST3 executable SHA-256:
`10006deed2dcc2c10bea29c0a363f58d14eb56e7c6df3c8d87eed6f2ccbaa70c`

The original Tone filter remains on the bus; optional per-voice filters precede it.
Pitch-independent evolution compensates stochastic step variance, rather than
running a separate fixed-rate oscillator. New random history and effect tails are
not serialized. Bypassing options cannot rewind waveform history accumulated while
they were active. Legacy golden renders are platform-specific floating-point data.

CLAP was built and signed but not validated in a separate CLAP host. No additional
DAW session, Intel, Windows, or Linux build was tested. Bundles are locally ad-hoc
signed, not notarized. The workspace build and distribution package are updated;
installed copies in user application/plugin folders are not replaced by this task.
