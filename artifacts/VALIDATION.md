# GENDY 0.1.0 validation

Built and checked on 2026-10-07 on Apple Silicon macOS.

- Release bundles: VST3, CLAP, standalone app; arm64.
- `cargo test -p gendy-dsp`: 5 tests passed. Covers reflection bounds, deterministic seeded evolution, freeze, sustain/channel isolation, note release, reset, duration normalization, and finite bounded output under extreme controls at 22.05/44.1/48/96 kHz.
- `cargo clippy --workspace --all-targets -- -D warnings`: passed for project code. Cargo separately reports an upstream future-compatibility notice for `block 0.1.6`.
- `cargo fmt --all --check`: passed.
- Tracktion pluginval 1.0.4, strictness level 5: **SUCCESS** for the final VST3. Includes audio processing and automation at 44.1/48/96 kHz, buffer sizes 64–1024, state, native editor, editor while processing, and bus checks. Full log: `pluginval.txt`.
- macOS code signatures verified for all three bundles with `codesign --verify --deep --strict`.
- Native UI reviewed at Retina resolution. Drone produced live waveform and output-meter activity; Freeze held the breakpoint shape; Glass garden changed the parameters and point count to 16. Final installed window was visually checked after the preset-label and button-size refinements.
- Offline demo: the same Rust DSP engine renders 24 seconds of stereo 48 kHz audio; peak −13.42 dBFS, RMS −28.51 dBFS. No clipping or nonfinite samples detected by DSP stress tests.

Final VST3 executable SHA-256:
`1195732db430e36857a30f3f71f8e8434f29b06a81cadf51afdbde864af3ee50`

The standalone uses CoreAudio on this Mac. The CLAP bundle was built and signed, but not validated in a separate CLAP host. The separate Steinberg validator was not available. No specific DAW session, Intel build, Windows build, or Linux build has been tested. Bundles are ad-hoc signed, not notarized.
