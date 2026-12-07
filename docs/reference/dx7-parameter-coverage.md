# Every parameter in a DX7 patch, and how far this instrument supports it

> Inherited and background material, cited rather than obeyed. Written towards full support of
> every DX7 patch over time, from the most important parameters to the least.

## Sources

- **Dexed's `Documentation/sysex-format.txt`**, sections D and F: the parameter list and the packed
  layout. A 1993 compilation by Ewan A. Macpherson from the DX7 MIDI Data Format Sheet, a Keyboard
  article of January 1987, and the output of Macpherson's own DX7. This is what the importer was
  written against.
- **Ted Felix, `http://tedfelix.com/yamaha-dx7/index.html`**: the counts of how often the factory
  patches use each parameter. The site serves plain HTTP only, and a fetching tool that insists on
  HTTPS fails on it.
- **`hexter`, a DX7 emulator for Linux**, which Felix says "plays the real patches and sounds like
  the real thing": a second reference this project could measure against, independent of Dexed. Not
  tried.
- **A collection of 41 DX7 banks, 1,312 patches**: the eight Yamaha ROM banks and 33 banks of other
  people's work. "The library" below means this collection. It is not supplied with this project.

## How a DX7 voice is laid out

A single-voice dump carries the 155 parameters as 155 plain bytes, one each, numbered 0 to 154. A
bulk dump carries thirty-two voices as 128 packed bytes each, with several small parameters sharing a
byte. A `.syx` bank file is the bulk form, so every byte position below is a position in the packed
128.

| Bytes | What |
|---|---|
| 0–16 | Operator 6 |
| 17–33 | Operator 5 |
| 34–50 | Operator 4 |
| 51–67 | Operator 3 |
| 68–84 | Operator 2 |
| 85–101 | Operator 1 |
| 102–127 | The whole sound |

The operators are stored in reverse order, operator 6 first. Each byte is a MIDI data byte, so only
its lowest seven bits carry anything; bits are counted from the lowest as bit 0.

Operator on/off is in neither dump. The format documentation lists it as a 156th item and states
that it "is not stored with the voice, and is only transmitted or received while editing a voice". A
bank file cannot say which operators are switched on, so this instrument marks every imported
operator present.

## What is supported

155 parameters: 21 for each of six operators, plus 29 for the patch as a whole.

- **Read:** the importer takes it out of the file and into the patch it builds.
- **Heard:** it changes the audio output.
- **Saved:** it survives being written to this instrument's own patch file and read back.
- **UI - Shown:** its value is visible on screen.
- **UI - Editable:** it can be changed on screen.

### Per operator, six times over

Positions are within the operator's own 17-byte block, so operator 6's detune is packed byte 12 and
operator 1's is packed byte 97.

| Byte, bits | Parameter | Range | Read | Heard | Saved | UI - Shown | UI - Editable |
|---|---|---|---|---|---|---|---|
| 0–3 | Envelope rates 1 to 4 | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 4–7 | Envelope levels 1 to 4 | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 8 | Keyboard level scaling break point | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 9 | Keyboard level scaling left depth | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 10 | Keyboard level scaling right depth | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 11, bits 0–1 | Keyboard level scaling left curve | 0–3 | Yes | Yes | Yes | Yes | Yes |
| 11, bits 2–3 | Keyboard level scaling right curve | 0–3 | Yes | Yes | Yes | Yes | Yes |
| 12, bits 0–2 | Keyboard rate scaling | 0–7 | Yes | Yes | Yes | Yes | Yes |
| 12, bits 3–6 | Detune | 0–14 | Yes | Yes | Yes | Yes¹ | Yes¹ |
| 13, bits 0–1 | Amplitude modulation sensitivity | 0–3 | Yes | Yes | Yes | Yes | Yes |
| 13, bits 2–4 | Key velocity sensitivity | 0–7 | Yes | Yes | Yes | Yes | Yes |
| 14 | Output level | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 15, bit 0 | Oscillator mode: follows the note, or fixed | 0–1 | Yes | Yes | Yes | Yes | Yes |
| 15, bits 1–5 | Coarse frequency | 0–31 | Yes | Yes | Yes | Yes | Yes |
| 16 | Fine frequency | 0–99 | Yes | Yes | Yes | Yes | Yes |

