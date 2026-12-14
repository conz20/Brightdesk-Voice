# CPAL 0.18.3 candidate audit — superseded correction

**Correction — 11 December 2026:** the earlier CPAL 0.18.3 release/tag attribution in this document was incorrect. The official RustAudio release list and crates.io/docs.rs version history identify **CPAL 0.18.2**, published 16 August 2026, as the latest published 0.18.x release. Cargo could not resolve the PR #42 exact `=0.18.3` pin.

Do not use the previous 0.18.3 commit, manifest, changelog or API assertions from this file. The actual integration candidate is CPAL **0.18.2**, tag commit `e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7`. The corrected version-specific source/API review is [CPAL 0.18.2 candidate audit](CPAL-0.18.2-CANDIDATE-AUDIT.md), and the matching adapter guide is [CPAL 0.18.2 microphone adapter](CPAL-0.18.2-MICROPHONE-ADAPTER.md).

Sources checked on 11 December 2026:
- https://github.com/RustAudio/cpal/releases
- https://docs.rs/crate/cpal/latest
- https://github.com/RustAudio/cpal/tree/e1612d5d98152f8dc2a62e1b51ef7cbf4f7f26b7

No 0.18.3 Cargo package is selected or claimed. Keep this correction file only to preserve an audit trail for the superseded, incorrect version note.