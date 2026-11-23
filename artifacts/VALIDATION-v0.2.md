# GENDY 0.2.0 validation

Apple Silicon macOS, 2026-10-07.

## Changes

Official ODDSound MTS-ESP client integration, live retuning, per-channel tuning, unmapped-note filtering, bypass and connection indication. Added last-note-priority mono mode and 0–2000 ms logarithmic-frequency glide. Existing plugin IDs and parameter IDs retained. Voice mode, glide and tuning are saved and automated; sound presets preserve them.

## Verification

- `cargo test --offline --workspace`: 9 DSP tests plus 1 native client/bypass test passed. Covers bounded output, seeded evolution, freeze, mono priority, legato envelope preservation, exact glide duration and geometric midpoint, sustain, mode changes, live tuning of active/fallback notes, unmapped keys, invalid tuning values and channel separation.
- `scripts/test-mts-integration.sh`: isolated integration test passed. The actual vendored client and Rust FFI wrapper connected to a substitute runtime, read global and channel-specific frequencies, respected note filtering, followed live frequency changes, bypassed tuning, disconnected to 12-TET, and correctly registered/deregistered multiple instances. The substitute runtime is scoped to this test process using dyld; the installed runtime and any user master are not modified. This test is deliberately ignored in ordinary cargo runs and executed separately.
- `cargo clippy --offline --workspace --all-targets -- -D warnings`: passed. Cargo still reports the existing upstream future-compatibility notice for `block 0.1.6`.
- `cargo fmt --all --check`: passed.
- Final VST3: Tracktion pluginval 1.0.4 strictness level 5 **SUCCESS**, including audio processing, automation, state, editor and bus checks at 44.1/48/96 kHz and block sizes 64–1024. See `pluginval-v0.2.txt`.
- VST3, CLAP and standalone macOS ad-hoc signatures verified.
- Native panel inspected at Retina resolution. Mono selection and the new MTS-ESP waiting indicator appeared correctly. Glide displayed a nonzero time in the running app. Screenshot: `gendy-interface-v0.2.png`.

Final VST3 executable SHA-256:
`48bfa5cffe2beb7d9791c17f9281c3f0f2bba40989df6d0ab2ad760ab5a7a233`

The installed MTS runtime was queried read-only in the native smoke test. No user master was registered or retuned for testing. The isolated protocol test does not replace testing with a specific third-party master plugin in a DAW. CLAP was built and signed but not checked in a separate CLAP host. Intel, Windows and Linux builds remain untested. The separate Steinberg validator was not run.
