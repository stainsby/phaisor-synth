# 4. Operators and the algorithm

A patch has from one to six operators. Any operator can be a carrier, a modulator or both at once,
any operator can modulate any other as long as no loop is made, and any operator can have feedback.
How they are connected is the algorithm. The modulation is phase modulation, as on the DX7.

## The Algorithm group

The Algorithm group, at the top left of the Patch panel, has a column of eight buttons and, beside
it, a diagram of the operators the patch uses, one box each, with the connections between them. Only
the operators in use are drawn: a patch of two operators shows two boxes. Hover over a box to see
its number, such as "Op 4", or "Op 4, carrier" for a carrier.

Each box has two icons:

- **The speaker**, on the right, is lit when the operator is a carrier. Click it to make the
  operator a carrier, or to remove a carrier's output from the patch's output.
- **The feedback icon**, on the left, is lit when the operator has feedback. Feedback is set with
  the operator's **Feedback** dial; clicking the icon only selects the operator.

The box with the coloured outline is the operator being edited. The Waveform, Envelope and Keyboard
scaling groups show and change that operator. Click a box to edit that operator instead.

A new patch has one operator, a carrier.

<img src="images/routing-example.png" alt="The Algorithm group with four operators: Op 3 above Op 2 above Op 1, joined by vertical connections, and Op 4 to the right of Op 1. The speakers of Op 1 and Op 4 are lit, and the feedback icon of Op 3 is lit." width="560">

A patch of four operators. Op 3 is the top box, Op 2 is below it, Op 1 is at the bottom left and
Op 4 at the bottom right. Op 1 and Op 4 are carriers: their speakers are lit, and their outputs are
mixed to make the patch's output. Op 2 and Op 3 are modulators, not carriers: their speakers are
faint, and neither reaches the patch's output directly. Op 3 modulates the phase of Op 2, and Op 2
modulates the phase of Op 1, so Op 3, Op 2 and Op 1 form a chain; Op 4 has no modulator.
Modulation flows down the screen: each modulator is drawn above the operator it modulates, and the
connection between them joins the bottom edge of the modulator to the top edge of the operator it
modulates. Operators that modulate nothing, here the two carriers, are on the bottom row. Op 3's
feedback icon is lit because it has feedback: its own output also modulates its phase. The
feedback icons of the other three are faint, as they have none. The coloured outline on Op 1 marks
it as the operator being edited.

### The eight buttons

**New**, **Save**, **Rename** and **Delete** act on the patch; **Add op**, **Clone op**, **Reset op**
and **Remove op** act on operators. New is green, Save and Rename are blue, and Delete is red.

| Button | What it does |
|---|---|
| **New** | Starts a new patch with one operator. If the patch has unsaved changes, it asks first: "This patch has unsaved changes. Discard them?" |
| **Save** | Saves the patch. See [Saving a patch](08-sounds-and-banks.md#saving-a-patch). |
| **Rename** | Renames the saved patch in its bank. Greyed for a patch from HOME, with the tooltip "Rename (HOME is read-only)", and for a patch never saved, "Rename (save the patch first)". See [Renaming and deleting a patch](08-sounds-and-banks.md#renaming-and-deleting-a-patch). |
| **Delete** | Deletes the saved patch from its bank, after asking, and loads the first patch in the bank in its place, or HOME's Piano if the bank is then empty. Greyed as Rename is. |
| **Add op** | Adds the lowest-numbered free operator as a carrier with no modulation connections, at the settings of a new operator, including the near-sine waveform, and makes it the operator being edited. Greyed when all six are in use. |
| **Clone op** | Copies the operator being edited into the lowest-numbered free operator, which becomes a carrier with no modulation connections and the operator being edited. Greyed while more than one operator is selected, "Clone (select one operator first)", and when all six are in use, "Clone (all six operators are in use)". |
| **Reset op** | Puts the selected operators' own settings back to those of a new operator. Their connections stay as they are. |
| **Remove op** | Removes the selected operators. An operator removed from the middle of a chain is bridged: whatever modulated it now modulates what it modulated. A modulator left modulating nothing becomes a carrier. Greyed when the patch has one operator; if every operator is selected, one is left, at the settings of a new operator. |

While the Envelope or Keyboard scaling group's **All Ops** switch is on, an operator added or reset
takes the shared envelope, or the shared keyboard scaling and Vel sens.

## Connecting operators

Drag from anywhere on an operator's box, its icons included, onto another operator's box and
release. The first operator now modulates the second. A carrier stays a carrier when it is connected;
click its speaker if it should no longer be a carrier.

A press released without moving is a click: on the box it selects the operator, and on the speaker
it makes the operator a carrier or stops it being one. A drag released anywhere but on another
operator selects the operator it started from and connects nothing.

A connection that would make a loop of two or more operators is refused: the target box turns red
while the pointer is over it, and nothing changes when you release. An operator modulating itself
is feedback, set with the **Feedback** dial.

To remove a connection, click it. It turns amber and is drawn thicker. Click it again, or press
Delete or Backspace.

There is no undo. Removing a connection and making it again restores exactly the patch you had.

## Editing several operators at once

Hold **Shift** or **Ctrl** and click a box to add that operator to the selection, or to take it out.
Clicking a box on its own selects only that operator. The operator being edited keeps the coloured
outline; the others selected are marked differently. Selecting operators never changes the patch.

With several operators selected, the controls of the operator being edited act as follows:

- Any Waveform shape control, **Invert** or **Reverse** gives every selected operator the whole
  waveform of the operator being edited.
- Any Envelope control, **Rate scaling** included, gives every selected operator the whole envelope.
- **Vel sens**, **LFO depth**, **Break**, **Depth below**, **Depth above** or a curve button gives
  every selected operator that one setting. Each keeps its own other settings, so you can move the
  break point of several operators together without losing their own depths and curves.
- While operators have their own pitch envelopes, any Pitch envelope control gives every selected
  operator the same pitch envelope.
- **Reset op** and **Remove op** act on every selected operator.
- **Clone op** is unavailable.

**Level**, **Modulation**, **Feedback**, the **Pitch** dial, **Ratio** and **Fixed**, and **Detune**
always stay each operator's own.

## Presets

**Presets** opens a grid of diagrams of the DX7's thirty-two algorithms. Choosing one sets the
connections and which operators are carriers. All six operators take part, so an operator not in the
patch joins at the settings of a new operator. Every waveform, envelope, frequency and level stays as
it was.

Feedback moves to the operator the algorithm names: it takes the largest Feedback amount in the
patch, or 0.1200 where there is none, every other operator's Feedback goes to 0, and that operator
becomes the one being edited, so its **Feedback** dial is the one shown.

## Retrigger

**Retrigger**, beside Presets, is oscillator key sync.

- **On**: every operator's phase is reset to zero at each note-on, so every note of the patch starts
  from the same operator phases.
- **Off**: each operator's phase at note-on is the phase a free-running oscillator at its frequency
  would have reached since Play started the instrument, so each note starts at a different point in
  the operators' cycles.

A new patch has Retrigger on. It is saved with the patch.
