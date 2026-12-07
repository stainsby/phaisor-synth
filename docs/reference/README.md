# Reference material

Inherited and background material. Everything here is cited by specifications and never read as
instruction. Where a document here disagrees with the charter or with a specification, the charter
or the specification is right and the document here is out of date.

## neo-dx7-design-v0.2.md

A design document by Sam Stainsby that predates this project, copied here unchanged on
2026-08-08 but for the author line added on 2026-12-07.

Status: superseded as a statement of intent. `CHARTER.md` replaced it in that role. It is retained
for one reason only: it is the source of measured evidence that was expensive to produce and that
nothing else records.

What is worth taking from it:

- Verified numerical results: a DC offset around 1e-13 and an RMS amplitude of 1.000000 for the
  waveform representation at its smallest size.
- An explicit matrix for the waveform basis at that size, which avoids a numerical decomposition
  and the discontinuities that decomposition would introduce.
- Measured tables of crest factor across the space of waveform shapes, and of spectral centroid
  against the shape control.
- Its own labelling of which of its claims are measured and which are estimates.

Two cautions for anyone reading it:

- Its section 6 describes a parameter-learning network, which is not this project's work. It
  is kept only because deleting parts of a source document destroys its value as evidence. Nothing
  in it becomes work.
- Its build order in section 9 is not the one followed. The order the instrument was built in is
  in `docs/overview/build-order.md`, and it differs deliberately: the learning network is dropped,
  and audio output is brought forward ahead of the interface.

## dx7-performance-controls.md

What the DX7 had besides the 155 parameters of one voice: the fourteen function parameters it
numbers itself, the front-panel settings with no number, and its physical controls.

The distinction it draws matters more than its list. The parameter coverage catalogue beside it
counts the parameters of one patch; this counts the settings of the instrument. "155 of 155
reachable on screen" therefore does not mean "everything the DX7 had".

Every entry cites its source: the reference renderer's own sysex documentation for what the settings
are, its code for what they do, and the DX7's manual for the front-panel controls no sysex message
addresses. What the renderer adds that the DX7 never had is listed separately, so that nothing of the
renderer's is inherited by mistake.

It is a catalogue and an assessment, and it starts no work by itself. The costs in it are estimates
with no measurement behind them, and say so.

## The other documents

- `dx7-algorithms.md`: the operator routing of the DX7's thirty-two algorithms, which a test
  compares with the engine's own table.
- `dx7-parameter-coverage.md`: every parameter of a DX7 patch, where it lies in a bank file, and
  how far this instrument reads, plays, saves and shows it. Its script,
  `dx7-parameter-coverage/every-bit-is-accounted-for.py`, checks the bit map.
- `dx7-reference-renderer.md`: how to build the reference renderer this project measures against,
  from the files in `dx7-reference-renderer/`.
- `dx7-comparison.md`: this instrument measured against the reference renderer: feedback,
  modulation depth, carrier level, and what an import is faithful about.
- `dx7-envelope-rates.md`: what the DX7's envelope rates and levels do, measured on the reference
  renderer.
