# Third-party components

- ODDSound MTS-ESP client at `f214739b8832e7f297cb9970d0c0efbf783f1462`: permissive ODDSound license; full text in `vendor/mts-esp/LICENSE`. Unmodified official C++ client compiled by `cc` (MIT / Apache-2.0). The system runtime is not redistributed.

- NIH-plug / nih_plug_egui / nih_plug_xtask, pinned at `de421011f41a6d10fc8c7a6084e4f4dee0143683`: ISC.
- egui: MIT / Apache-2.0.
- egui-baseview: MIT, vendored from `ec70c3fe6b2f070dcacbc22924431edbe24bd1c0` with a local DAW keyboard-forwarding fix and zoom support. See `vendor/egui-baseview/LICENSE` and `vendor/egui-baseview/GENDY-PATCH.md`.
- nih_plug: ISC, vendored from the same commit with a fix for removing a plugin and one for old automation. See `vendor/nih_plug/PATCH.md`.
- nih_plug_egui: ISC, vendored from `de421011f41a6d10fc8c7a6084e4f4dee0143683` with local resize fixes. See `vendor/nih_plug_egui/LICENSE` and `vendor/nih_plug_egui/GENDY-PATCH.md`.
- Space Mono 400 (latin subset), by Colophon Foundry: `assets/fonts/space-mono-latin-400-normal.ttf`, built into the editor for the SpaceKidLabs logo. SIL Open Font License 1.1 (https://openfontlicense.org/open-font-license-official-text/).
- serde_json: MIT / Apache-2.0.
- baseview: MIT / Apache-2.0, vendored from `9a0b42c09d712777b2edb4c5e0cb6baf21e988f0` with local fixes. See `vendor/baseview/PATCH.md`.
- The pinned `vst3-sys` bindings and their SDK licensing impose GPL-3.0 requirements on this build; this project therefore uses GPL-3.0-or-later. Do not assume a later SDK licensing change applies to the pinned bindings.
- CLAP bindings: MIT / Apache-2.0.
- The AU (macOS only): the `clap-wrapper` crate 0.3.1 (MIT / Apache-2.0), which compiles free-audio clap-wrapper (MIT), the CLAP headers (MIT), Apple's AudioUnitSDK (Apache-2.0), fmt (MIT) and ghc::filesystem (MIT).

Cargo.lock records the complete transitive dependency set. Consult each dependency's bundled license for its exact terms. Tracktion pluginval is an external validation tool, not bundled with GENDY.
