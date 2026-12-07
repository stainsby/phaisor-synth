# ST.PATCH.11 — Patches kept in named banks

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R21

## The story

As a sound designer, I want my patches kept in named banks, so that a thousand patches are a few
sets I recognise rather than one long list.

## How the person interacts

Each bank is a folder of patches in the instrument's patch directory, so a bank can be copied,
backed up or shared as a folder. Above each patch list there is a bank selector. Choosing a bank
shows that bank's patches, and choosing a patch plays it. Saving a patch offers its name and the bank
it came from, and saves it into the bank chosen, so an edited patch can go into another bank in one
save. Saving over a patch already in that bank asks first.

The first time this version opens, any patches kept loose in the patch directory are moved into a
bank called MY SOUNDS. Nothing is deleted. A patch whose name MY SOUNDS already holds is kept with a
number added to its name.

## Acceptance criteria

1. **Given** several banks, **when** the designer chooses one in the bank selector, **then** the
   patch list shows that bank's patches and no others.
2. **Given** a patch from a bank, edited or not, **when** the designer presses Save, **then** the
   save dialog offers the patch's name without "(edited)" and a bank drop-down set to that bank, and
   the patch is saved into the bank chosen there. A new patch is offered the bank shown.
   - The save dialog always has the bank drop-down, set to the bank the patch came from, so an
     edited patch can go into another bank in one save. A patch from HOME is offered MY SOUNDS,
     because HOME cannot be changed.
3. **Given** patches kept loose in the patch directory, **when** this version first opens, **then**
   every one of them is in the bank MY SOUNDS, with its contents unchanged and its name unchanged,
   except that a name MY SOUNDS already holds gains a number.
4. **Given** a folder of patches copied into the patch directory from outside, **when** the bank
   selector is next opened, **then** it is offered as a bank.
5. **Given** the instrument is closed with a bank shown for each split, **when** it is opened again,
   **then** each split shows the same bank and patch as before.
6. **Given** a bank holding a patch of some name, **when** the designer saves a patch under that name
   into it, the patch being edited included, **then** the instrument asks first, naming the patch and
   the bank, with Cancel and Replace. Cancel returns to the save dialog with the name still entered,
   and nothing is replaced unless Replace is chosen. After Replace the patch shows by its name without
   "(edited)".
   - Replacing a patch always asks first, everywhere in the instrument, and saving back over the
     patch being edited asks too.

## How this could be checked by machine

Criteria 1, 2, 4, 5 and 6 can be driven on the built instrument on a virtual display and read back
from the screen and the directory. Criterion 3 is a test that lays out loose patches, opens the
instrument, and compares every file before and after.
