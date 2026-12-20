#!/usr/bin/env bash
# Runs a full conversion session on Linux without sound hardware.
#
# ALSA plays a generated tone as the microphone and writes the speaker to a file. The model
# is made of random numbers. This does not test a real device or how a voice sounds.
set -euo pipefail
cd "$(dirname "$0")/.."
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/models"

node -e '
  const samples = new Int16Array(48000 * 60);
  for (let i = 0; i < samples.length; i++) samples[i] = 12000 * Math.sin(i * 2 * Math.PI * 220 / 48000);
  require("node:fs").writeFileSync(process.argv[1], Buffer.from(samples.buffer));
' "$work/microphone.raw"

cat > "$work/asound.conf" <<CONF
pcm.paced { type null }
pcm.microphone {
  type file
  slave.pcm paced
  file "/dev/null"
  infile "$work/microphone.raw"
  format raw
}
pcm.speaker { type file slave.pcm paced file "$work/speaker.raw" format raw }
pcm.!default {
  type asym
  playback.pcm { type plug slave.pcm speaker }
  capture.pcm { type plug slave { pcm microphone format S16_LE rate 48000 channels 1 } }
}
ctl.!default { type hw card 0 }
CONF

export ALSA_CONFIG_PATH="$work/asound.conf"
export BRIGHTDESK_VOICE_MODEL_DIRECTORY="$work/models"
export VIRTUAL_SPEAKER_FILE="$work/speaker.raw"
cargo test --manifest-path native-host/Cargo.toml --features rvc-cpu "$@" -- --ignored --exact --nocapture \
  rvc_conversion::tests::a_session_converts_from_a_virtual_microphone_to_a_virtual_speaker