¹ Detune is read, heard, saved and reachable on screen for every operator, and it follows a
different rule in each oscillator mode. An operator in ratio mode is detuned exactly, the shift
shrinking as the note rises. An operator in fixed-frequency mode is shifted by a plain ratio, the
same number of cents at every pitch, above the neutral setting, and not at all at or below it, so
eight of the fifteen positions sound alike on such an operator. Both are the reference's own rules.
The footnote is here because one control covers two rules, not because anything is missing.

All fifteen positions are offered for a fixed-frequency operator, not only the seven that have an
effect, so that a patch imported with a fixed-frequency operator detuned flat comes back reading what
it carries. Narrowing the control would rewrite such a patch on loading it. The interface greys out
the control and states that it has no effect at that position, as it does for Level, Modulation and
Feedback.

The control is offered for a fixed-frequency operator. The reference packs detune
in the same four bits whichever oscillator mode an operator is in, so the setting exists in both
modes even though a fixed-frequency operator has no frequency ratio to sit either side of.

A fixed-frequency operator's detune is applied, played and saved. The reference's
source gives the shift as under a cent a step, which is correct per step; but measured through all
fifteen settings at two pitches a decade apart, the shift is nothing at or below neutral and 6.74
cents at the furthest setting, which beats audibly against an undetuned operator. 126 of the 1,312
patches in the library have a fixed-frequency operator detuned upward.

Measuring at two pitches is what established that the shift is a ratio rather than a fixed number of
hertz: it came out the same in cents at both, and ten times larger in hertz at the higher one. No
reading of the source alone settles that.

Six bits of every operator block are spare: byte 11 bits 4 to 6, byte 13 bits 5 and 6, and byte
15 bit 6, thirty-six across the six operators.

### The whole sound

| Byte, bits | Parameter | Range | Read | Heard | Saved | UI - Shown | UI - Editable |
|---|---|---|---|---|---|---|---|
| 102–105 | Pitch envelope rates 1 to 4 | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 106–109 | Pitch envelope levels 1 to 4 | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 110, bits 0–4 | Algorithm | 0–31 | Yes | Yes | Yes | Yes | Yes |
| 111, bits 0–2 | Feedback | 0–7 | Yes | Partial² | Yes | Yes | Yes |
| 111, bit 3 | Oscillator sync | 0–1 | Yes | Yes | Yes | Yes | Yes |
| 112 | LFO speed | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 113 | LFO delay | 0–99 | Yes | Yes⁴ | Yes | Yes | Yes |
| 114 | LFO pitch modulation depth | 0–99 | Yes | Yes³ | Yes | Yes | Yes |
| 115 | LFO amplitude modulation depth | 0–99 | Yes | Yes | Yes | Yes | Yes |
| 116, bit 0 | LFO sync | 0–1 | Yes | Yes⁴ | Yes | Yes | Yes |
| 116, bits 1–3 | LFO waveform | 0–5 | Yes | Yes | Yes | Yes | Yes |
| 116, bits 4–6 | Pitch modulation sensitivity | 0–7 | Yes | Yes | Yes | Yes | Yes |
| 117 | Transpose | 0–48 | Yes | Yes | Yes | Yes | Yes |
| 118–127 | Voice name | 10 characters | Yes | n/a | Yes⁵ | Yes | Yes |

² Feedback at settings 6 and 7 is reached but is not sample-exact. All eight settings are
available and sound right; the reference's exact samples at the top two are not reproduced, and
nobody reproduces them.

³ The LFO's pitch modulation depth is within half a per cent of the reference at every setting,
on every waveform, as measured on 2026-08-22 by rendering both instruments and reading the
modulation depth out of the renders, at eleven depths from 5 to 99 for each of the five waveforms
whose depth can be read. The sine and the square agree to within 0.07%; the triangle and the two
saws read between 0.1% and 0.5% short.

