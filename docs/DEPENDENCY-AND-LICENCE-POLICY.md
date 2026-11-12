# Dependency and licence policy

**Status:** no runtime dependency has been approved.

## Admission rules
Every direct and transitive dependency must be reviewed before adoption. Record the exact package, version and immutable source; maintainer/release activity; licence text; transitive licences; security advisories; platform footprint; network, telemetry, update and download behavior; audio persistence; and all notices or redistribution obligations.

A README badge or repository-level licence label is not enough. Review the exact pinned source and bundled assets.

## Runtime restrictions
- No cloud inference or third-party voice APIs.
- No runtime downloads of models, weights, plugins, or executables from third-party hosts.
- No telemetry, analytics, crash reporting, or customer-audio upload.
- No paid runtime services or subscriptions.
- No dependency that requires downgrading an approved Brightdesk toolchain.
- No unreviewed binary blobs or opaque model packages.

## Models and datasets
Source code, model configuration, pretrained weights, and training datasets are separate review items. A permissive code licence does not prove that weights or training data may be used or redistributed. Each artifact needs provenance, hash, source, rights basis, use restrictions, and an offline-delivery decision.

## Candidate register
No runtime dependency is approved.

| Candidate | Evaluation role | Status |
|---|---|---|
| Rust CPAL | Possible cross-platform audio device I/O | Candidate only; exact release, licence, dependency tree, and platform behavior require review |
| MeanVC2 | Research benchmark only | Research lead; code, weights, datasets, dependencies, terms, and offline packaging require separate review |

Listing a candidate does not authorise copying, linking, downloading, or redistribution.

## Toolchain
Recheck the live Brightdesk toolchain contract before creating manifests or build jobs. The known shared baseline is Node.js 24.22.2 and Rust 1.99.1. Do not add Node or Electron to the runtime without a demonstrated need. Electron is not required for this engine repository.

## Licence decision
No open-source licence is selected. Do not add a licence file or publish releases under an assumed licence. The owner must approve repository licensing and contribution terms before public release or external redistribution.

A dependency is admitted only after its evidence is recorded in the provenance register and the pull request identifies the exact approved version and conditions.
