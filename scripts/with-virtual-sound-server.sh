#!/usr/bin/env bash
# Runs a command on Linux with a virtual microphone and speaker, at normal speed.
#
#   scripts/with-virtual-sound-server.sh <command> [arguments]
#
# PulseAudio provides the devices, so sound takes the same path as on a Linux desktop. The
# microphone plays a generated tone. VIRTUAL_SPEAKER_FILE names the recording of the speaker.
# Needs the packages pulseaudio, pulseaudio-utils and libasound2-plugins.
set -euo pipefail
work="$(mktemp -d)"
export XDG_RUNTIME_DIR="$work/runtime"
mkdir -m 700 "$XDG_RUNTIME_DIR"
jobs_started=()
cleanup() {
  for job in "${jobs_started[@]}"; do kill "$job" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

pulseaudio --daemonize=no --exit-idle-time=-1 -n \
  --load="module-native-protocol-unix" \
  --load="module-null-sink sink_name=microphone" \
  --load="module-null-sink sink_name=speaker" 2>"$work/pulseaudio.log" &
jobs_started+=($!)
for _ in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.2; done
pactl set-default-source microphone.monitor
pactl set-default-sink speaker

node -e '
  const samples = new Int16Array(48000 * 600);
  for (let i = 0; i < samples.length; i++) samples[i] = 12000 * Math.sin(i * 2 * Math.PI * 220 / 48000);
  require("node:fs").writeFileSync(process.argv[1], Buffer.from(samples.buffer));
' "$work/tone.raw"
pacat --playback --device=microphone --raw --format=s16le --rate=48000 --channels=1 "$work/tone.raw" &
jobs_started+=($!)
export VIRTUAL_SPEAKER_FILE="$work/speaker.raw"
pacat --record --device=speaker.monitor --raw --format=s16le --rate=48000 --channels=2 > "$VIRTUAL_SPEAKER_FILE" &
jobs_started+=($!)

"$@"