Where that residue is not, and where it probably is: it is not in the closed forms. A test compares
each of them against a numerical sum reached by a different route, and they agree to five parts in a
hundred thousand, a hundredfold better than the residue. What remains is the measurement or
something else in the chain, and the likeliest place is the measurement: the three waveforms showing
it are the three that reach their extremes at a single instant, where a depth read from the gaps
between zero crossings has least to work with, and the two waveforms that hold their extremes show
no residue at all. That last step is an inference, not a measurement. The figures were first
measured on 2026-08-20 and measured again on 2026-08-22, after the change described next.

The depth is expressed in octaves, so the pitch the reference asks for is two raised to the
modulation. A linearisation at the centre is symmetric where the true response is not: the peak falls
short, the trough overshoots by more, and the modulation comes out up to 23% too wide at the largest
setting. This instrument uses the integral of two raised to the modulation itself in place of a
linearisation: exact for five of the six waveforms, and a series for the sine whose truncation is
below 1e-11 of a cycle's integral. With the linearisation the error was in the same direction and
of the same size on every waveform, including those whose integrals are elementary, so it was not a
fault of the smooth waveform.

A consequence to expect: deep LFO pitch modulation runs sharp on average. Two raised to a
modulation that is symmetric in octaves is not symmetric in frequency, so the average pitch across a
cycle sits above the centre. The reference instrument does the same, for the same reason. **What it
cost:** the whole library moved slightly closer, within 1 dB of the reference on 77.6% of
measurements against 77.1% before, and the modulation became three to twelve times more expensive
to compute, which is 0.1% to 0.7% of real time per voice, as measured on 2026-08-22.

⁴ LFO key sync is honoured in both of its functions. The setting decides both where the LFO
starts and whether it restarts at all. On, it restarts with the first note of a phrase; off, it runs
freely regardless of the keyboard. Two differences from the DX7 hardware remain, by design
(`ST.TONE.07` criterion 7). In poly mode the hardware (firmware 1.8) restarts the LFO at every
note-on when key sync is on, and its delay at every note-on whatever key sync is set to, so a note
added while others are held restarts the modulation of all of them; here both restart only at the
first note of a phrase. Dexed restarts only when no key is down, as this instrument does, and the
hardware does the same in mono mode. The import report names each difference for every patch it
applies to with an LFO depth above zero. The reference renderer restarts its own LFO at every note,
because it renders one note at a time, so the free-running half cannot be measured against it; it
is checked against this instrument itself, by
`a_later_phrase_joins_the_slow_oscillator_where_it_has_run_to_unless_it_is_asked_to_restart`: two
phrases a second apart are identical to the bit with the setting on, and land at different LFO
phases with it off.

⁵ The voice name is written inside the saved patch as well as being the file's name. With the
file name alone, a name holding a slash, a colon or a quotation mark would come back altered. The
file name is still how a patch is found; the line inside is what makes the name exact, and a file
that carries no name of its own takes its file's name.

Storing the name inside the file also makes 140 of a packed voice's 1,024 bits checkable, because
the bit check compares contents. The DX7 stores ten seven-bit characters, and the top bit of each is
spare; the importer reads seven bits of each character, so a bank with a top bit set still gives the
name a DX7 would display.

Five bits of the whole-sound block are spare: byte 110 bits 5 and 6, and byte 111 bits 4 to 6.

## The count

| | Read | Heard | Saved | UI - Shown | UI - Editable |
|---|---|---|---|---|---|
| Per operator | 21 of 21 | 21 of 21 | 21 of 21 | **21 of 21** | **21 of 21** |
| Six operators | 126 | 126 | 126 | **126** | **126** |
| The whole sound | 29 of 29 | 19 of 19 | 29 of 29 | **29 of 29** | **29 of 29** |
| **All of it** | **155 of 155** | **145 of 145** | **155 of 155** | **155 of 155** | **155 of 155** |

The Heard column counts over 145 rather than 155, the ten characters of the voice name being n/a.

