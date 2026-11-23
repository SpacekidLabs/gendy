# GENDY 0.5 validation — 2026-10-08

Built and installed Apple Silicon standalone, VST3, and CLAP with `cargo xtask bundle gendy --release --locked` and `scripts/install-macos.sh --replace`.

- `cargo test --workspace --locked`: 35 passed; isolated MTS test deliberately excluded from that command.
- `scripts/test-mts-integration.sh`: isolated MTS lifecycle/live channel tuning test passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed. Dependency `block 0.1.6` emits Cargo's existing future incompatibility notice.
- VST3 pluginval strictness level 5: SUCCESS; see `pluginval-v0.5.txt`.
- All three generated bundles passed deep/strict code-signature verification. Installed bundles match generated bundles recursively.
- Visually inspected installed v0.5 Play and Dual pages: tabs, compact interaction section, and both oscillator columns render without overlap. Lower oscillator controls use scrolling. A subsequent preset-menu UI check could not run because the app window was no longer available; factory selection is wired in source but was not manually auditioned.
- Previous installed bundles backed up in `pre-v05-install-rho65wpf/`.

New coverage checks disabled Dual ignores all dual controls; zero depth yields identical output in every mode, direction, and bandwidth; uniform random drive correlation matches 0/50/100%; common drives reach breakpoint evolution and preserve parameter differences; PM does not change phase-clock or mutation timing and returns exactly to unmodulated output at zero; bandwidth changes rendered audio and silent modulators still modulate; extremes and routing automation remain finite across 22.05/44.1/48/96 kHz with eight voices; old host state migration; and logarithmic bandwidth mapping. Existing legacy float recordings still match sample-for-sample.

The tests establish DSP behavior and numerical stability, not subjective sound quality. FM is positive-frequency linear FM, not through-zero. Dual uses 8× oversampling with a fourth-order downsampling low-pass; it is not perfectly bandlimited. Correlation combines stochastic drives, with a common uniform component. Low bandwidth attenuates the source rather than turning it into an LFO. Bypassing after playing cannot rewind accumulated waveform history.
