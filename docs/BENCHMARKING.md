# Benchmarking method

**Status:** measurement plan; no performance result is claimed.

## Metrics
Every run should report:
- End-to-end input-to-output latency: median, p95, p99, and maximum.
- Processing real-time factor.
- CPU utilization and peak resident memory.
- GPU utilization and memory, where applicable.
- Input/output frame counts and sample format.
- Underruns, overruns, dropped frames, and device resets.
- Startup and warm-up time, separate from steady state.
- Quality measurements and the exact evaluation method when conversion is tested.

## Test conditions
Record CPU, RAM, GPU, OS build, audio device, driver, sample rate, channel count, sample format, buffer size, power mode, and background workload. State whether the run was cold-started or warmed up. Do not compare results from different hardware/configurations as directly equivalent.

## Repeatability
- Use deterministic test signals for audio I/O correctness.
- Run repeated trials and publish the sample count.
- Separate device-loop latency from provider processing latency.
- Report failed runs and dropouts; do not silently discard them.
- Include measurement-tool versions and exact test commit.

## Privacy
Use generated signals or approved synthetic fixtures. Do not commit personal recordings, customer audio, voice samples, transcripts, or derived embeddings. Benchmark output must contain measurements and configuration only.

## Acceptance thresholds
No latency or quality threshold is set here. Agree on thresholds before evaluating a candidate for acceptance, based on representative hardware and a defined use case.
