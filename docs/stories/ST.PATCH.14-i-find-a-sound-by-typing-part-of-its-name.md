# ST.PATCH.14 — Searching a bank by patch name

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R21

## The story

As a sound designer, I want to type part of a patch's name and see only the patches that match, so
that I can find one in a long bank.

## How the person interacts

At the top of each patch list there is a search box. As the designer types, the list shows only the
patches in the bank shown whose names contain what was typed, ignoring case. Clearing the box shows
the whole bank again. Choosing a patch from the filtered list plays it as usual. Other banks are not
searched.

## Acceptance criteria

1. **Given** a bank holding "E.PIANO 1" and "Piano Bass", **when** the designer types "piano",
   **then** both are shown and nothing that does not contain "piano" is.
2. **Given** a search has been typed, **when** the designer clears it, **then** the whole bank is
   shown again.
3. **Given** a search with no match, **when** it is typed, **then** the list says nothing matches,
   rather than appearing empty with no explanation.
4. **Given** a search box has keyboard focus, **when** the designer types, **then** the computer
   keyboard plays no note.
5. **Given** a search has been typed in one split's list, **when** the designer looks at the other
   split's list, **then** it is not filtered.

## How this could be checked by machine

Every criterion can be driven on the built instrument on a virtual display, typing real keys, and
read back from the screen.
