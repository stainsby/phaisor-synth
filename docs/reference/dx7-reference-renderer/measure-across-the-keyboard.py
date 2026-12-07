#!/usr/bin/env python3
"""Measure how the reference instrument changes an operator's strength across the keyboard.

One of the two settings checks in `docs/reference/dx7-reference-renderer.md`. It is not part of
the instrument's build, and nothing under `crates/` depends on it.

What it does: builds banks holding one sound with a single heard operator, differing only in the
five settings that say how its strength changes across the keyboard, renders each at a range of
notes with the reference renderer, and prints how loud each rendering came out relative to the same
sound with those settings at nothing. That ratio is the gain being reproduced, and it is measured
from rendered sound rather than read out of anybody's source.

Usage:
    measure-across-the-keyboard.py <render command>
"""

import math
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

PACKED = 128
HEADER = 6
VOICES = 32

# Where the five settings sit inside one operator's seventeen packed bytes.
BREAK_POINT, LEFT_DEPTH, RIGHT_DEPTH, CURVES = 8, 9, 10, 11
OUTPUT_LEVEL = 14

SAMPLE_RATE = 44100.0

# The stretch of each rendering that is measured: past the attack, and short of the release.
FROM, LENGTH = 8_000, 24_000


def one_operator(output: int, break_point: int, left: int, right: int, curves: int) -> bytes:
    """One packed sound: operator 1 heard alone at a plain ratio, the other five silent."""
    out = bytearray()
    for stored in range(6):
        # The file stores operator 6 first and operator 1 last, so the last one written is the
        # heard one.
        heard = stored == 5
        out += bytes([99, 99, 99, 60])  # rates: arrive at once, hold, fall
        out += bytes([99, 99, 99, 0])  # levels: full while held
        out += bytes([break_point if heard else 0, left if heard else 0, right if heard else 0])
        out += bytes([curves if heard else 0])
        out += bytes([7 << 3])  # no rate scaling, detune neutral
        out += bytes([0])  # no loudness wobble, no velocity following
        out += bytes([output if heard else 0])
        out += bytes([1 << 1])  # follows the note, coarse 1
        out += bytes([0])  # fine 0
    out += bytes([99, 99, 99, 99, 50, 50, 50, 50])  # a pitch envelope that does nothing
    out += bytes([0])  # arrangement 1, where operator 1 is heard
    out += bytes([0])  # no feedback, no oscillator sync
    out += bytes([35, 0, 0, 0])  # the slow wobble, at no depth
    out += bytes([0])
    out += bytes([24])  # no transpose
    out += b"KLSTEST   "
    assert len(out) == PACKED, len(out)
    return bytes(out)


def bank_of(sound: bytes) -> bytes:
    voices = sound + one_operator(0, 0, 0, 0, 0) * (VOICES - 1)
    bank = bytearray([0xF0, 0x43, 0x00, 0x09, 0x20, 0x00]) + voices
    bank.append((128 - (sum(voices) & 0x7F)) & 0x7F)
    bank.append(0xF7)
    return bytes(bank)


def loudness(path: Path) -> float:
    """How loud a rendering is over the measured stretch, as a root-mean-square."""
    data = path.read_bytes()
    at = data.find(b"data")
    length = struct.unpack("<I", data[at + 4 : at + 8])[0]
    body = data[at + 8 : at + 8 + length]
    values = [v for (v,) in struct.iter_unpack("<f", body)][FROM : FROM + LENGTH]
    if not values:
        return 0.0
    return math.sqrt(sum(v * v for v in values) / len(values))


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit(f"usage: {sys.argv[0]} <render command>")
    render = Path(sys.argv[1])

    # Break point 39 in the file's numbering is the note this instrument calls 60, middle C, if the
    # offset of 21 read from the reference instrument's source is right. That is what the first
    # block below tests, and it is tested by where the change actually starts rather than by
    # reading the source again.
    cases = [
        ("right side, evenly, deepest", 60, 39, 0, 99, 0b0000),
        ("right side, curved, deepest", 60, 39, 0, 99, 0b0100),
        ("right side, evenly, halfway", 60, 39, 0, 50, 0b0000),
        ("left side, evenly, deepest", 60, 39, 99, 0, 0b0000),
        ("both sides louder, evenly", 40, 39, 99, 99, 0b1111),
        ("right side louder, at full output", 99, 39, 0, 99, 0b1100),
    ]
    notes = [36, 48, 55, 60, 63, 72, 84, 96]

    with tempfile.TemporaryDirectory() as work:
        here = Path(work)

        def render_at(bank: bytes, note: int) -> float:
            syx, wav = here / "b.syx", here / "o.wav"
            syx.write_bytes(bank)
            subprocess.run(
                [str(render), str(syx), "1", str(note), "99", "1.0", "1.2", str(wav)],
                check=True,
                capture_output=True,
            )
            return loudness(wav)

        for label, output, break_point, left, right, curves in cases:
            plain = bank_of(one_operator(output, break_point, 0, 0, curves))
            scaled = bank_of(one_operator(output, break_point, left, right, curves))
            print(f"\n{label} — output level {output}, break point {break_point}")
            print("  note   gain (dB)   gain (units of an eighth of a doubling)")
            for note in notes:
                before, after = render_at(plain, note), render_at(scaled, note)
                if before <= 0.0 or after <= 0.0:
                    print(f"  {note:4d}    silent")
                    continue
                decibels = 20.0 * math.log10(after / before)
                units = decibels / (20.0 * math.log10(2.0) / 8.0)
                print(f"  {note:4d}   {decibels:+8.3f}   {units:+8.2f}")


if __name__ == "__main__":
    main()
