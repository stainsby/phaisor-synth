#!/usr/bin/env python3
"""Every bit of a packed DX7 voice is accounted for, and the ones we read are the ones that sound.

The mechanical ground truth behind the byte and bit columns of
`docs/reference/dx7-parameter-coverage.md`. It does two things that a person reading a format
document cannot do reliably.

**First, it proves the map is complete.** The map below assigns every parameter to a byte and a run
of bits, taken from Dexed's `Documentation/sysex-format.txt` section F. The script asserts that no
two parameters claim the same bit, that every one of the 128 bytes is reached, and that the
assigned bits plus the spare bits plus the unusable top bit of each byte come to exactly 1,024. A
gap or an overlap is an error, not a warning.

**Second, it proves the map agrees with the instrument**, when given the importer and a scratch
directory. For each bit it flips that bit in a base voice, imports the result, and compares the
saved sound against the unflipped one. A bit the map assigns to a parameter this instrument reads
must change something; a spare bit, or one belonging to a parameter recorded as unread, must not.

    python3 every-bit-is-accounted-for.py                       # the map alone
    python3 every-bit-is-accounted-for.py <import-bank> <scratch>  # the map against the instrument
"""

import pathlib
import shutil
import subprocess
import sys

PACKED = 128
VOICES = 32


def bank_of(voice: bytes) -> bytes:
    """A whole 32-voice bank file carrying the same voice thirty-two times."""
    body = voice * VOICES
    head = bytes([0xF0, 0x43, 0x00, 0x09, 0x20, 0x00])
    return head + body + bytes([(-sum(body)) & 0x7F, 0xF7])


def base_voice(fixed: bool) -> bytearray:
    """A voice with every setting away from the ends of its range, so any flip has room to move."""
    v = bytearray(PACKED)
    for op in range(6):
        b = op * 17
        v[b + 0 : b + 4] = bytes([50, 50, 50, 50])
        v[b + 4 : b + 8] = bytes([50, 50, 50, 50])
        v[b + 8] = 50
        v[b + 9] = 50
        v[b + 10] = 50
        v[b + 11] = 0b0101
        v[b + 12] = 3 | (6 << 3)
        v[b + 13] = 1 | (3 << 2)
        v[b + 14] = 50
        v[b + 15] = (1 if fixed else 0) | (5 << 1)
        v[b + 16] = 50
    v[102:106] = bytes([50, 50, 50, 50])
    v[106:110] = bytes([50, 50, 50, 50])
    v[110] = 4
    v[111] = 5
    v[112:116] = bytes([50, 50, 50, 50])
    v[116] = 1 | (2 << 1) | (3 << 4)
    v[117] = 30
    v[118:128] = b"BASE      "
    return v


def imported(tool: str, scratch: pathlib.Path, voice: bytes) -> str:
    """The saved description this instrument writes for one voice, as text."""
    if scratch.exists():
        shutil.rmtree(scratch)
    scratch.mkdir(parents=True)
    bank = scratch / "one.syx"
    bank.write_bytes(bank_of(bytes(voice)))
    run = subprocess.run([tool, str(bank), "--voice", "1", "--into", str(scratch)],
                         capture_output=True, text=True, check=False)
    written = sorted(scratch.glob("*.phaisor"))
    if not written:
        return f"REFUSED: {run.stdout}{run.stderr}"
    return written[0].read_text()


# (first bit, width, name) within each operator's 17-byte block.
OP = {
    0: [(0, 7, "EG rate 1")], 1: [(0, 7, "EG rate 2")],
    2: [(0, 7, "EG rate 3")], 3: [(0, 7, "EG rate 4")],
    4: [(0, 7, "EG level 1")], 5: [(0, 7, "EG level 2")],
    6: [(0, 7, "EG level 3")], 7: [(0, 7, "EG level 4")],
    8: [(0, 7, "level scaling break point")],
    9: [(0, 7, "level scaling left depth")],
    10: [(0, 7, "level scaling right depth")],
    11: [(0, 2, "level scaling left curve"), (2, 2, "level scaling right curve")],
    12: [(0, 3, "keyboard rate scaling"), (3, 4, "detune")],
    13: [(0, 2, "amplitude modulation sensitivity"), (2, 3, "key velocity sensitivity")],
    14: [(0, 7, "output level")],
    15: [(0, 1, "oscillator mode"), (1, 5, "coarse frequency")],
    16: [(0, 7, "fine frequency")],
}
WHOLE = {
    **{102 + i: [(0, 7, f"pitch EG rate {i+1}")] for i in range(4)},
    **{106 + i: [(0, 7, f"pitch EG level {i+1}")] for i in range(4)},
    110: [(0, 5, "algorithm")],
    111: [(0, 3, "feedback"), (3, 1, "oscillator sync")],
    112: [(0, 7, "LFO speed")], 113: [(0, 7, "LFO delay")],
    114: [(0, 7, "LFO pitch modulation depth")],
    115: [(0, 7, "LFO amplitude modulation depth")],
    116: [(0, 1, "LFO sync"), (1, 3, "LFO waveform"), (4, 3, "pitch modulation sensitivity")],
    117: [(0, 7, "transpose")],
    **{118 + i: [(0, 7, f"voice name character {i+1}")] for i in range(10)},
}

