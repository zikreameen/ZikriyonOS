#!/usr/bin/env python3
"""Validate generated Paper Glass PCM assets and their deterministic manifest."""
import json
import os
import sys
import wave

root = sys.argv[1] if len(sys.argv) > 1 else "/tmp/paper-glass-sounds"
expected = {
    "open_os.wav": 25622,
    "window_open.wav": 7982,
    "popup_open.wav": 9746,
    "notify.wav": 10628,
    "alert.wav": 15038,
    "sleep.wav": 24300,
    "restart.wav": 18566,
    "shutdown.wav": 24300,
}
with open(os.path.join(root, "manifest.json"), encoding="utf-8") as stream:
    manifest = json.load(stream)
assert manifest["sample_rate_hz"] == 22050
assert manifest["channels"] == 1
assert manifest["bits_per_sample"] == 16
assert manifest["decoder_required"] is False
assert len(manifest["cues"]) == 8
for name, expected_size in expected.items():
    path = os.path.join(root, name)
    assert os.path.isfile(path), name
    assert os.path.getsize(path) == expected_size, (name, os.path.getsize(path))
    with wave.open(path, "rb") as wav:
        assert wav.getnchannels() == 1
        assert wav.getsampwidth() == 2
        assert wav.getframerate() == 22050
        assert wav.getnframes() > 0
        assert wav.getcomptype() == "NONE"
    entry = next(item for item in manifest["cues"] if item["file"] == name)
    assert entry["bytes"] == expected_size
print("validated 8 deterministic 16-bit mono PCM WAV cues")
print("total WAV payload: %d bytes" % sum(expected.values()))