Every parameter has a control.

Every parameter this instrument reads is reachable on screen, key velocity sensitivity, transpose,
detune and all five keyboard level scaling parameters included. Of these, just over half the
factory operators set key velocity sensitivity, 36.7% of factory patches set transpose, and 35.7%
of factory operators set detune. Detune's control is offered for fixed-frequency operators as well
as ratio-mode ones; footnote 1 above says what the one control means in each oscillator mode.

The check reads the rows, not the prose, as *Is everything covered?* below states, so a sentence
here can disagree with the row it describes without anything failing.

| No control | How many |
|---|---|
| None | 0 |

Oscillator key sync is read, heard, saved and has a control. The renderer this project measures
against does not implement it, so nothing about it was measured against that renderer and nothing
could be: every promise it makes is this instrument agreeing with itself, which story `ST.TONE.09`
states and four named tests assert.

**What that costs.** Every closeness figure this project takes renders one note from a cold start,
so the operators have never run freely by the time the note begins, and this parameter changes
nothing any of those measurements can see. That is as true of the 415 patches in the library that
use it as of the rest. The parameter is real and audible when the instrument is played; it
is invisible to the whole-library sweep by construction.

## Is everything covered? The check that answers it

A packed voice is 1,024 bits, and every one is accounted for.

| | Bits | |
|---|---|---|
| Assigned to a parameter | 855 | in the positions the tables above give |
| Spare inside the seven-bit fields | 41 | thirty-six across the operators, five in the whole-sound block |
| The top bit of every byte | 128 | a MIDI data byte carries seven bits |
| **Total** | **1,024** | 128 bytes of eight bits |

The script asserts that no two parameters claim the same bit, that all 128 bytes are reached, and
that those three rows sum to 1,024. It then flips every bit and asks the instrument: for each of the
1,024 bits it flips that bit in a base voice, imports the result, and compares the saved patch with
the unflipped one, twice, once with every operator in ratio mode and once with every operator in
fixed-frequency mode, because the reference treats detune differently in the two. A bit the map says
is read must change something; a spare bit, or one belonging to a parameter recorded as unread, must
not. Over 2,048 flips, every bit behaves as the map says except one bit, once in each mode: byte 127
bit 5, in the last character of the name, changes nothing. The base voice is named `BASE      `, so
that flip turns the last character from a space into a NUL, and the importer removes trailing spaces
and NULs alike as padding; the name reads `BASE` either way. The script reports these two flips as
disagreements and exits with status 1. They come from the base voice's name, not from the
instrument: where the last character is neither a space nor a NUL, the same bit changes the name.
The same bit in bytes 122 to 126 turns one of the name's other trailing spaces into a NUL inside the
name, and the importer refuses the bank; the script counts a refusal as a change, so those ten flips
pass on the refusal rather than on a changed name.

```
cargo build --release -p phaisor-patch --bin import-bank
python3 docs/reference/dx7-parameter-coverage/every-bit-is-accounted-for.py \
  ./target/release/import-bank /tmp/scratch
```

Two classes of bit are read and still change nothing, and the script carries each with its reason,
so that it does not report them.

| Class | Bits | Why no change is correct |
|---|---|---|
| The lowest bit of each operator envelope level | 48 | Levels 50 and 51 give the same amplitude here, and the reference's envelope renderer gives byte-identical output for those two and different output for 52 |
| The top three bits of coarse frequency on a fixed-frequency operator | 18 | A fixed-frequency operator takes its power of ten from that parameter's bottom two bits, so the other three have no effect |

The voice name's 140 bits (note 5) and detune on a fixed-frequency operator, 24 bits, are not
excused: the check expects each of them to change the patch, and each does, apart from the name bit
described above. The script's list of unread parameters is empty, because every parameter is read,
oscillator key sync (byte 111 bit 3) included.

**What the check cannot do** is say whether a parameter that is read is honoured correctly. It sees
that something changed, not that the right thing changed. The Partial notes carry that, and they rest
on measurements against the reference renderer.

