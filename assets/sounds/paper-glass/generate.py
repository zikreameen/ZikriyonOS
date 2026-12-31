#!/usr/bin/env python3
"""Deterministically synthesize the built-in Paper Glass UI WAV cues.

Uses only Python's standard library. Output: PCM signed 16-bit little-endian,
mono, 22050 Hz. No runtime decoder or third-party audio package is required.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import struct
import wave

RATE = 22050
FORMAT = "PCM_16_MONO"
CUES = (
    ("open_os.wav", 12789, ((523.25, 0.00, 0.22), (659.25, 0.22, 0.22),
                           (783.99, 0.44, 0.22), (1046.50, 0.66, 0.34))),
    ("window_open.wav", 3969, ((659.25, 0.00, 0.45), (880.00, 0.45, 0.55))),
    ("popup_open.wav", 4851, ((587.33, 0.00, 0.48), (783.99, 0.48, 0.52))),
    ("notify.wav", 5292, ((659.25, 0.00, 0.50), (783.99, 0.50, 0.50))),
    ("alert.wav", 7497, ((880.00, 0.00, 0.34), (698.46, 0.34, 0.33),
                         (587.33, 0.67, 0.33))),
    ("sleep.wav", 12128, ((783.99, 0.00, 1.00),)),
    ("restart.wav", 9261, ((392.00, 0.00, 0.30), (523.25, 0.30, 0.30),
                           (659.25, 0.60, 0.40))),
    ("shutdown.wav", 12128, ((783.99, 0.00, 0.34), (587.33, 0.34, 0.33),
                             (392.00, 0.67, 0.33))),
)

def synthesize(name: str, frames: int, segments: tuple[tuple[float, float, float], ...]) -> bytes:
    samples = bytearray()
    phase = 0.0
    fade = max(1, int(RATE * 0.018))
    for i in range(frames):
        t = i / frames
        segment = segments[-1]
        for candidate in segments:
            if t < candidate[1] + candidate[2]:
                segment = candidate
                break
        freq, start, span = segment
        local = max(0.0, min(1.0, (t - start) / max(span, 1e-9)))
        if name == "sleep.wav":
            freq = 783.99 - 392.00 * t
        elif name == "shutdown.wav":
            if t < 0.34:
                freq = 783.99
            elif t < 0.67:
                freq = 587.33
            else:
                freq = 392.00
        elif name == "alert.wav":
            if t < 0.34:
                freq = 880.00
            elif t < 0.67:
                freq = 698.46
            else:
                freq = 587.33
        attack = min(1.0, local * 12.0)
        release = min(1.0, (1.0 - local) * 9.0)
        envelope = min(attack, release)
        if name in ("sleep.wav", "shutdown.wav"):
            envelope *= max(0.0, 1.0 - t) ** 0.8
        phase += (2.0 * math.pi * freq) / RATE
        fundamental = math.sin(phase)
        overtone = math.sin(phase * 2.0) * 0.18
        value = int(max(-32767, min(32767, (fundamental + overtone) * envelope * 6900)))
        samples.extend(struct.pack("<h", value))
    return bytes(samples)

def write_wav(path: str, pcm: bytes) -> int:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with wave.open(path, "wb") as wav:
        wav.setnchannels(1)
        wav.setsampwidth(2)
        wav.setframerate(RATE)
        wav.writeframes(pcm)
    return os.path.getsize(path)

def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", default=os.path.dirname(os.path.abspath(__file__)))
    args = parser.parse_args()
    os.makedirs(args.output_dir, exist_ok=True)
    manifest = {
        "format": FORMAT,
        "sample_rate_hz": RATE,
        "channels": 1,
        "bits_per_sample": 16,
        "decoder_required": False,
        "cues": [],
    }
    for name, frames, segments in CUES:
        pcm = synthesize(name, frames, segments)
        size = write_wav(os.path.join(args.output_dir, name), pcm)
        manifest["cues"].append({
            "file": name,
            "frames": frames,
            "duration_ms": round(frames * 1000 / RATE, 3),
            "bytes": size,
        })
    manifest_path = os.path.join(args.output_dir, "manifest.json")
    with open(manifest_path, "w", encoding="utf-8", newline="\n") as stream:
        json.dump(manifest, stream, indent=2, sort_keys=True)
        stream.write("\n")
    print("Paper Glass sound assets:")
    for cue in manifest["cues"]:
        print(f'  {cue["file"]}: {cue["bytes"]} bytes')
    print(f"  manifest.json: {os.path.getsize(manifest_path)} bytes")

if __name__ == "__main__":
    main()
