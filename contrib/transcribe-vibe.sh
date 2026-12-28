#!/usr/bin/env bash
# Transcriber for RC_TRANSCRIBE: receives the recording path and prints the text.
# Needs ffmpeg and vibe (https://github.com/thewh1teagle/vibe) with a Whisper model.
# Set VOICE_LANGUAGE (pt, en, es): "auto" may guess the wrong language in short recordings.
set -euo pipefail

language="${VOICE_LANGUAGE:-auto}"
model="${VOICE_MODEL:-$HOME/.local/share/github.com.thewh1teagle.vibe/ggml-large-v3-turbo.bin}"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

ffmpeg -nostdin -loglevel error -i "$1" -vn -ac 1 -ar 16000 -c:a pcm_s16le "$work/voice.wav"

vibe transcribe --language "$language" "$model" "$work/voice.wav"