**Nothing schedules it.** It is a script run by hand rather than a test in the suite, so the tables
can go out of date between runs.

## Where each column comes from

- **Read** and **Heard** follow from the bit check above. Where a parameter is heard but not exactly,
  the Partial note says so, and that rests on measurements against the reference renderer.
- **Saved** is read from the writer and reader of this instrument's own patch format in
  `crates/patch/src/lib.rs`, which has a round-trip test.
- **UI - Shown** and **UI - Editable** are checked by machine, by
  `crates/ui/tests/what_is_reachable_on_screen.rs`, which runs with every other test. It does two
  things. The count table in *The count* is arithmetic over the rows above it: each row says how many
  of the 155 parameters it stands for, in its own byte column, so a row changed without its total, or
  a total changed without its row, fails. And every row called reachable is reached by a command the
  interface actually registers, with the join between the two named command by command inside the
  test, so a control added or removed fails until the catalogue is brought into line. Both directions
  were demonstrated by breaking each on purpose.
  - **What it cannot say.** The registered command list is what the instrument accepts, which is not
    quite what a person can see: a command could exist with no control drawn for it. That is the
    weaker reading, and it is the one checked. What shows that a control is drawn is still a
    screenshot.

## How often the factory patches use these

The figures are from the eight Yamaha ROM banks, 256 patches and 1,536 operators, as the closest
equivalent to the official factory patches. The other 33 banks in the library are other people's
work and were surveyed separately; where a figure below covers the whole library, it says so.

| Parameter | Share that use it | Counted over |
|---|---|---|
| Envelope rate scaling | **64.6%** | operators |
| Key velocity sensitivity | **51.9%** | operators |
| Transpose | **36.7%** | patches; 43.5% over the whole library |
| Detune | 35.7% | operators |
| Keyboard level scaling | 27.9% | operators |
| Pitch envelope | 14.5% | patches |
| Amplitude modulation sensitivity | 5.7% | operators |
| Fixed frequency | 2.4% | operators |

The velocity figure is confirmed by an outside count. Ted Felix counted key velocity sensitivity
across the same eight banks and reported 51.9%; this project's own count, written independently from
the byte layout, gives 51.9%, 797 operators of 1,536.

The LFO is counted across all 1,312 patches in the library, and requires both the depth and the
sensitivity, since a depth with no sensitivity modulates nothing: 571 patches (43.5%) have LFO
pitch modulation, 176 (13.4%) have LFO amplitude modulation, and 639 (48.7%) have one or the other.

**Key velocity sensitivity, in full**, from Felix's count across the eight ROM banks:

| Setting | Operators | Share |
|---|---|---|
| 0 — none at all | 739 | 48.1% |
| 1 | 198 | 12.9% |
| 2 | 233 | 15.2% |
| 3 | 128 | 8.3% |
| 4 | 81 | 5.3% |
| 5 | 39 | 2.5% |
| 6 | 22 | 1.4% |
| 7 | 96 | 6.3% |

Setting it above 3 seriously reduces an operator's output range, which is Felix's explanation
for why 70% of the operators that use velocity at all use 1, 2 or 3. Any control built here should
reproduce that trade-off rather than treat the setting as free.

Fixed frequency is rare per operator and not rare per patch. 2.4% of factory operators use it,
but 16 of the 256 factory patches have at least one that does: `TUB BELLS`, `STEEL DRUM`,
`REFS WHISL`, `TRAIN`, `COW BELL`, `PIPES 2` and similar. Across all 41 banks in the library it is
422 patches of 1,312, close to a third; the user-made patches use fixed frequency far more than
Yamaha's did. All 1,312 load: the tool's own count reports 1,312 of 1,312, with no bank short.

## What is left to do

Reading a patch and reaching it on screen are both complete, as *The count* shows.

1. **Put the bit check into the test suite.** The two screen columns are machine-checked; the bit
   check behind the other three is still a program someone runs.

Oscillator key sync is read and played. The reference renderer does not implement it, so how closely
it matches the DX7 is unmeasured.
