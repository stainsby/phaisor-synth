#!/usr/bin/env python3
"""Measure what the reference instrument's transpose setting actually does.

One of the two settings checks in `docs/reference/dx7-reference-renderer.md`. It is not part of
the instrument's build, and nothing under `crates/` depends on it.

What it does: takes one sound from a bank, writes copies of the bank differing only in the
transpose byte, renders each with the reference renderer, and measures the pitch of each
rendering. The claim under test is that the setting shifts by whole semitones with 24 meaning
no shift.

Usage:
    measure-transpose.py <render command> <bank.syx> <voice 1-32> <note>
"""

import cmath
import math
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

# Where transpose sits inside one packed sound, and how many bytes a packed sound is. From
# Dexed's own `sysex-format.txt`, which is the authority this project's importer was written
# against.
TRANSPOSE_BYTE = 117
PACKED = 128
HEADER = 6

# The setting that means no shift at all.
CENTRE = 24

SAMPLE_RATE = 44100.0

# Far enough into the note to be past the attack, and a power of two long enough that a low
# note's fundamental is resolved rather than guessed at.
MEASURE_FROM = 20_000
WINDOW = 16_384


def with_transpose(bank: bytes, voice: int, transpose: int) -> bytes:
    """The same bank with one sound's transpose changed, and its checksum made right again."""
    out = bytearray(bank)
    out[HEADER + (voice - 1) * PACKED + TRANSPOSE_BYTE] = transpose
    total = sum(out[HEADER : HEADER + PACKED * 32]) & 0x7F
    out[4102] = (128 - total) & 0x7F
    return bytes(out)


def samples(path: Path) -> list[float]:
    """The samples of a 32-bit floating point WAV file, as the reference renderer writes them."""
    data = path.read_bytes()
    at = data.find(b"data")
    length = struct.unpack("<I", data[at + 4 : at + 8])[0]
    body = data[at + 8 : at + 8 + length]
    return [v for (v,) in struct.iter_unpack("<f", body)]


def fft(values: list[complex]) -> list[complex]:
    """A plain radix-2 fast Fourier transform. The length must be a power of two."""
    n = len(values)
    if n == 1:
        return values
    even = fft(values[0::2])
    odd = fft(values[1::2])
    turn = [cmath.exp(-2j * math.pi * k / n) * odd[k] for k in range(n // 2)]
    return [even[k] + turn[k] for k in range(n // 2)] + [
        even[k] - turn[k] for k in range(n // 2)
    ]


# How strong a peak must be, against the strongest in the rendering, to be taken for the
# fundamental rather than for noise. A twentieth is 26 decibels down, which is well below any
# real partial and well above the skirts around one.
FUNDAMENTAL_SHARE = 0.05

# The lowest frequency that can be a note's fundamental here, in cycles a second. Below this is
# the window's own leakage around zero, which is strong, is not a partial of anything, and was
# picked as the fundamental for two of the nine settings before this floor existed. Two octaves
# below middle C is 65 cycles a second, so this is well clear of anything real.
LOWEST_HZ = 20.0


def pitch_of(path: Path) -> float:
    """The lowest strongly-present frequency in one rendering, in cycles a second.

    **The lowest and not the strongest, which is what this measured at first.** These are
    instrument sounds, and in a brass sound the second harmonic is routinely louder than the
    first; taking the strongest peak reported four of nine settings exactly one octave out,
    which looked like a pitch fault in the thing being measured and was a fault in the measuring.

    Interpolated between neighbouring bins, because the bin spacing here is 2.7 cycles a second
    and the shifts being measured are a great deal finer than a whole bin at low notes.
    """
    values = samples(path)[MEASURE_FROM : MEASURE_FROM + WINDOW]
    if len(values) < WINDOW:
        raise SystemExit(f"{path}: only {len(values)} samples where {WINDOW} are needed")
    window = [0.5 - 0.5 * math.cos(2 * math.pi * i / WINDOW) for i in range(WINDOW)]
    spectrum = [abs(v) for v in fft([complex(values[i] * window[i]) for i in range(WINDOW)])]
    half = spectrum[: WINDOW // 2]
    lowest = int(LOWEST_HZ * WINDOW / SAMPLE_RATE)
    floor = max(half[lowest:]) * FUNDAMENTAL_SHARE
    peak = next(
        k
        for k in range(lowest, len(half) - 1)
        if half[k] >= floor and half[k] >= half[k - 1] and half[k] >= half[k + 1]
    )
    before, here, after = half[peak - 1], half[peak], half[peak + 1]
    divisor = before - 2 * here + after
    offset = 0.5 * (before - after) / divisor if divisor else 0.0
    return (peak + offset) * SAMPLE_RATE / WINDOW


def main() -> None:
    if len(sys.argv) != 5:
        raise SystemExit(f"usage: {sys.argv[0]} <render command> <bank.syx> <voice> <note>")
    render, bank_path, voice, note = (
        Path(sys.argv[1]),
        Path(sys.argv[2]),
        int(sys.argv[3]),
        sys.argv[4],
    )
    bank = bank_path.read_bytes()

    with tempfile.TemporaryDirectory() as work:
        here = Path(work)
        measured = {}
        for setting in [0, 6, 12, 18, 24, 30, 36, 42, 48]:
            syx = here / f"{setting}.syx"
            wav = here / f"{setting}.wav"
            syx.write_bytes(with_transpose(bank, voice, setting))
            subprocess.run(
                [str(render), str(syx), str(voice), note, "99", "1.0", "1.5", str(wav)],
                check=True,
                capture_output=True,
            )
            measured[setting] = pitch_of(wav)

        base = measured[CENTRE]
        print(f"{bank_path.name} voice {voice}, note {note}, reference renderer")
        print()
        print("setting   pitch (Hz)   semitones from centre   expected   error")
        for setting, hz in sorted(measured.items()):
            moved = 12 * math.log2(hz / base)
            expected = setting - CENTRE
            print(
                f"  {setting:3d}    {hz:9.3f}          {moved:+8.4f}          {expected:+3d}"
                f"     {moved - expected:+8.4f}"
            )


if __name__ == "__main__":
    main()
