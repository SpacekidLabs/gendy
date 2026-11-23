# Original GENDY reference audio

These interleaved stereo float32 little-endian files were rendered before adding
the optional Acoustic engine. Each contains 24,000 frames. `legacy_sound.rs`
replays the same events and compares every sample bit for bit.

Original DSP source SHA-256:
`9fba865cf8cd611192827690e45b3ff6c9582de5433ebcea97c1fad94d01558a`

Captured on Apple Silicon with the workspace Rust toolchain. Floating-point math
libraries can differ on other targets; a platform difference requires reviewing
the numerical error, not silently regenerating these fixtures.
