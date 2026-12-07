# The 32 DX7 algorithms, transcribed

This is reference material, not instruction. It records the operator routing of each of the DX7's
thirty-two algorithms. The engine carries the same data in `crates/engine/src/graph/classic.rs`
(`CMP.ENGINE.GRAPH`; release R7), and `every_classic_algorithm_matches_the_reference_document` in
`crates/tooling/tests/classic_algorithms_reference.rs` reads the table below and compares all
thirty-two, in all four columns, with the engine's data.

## Feedback

Every one of the thirty-two has exactly one feedback path: an operator whose output returns to its
own phase. Without feedback none of the thirty-two is the algorithm it is named for. This engine
implements feedback by stepping the loop forward from its previous values rather than solving for the
current one, which breaks the loop in time instead of in structure and costs speed on the one
operator carrying it (`CAP.ENGINE.OP.FEEDBACK` in `docs/specifications/CMP.ENGINE.OP.md`). The algorithm
picker applies each algorithm's feedback placement.

## Where it came from

Two sources, by Ken Shirriff:

- `https://static.righto.com/images/dx7-alg/algorithms.jpg` — a diagram of all thirty-two, checked
  against a photograph of the algorithm chart printed on the DX7's front panel.
- `https://www.righto.com/2021/12/yamaha-dx7-chip-reverse-engineering.html` — the article it comes
  from, an account of reading the DX7's chips directly.

**How it was read.** Each row of the diagram was enlarged and read separately, rather than the whole
diagram being read at once. In that diagram a box above another and joined to it modulates it; a
shaded box is a carrier; a small loop drawn on a box is its feedback path. It was not recalled from
memory, which this project forbids for data of this kind: a wrong routing would pass every test and
sound like the wrong instrument.

**What has and has not been checked.** Three tests in `crates/engine/src/graph/tests/dx7_table.rs` hold the
engine's copy: that every algorithm can be computed with no loop
(`every_classic_algorithm_can_be_worked_out`), that it has the properties a transcription slip would
break (`the_classic_algorithms_match_the_reference`), and that no two are identical
(`the_classic_algorithms_are_all_different`). Nothing here has been checked against a real DX7, and
no test can re-read a picture, so the transcription itself rests on one careful reading of one
diagram.

Ten of the thirty-two share a routing with an earlier one and differ only in where the feedback
sits; `the_classic_algorithms_are_all_different` counts them. It is the clearest evidence of how
much of this set's character lies in the feedback path.

## The table

Operators are numbered one to six as on the DX7. In the Modulates column, "X to Y" means operator X
modulates operator Y. Carriers are the operators summed to the output.

| Algorithm | Modulates | Carriers | Feedback on |
|---|---|---|---|
| 1 | 6 to 5, 5 to 4, 4 to 3, 2 to 1 | 1, 3 | 6 |
| 2 | 6 to 5, 5 to 4, 4 to 3, 2 to 1 | 1, 3 | 2 |
| 3 | 3 to 2, 2 to 1, 6 to 5, 5 to 4 | 1, 4 | 6 |
| 4 | 3 to 2, 2 to 1, 6 to 5, 5 to 4 | 1, 4 | 4 |
| 5 | 2 to 1, 4 to 3, 6 to 5 | 1, 3, 5 | 6 |
| 6 | 2 to 1, 4 to 3, 6 to 5 | 1, 3, 5 | 5 |
| 7 | 2 to 1, 4 to 3, 6 to 5, 5 to 3 | 1, 3 | 6 |
| 8 | 2 to 1, 4 to 3, 6 to 5, 5 to 3 | 1, 3 | 4 |
| 9 | 2 to 1, 4 to 3, 6 to 5, 5 to 3 | 1, 3 | 2 |
| 10 | 3 to 2, 2 to 1, 5 to 4, 6 to 4 | 1, 4 | 3 |
| 11 | 3 to 2, 2 to 1, 5 to 4, 6 to 4 | 1, 4 | 6 |
| 12 | 2 to 1, 4 to 3, 5 to 3, 6 to 3 | 1, 3 | 2 |
| 13 | 2 to 1, 4 to 3, 5 to 3, 6 to 3 | 1, 3 | 6 |
| 14 | 2 to 1, 4 to 3, 5 to 4, 6 to 4 | 1, 3 | 6 |
| 15 | 2 to 1, 4 to 3, 5 to 4, 6 to 4 | 1, 3 | 2 |
| 16 | 2 to 1, 3 to 1, 5 to 1, 4 to 3, 6 to 5 | 1 | 6 |
| 17 | 2 to 1, 3 to 1, 5 to 1, 4 to 3, 6 to 5 | 1 | 2 |
| 18 | 2 to 1, 3 to 1, 4 to 1, 5 to 4, 6 to 5 | 1 | 3 |
| 19 | 3 to 2, 2 to 1, 6 to 4, 6 to 5 | 1, 4, 5 | 6 |
| 20 | 3 to 1, 3 to 2, 5 to 4, 6 to 4 | 1, 2, 4 | 3 |
| 21 | 3 to 1, 3 to 2, 6 to 4, 6 to 5 | 1, 2, 4, 5 | 3 |
| 22 | 2 to 1, 6 to 3, 6 to 4, 6 to 5 | 1, 3, 4, 5 | 6 |
| 23 | 3 to 2, 6 to 4, 6 to 5 | 1, 2, 4, 5 | 6 |
| 24 | 6 to 3, 6 to 4, 6 to 5 | 1, 2, 3, 4, 5 | 6 |
| 25 | 6 to 4, 6 to 5 | 1, 2, 3, 4, 5 | 6 |
| 26 | 3 to 2, 5 to 4, 6 to 4 | 1, 2, 4 | 6 |
| 27 | 3 to 2, 5 to 4, 6 to 4 | 1, 2, 4 | 3 |
| 28 | 2 to 1, 5 to 4, 4 to 3 | 1, 3, 6 | 5 |
| 29 | 4 to 3, 6 to 5 | 1, 2, 3, 5 | 6 |
| 30 | 5 to 4, 4 to 3 | 1, 2, 3, 6 | 5 |
| 31 | 6 to 5 | 1, 2, 3, 4, 5 | 6 |
| 32 | none | 1, 2, 3, 4, 5, 6 | 6 |