# What the catalogue records as not read. A bit belonging to one of these must change nothing.
#
# **The set is empty, because this instrument reads every one of the 155 settings.** It is kept
# rather than deleted, because what it means is worth saying, and a setting found unread would be
# added to it.
UNREAD: set[str] = set()

# **Two classes of bit are read and still change nothing, and each is explained rather than
# waived.** Without them the check would report every one of these bits as a disagreement. Each
# entry says which bits and why.
#
# 1. **The lowest bit of each operator envelope level, 48 bits.** Not a gap: levels 50 and 51 are
#    the same strength here, and the reference instrument's own envelope renderer gives
#    byte-identical output for those two and different output for 52.
# 2. **The top three bits of the coarse setting on an operator at a fixed pitch, 18 bits.** The
#    reference instrument's own rule, not an omission: a fixed operator takes its power of ten
#    from the coarse setting's bottom two bits, so the other three say nothing.
#
# The voice name's 140 bits and detune on an operator at a fixed pitch, 24 bits, are not excused:
# each is expected to change the saved patch. Detune there follows the reference: nothing at or
# below the neutral setting, and a plain ratio of 0.9625 cents a step above it, reaching 6.7 cents.
# One name bit changes nothing with this script's base voice: byte 127 bit 5 turns the last
# character of `BASE      ` from a space into a NUL, and the importer removes both as trailing
# padding, so the check reports that bit once in each oscillator mode. The same bit in bytes 122 to
# 126 puts a NUL inside the name, and the importer refuses the bank; the check counts a refusal as
# a change.


def silence_is_expected(what, byte, bit, fixed):
    """Whether a bit the map says is read may honestly change nothing."""
    if what.startswith("operator ") and "EG level" in what and bit == 0:
        return True                                   # class 1 — the operator envelope only. The
        # pitch envelope's levels are a different quantity and their lowest bit does change the
        # sound, so matching on "EG level" alone would silence four real bits.
    if fixed and "coarse frequency" in what and bit >= 3:
        return True                                   # class 2
    return False

owner = {}          # (byte, bit) -> parameter
for stored in range(6):
    op = 6 - stored
    for off, fields in OP.items():
        for first, width, name in fields:
            for b in range(first, first + width):
                key = (stored * 17 + off, b)
                assert key not in owner, f"overlap at {key}"
                owner[key] = f"operator {op}: {name}"
for byte, fields in WHOLE.items():
    for first, width, name in fields:
        for b in range(first, first + width):
            key = (byte, b)
            assert key not in owner, f"overlap at {key}"
            owner[key] = name

assigned = len(owner)
top = sum(1 for byte in range(128))                       # bit 7 of every byte
spare = [(byte, bit) for byte in range(128) for bit in range(7)
         if (byte, bit) not in owner]
print(f"bytes covered:     {len(set(b for b, _ in owner)) } distinct, "
      f"range {min(b for b,_ in owner)}-{max(b for b,_ in owner)} of 0-127")
print(f"bits assigned:     {assigned}")
print(f"bit 7 unused:      {top} (sysex data bytes are seven bits)")
print(f"spare bits 0-6:    {len(spare)}")
for byte, bit in spare:
    where = f"operator {6 - byte//17}, byte {byte % 17}" if byte < 102 else f"byte {byte}"
    print(f"   byte {byte} bit {bit}  ({where})")
print(f"total:             {assigned} + {top} + {len(spare)} = {assigned + top + len(spare)} "
      f"of {128*8}")
assert assigned + top + len(spare) == 128 * 8
missing = [b for b in range(128) if not any(k[0] == b for k in owner)]
print(f"bytes with nothing assigned: {missing or 'none'}")
assert not missing

if len(sys.argv) < 3:
    print("\nmap only; pass <import-bank> <scratch> to check it against the instrument")
    raise SystemExit(0)

tool, scratch = sys.argv[1], pathlib.Path(sys.argv[2])
wrong = []
for fixed in (False, True):
    base = base_voice(fixed)
    reference = imported(tool, scratch, base)
    for byte in range(128):
        for bit in range(8):
            flipped = bytearray(base)
            flipped[byte] ^= 1 << bit
            changed = imported(tool, scratch, flipped) != reference
            what = owner.get((byte, bit))
            if what is None:
                expected = False          # spare bit, or the top bit the format never uses
            elif any(name in what for name in UNREAD):
                expected = False          # a parameter the catalogue records as unread
            elif silence_is_expected(what, byte, bit, fixed):
                expected = False          # read, and honestly changes nothing — see the two above
            else:
                expected = True
            if changed != expected:
                wrong.append((("fixed" if fixed else "ratio"), byte, bit,
                              what or "spare", changed, expected))

print(f"\nbits checked against the instrument: {2 * 128 * 8}")
if not wrong:
    print("every bit behaves as the map says")
    raise SystemExit(0)
print(f"{len(wrong)} bit(s) disagree with the map:")
print("| base | byte | bit | the map says | changed the sound? | should it? |")
print("|---|---|---|---|---|---|")
for base_name, byte, bit, what, changed, expected in wrong:
    print(f"| {base_name} | {byte} | {bit} | {what} | "
          f"{'yes' if changed else 'no'} | {'yes' if expected else 'no'} |")
raise SystemExit(1)
