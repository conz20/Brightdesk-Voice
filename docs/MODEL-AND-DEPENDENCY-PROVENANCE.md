# Model and dependency provenance register

Entries marked candidate or pending are not approved for production, redistribution, or runtime use.

## Audio I/O candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| Rust CPAL | Possible cross-platform device I/O adapter | https://github.com/RustAudio/cpal | Exact version/commit, licence text, transitive dependencies, security, and platform behavior | Not approved |

## Voice-conversion research candidates

| Item | Role | Source | Missing evidence | Decision |
|---|---|---|---|---|
| MeanVC2 | Research benchmark for streaming latency and quality only | https://github.com/MeanVC/MeanVC2 | Exact code commit, code licence, weights, training-data terms, dependencies, model terms, hashes, compatibility, and offline packaging | Not approved |

## Excluded reference material
The archived Storytold realtime-voice-conversion project may be consulted only for high-level lessons. Its repository does not establish source reuse rights. Do not copy or fork its code, assets, models, or documentation.

## Required record for each candidate
1. Exact name, version, immutable commit or artifact identifier.
2. Canonical source and retrieval date.
3. SHA-256 hash for each source archive or binary.
4. Exact licence text, copyright notices, attribution, and redistribution obligations.
5. Model-weight licence, training-data provenance, and use restrictions, where applicable.
6. Full dependency tree and notices.
7. Security review and known vulnerabilities.
8. Platform, architecture, accelerator, and toolchain compatibility.
9. Network behavior and reproducible offline build/execution evidence.
10. Artifact size, storage implications, and approved delivery channel.
11. Reviewer, decision date, conditions, and rejection rationale if applicable.

A code licence does not automatically cover model weights or training datasets. A benchmark result is meaningful only with hardware, configuration, input conditions, and measurement method.
