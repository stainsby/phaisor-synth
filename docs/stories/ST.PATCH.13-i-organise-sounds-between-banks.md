# ST.PATCH.13 — Organising patches between banks

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R21

## The story

As a sound designer, I want to create banks and move, copy and remove patches between them, so that
my library is arranged the way I work.

## How the person interacts

A Banks button opens the bank manager in a window of its own, above the instrument. It shows two
banks side by side. In it the designer can create, rename and delete a bank, and select one or more
patches in a bank and copy them to the other bank, move them to it, or remove them.

HOME can be copied from, but nothing can be put into it, moved out of it or removed from it. Where a
patch arriving in a bank has the same name as one already there, the arriving one gains a number, as
an imported patch does.

## Acceptance criteria

1. **Given** the bank manager is open, **when** the designer creates a bank and names it, **then**
   it appears in every bank selector.
2. **Given** patches selected in one bank, **when** the designer copies them to another, **then**
   both banks hold them, and each copy plays exactly as the original does.
3. **Given** patches selected in one bank, **when** the designer moves them to another, **then**
   they are in the second bank and no longer in the first.
4. **Given** patches selected in a bank, **when** the designer removes them and confirms, **then**
   they are gone from that bank and from its folder.
5. **Given** HOME, **when** the designer tries to move a patch into or out of it, remove one from it,
   rename it or delete it, **then** the bank manager does not offer the action.
6. **Given** a bank, empty or not, **when** the designer deletes it, **then** the instrument asks
   first, and says how many patches will go with it or that it holds none.
   - Deleting a bank always asks, whether or not it holds patches.
   - A bank that holds anything other than patches, such as a folder or a file of another kind,
     is not deleted, and the bank manager says what is in the way instead of asking; a bank the
     instrument cannot read is shown as unreadable, not as empty.
7. **Given** a patch playing on either split, **when** it is moved or its bank is renamed, **then**
   it keeps playing and the screen shows its new bank.
8. **Given** banks holding patches, **when** the designer creates or renames a bank, or copies,
   moves or imports patches into a bank, **then** no bank is replaced and no patch already in a bank
   is replaced: a bank name another bank already has, ignoring case, is refused, and a patch arriving
   where its name is taken gains a number.
   - A bank can never be replaced wholesale, and replacing a patch always asks first. Nothing in the
     bank manager replaces, so nothing there needs to ask.

## How this could be checked by machine

Every criterion can be driven on the built instrument on a virtual display and checked against the
folders on disk. Criterion 2's "plays exactly as" is a byte-for-byte comparison of a rendered
passage.
