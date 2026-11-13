# ADR 0003: Do not adopt k4a-sys-temp for Brightdesk

- **Status:** Accepted
- **Date:** 2026-11-13
- **Scope:** Brightdesk-Voice and shared Brightdesk repository architecture

## Context

Brightdesk-Voice is the shared, local-first microphone dictation engine for the ten approved Brightdesk products. Its device layer is intended to work through the operating system's audio backends on Windows, macOS, and Linux. Speech recognition and multilingual language coverage sit above that audio-capture boundary.

The reviewed repository, [storytold/k4a-sys-temp](https://github.com/storytold/k4a-sys-temp), is a Rust binding for the **Microsoft Azure Kinect Sensor SDK**. It is a device-specific camera/depth-sensor binding, not a speech-recognition engine or a general microphone API.

The repository's own README says, "This fork is a hack. Do not use." It describes its only notable change as a `build.rs` target-path adjustment and says the upstream `k4a-sys` branch already contains that fix. The fork vendors Azure Kinect SDK 1.3 libraries and expects additional system SDK libraries on Linux or Windows. It does not provide a macOS implementation.

Microsoft's lifecycle page records the Azure Kinect SDK retirement date as **17 August 2024**: https://learn.microsoft.com/en-us/lifecycle/products/azure-kinect-sdk

The current Brightdesk-Voice architecture already places microphone device enumeration and capture in a provider-independent device layer, with CPAL as the prototype audio backend. The Voice, Engine, and Suite default branches contain no `k4a` or Kinect integration.

## Decision

1. Do not depend on, vendor, or copy `k4a-sys-temp` into Brightdesk.
2. Do not create a `Brightdesk-Kinect` repository for the current Suite or dictation work.
3. Keep ordinary microphone capture in Brightdesk-Voice's operating-system audio layer. A device-specific depth-camera SDK is not required when the operating system exposes an input as a normal audio device.
4. Do not claim Azure Kinect microphone compatibility without physical-device testing through the selected operating-system audio backend on each target platform.
5. Keep sign-language and other camera-based visual-language work separate from microphone ASR, as established in [ADR 0002](0002-multilingual-language-catalogue-and-model-adapters.md). This decision does not exclude sign languages from Brightdesk's broader language goals.
6. Revisit camera/sensor integration only when there is an approved, concrete visual-language use case and a separate review of supported hardware, active SDK maintenance, cross-platform coverage, consent, privacy, and dataset/model rights.

## Options considered

### Adopt the temporary fork and create a Brightdesk-specific repository

Rejected. The fork explicitly warns against use, is specific to a retired Azure Kinect SDK, and does not meet Brightdesk's cross-platform microphone-dictation requirements.

### Copy only its `build.rs` adjustment into Brightdesk-Engine

Rejected. The fork's README says the upstream branch already contains the target fix. Brightdesk has no current Azure Kinect consumer, so copying the build logic would add an unused native dependency rather than solve an existing problem.

### Keep the current provider-independent audio path

Accepted. It keeps microphone capture separate from speech models and avoids a sensor-specific dependency. If an operating system exposes a camera's microphone array as a normal audio input, that input can be evaluated through the same audio-backend path without adding the camera's depth-sensor SDK.

### Create a future, hardware-neutral visual-language project

Deferred. A camera-based language capability needs a defined use case, camera consent and privacy design, lawful evaluation data, and verified device support before a repository or SDK is selected.

## Consequences

**Benefits**
- No dependency on a retired Microsoft SDK.
- No unnecessary repository or product-scope expansion.
- Brightdesk-Voice remains focused on local, multilingual microphone dictation.
- Camera-based language work remains a distinct design rather than being tied to one discontinued sensor.

**Costs and limitations**
- Brightdesk will not consume Azure Kinect depth, colour, calibration, or body-tracking streams through this integration.
- No Azure Kinect microphone compatibility is implied; standard audio-device enumeration must be tested on real hardware before support is claimed.
- A future visual-language capability will require its own approved architecture and verification work.

## Follow-up

No code or dependency change is required for the current Brightdesk-Voice implementation. Reopen this decision only against a specific approved camera-based use case and current hardware/SDK evidence.
