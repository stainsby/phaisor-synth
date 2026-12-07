# 8. Patches and banks

A patch is everything in the Patch panel: the operators, the algorithm, the envelopes, the keyboard
scaling, the pitch envelope, Transpose and the LFO. Patches are kept in banks. A bank is a named
collection of patches, such as **HOME** or **MY SOUNDS**, and each patch is a file in it.

## The patch lists

The Patches panel has two patch lists, **Upper** and **Lower**, one for each side of the split. See
[Splitting the keyboard](07-playing.md#splitting-the-keyboard). Each list has:

- **A heading** naming the patch on that side. **(edited)** after the name means the patch has
  unsaved changes; **(unnamed)** means it has never been saved.
- **A bank chooser**, which chooses the bank the list shows. **Banks**, beside the upper one, opens
  the bank manager.
- **A search box**, "Search".
- **The patches** in that bank, in name order. An empty bank reads "No patches". The list scrolls,
  so a bank can hold any number of patches.

### Choosing a patch

Click a patch in a list to load it on that side. Loading replaces the whole patch on that side, and
loading while notes are sounding produces no click.

If the patch on that side has unsaved changes, the instrument asks first: "The upper patch has
unsaved changes. Discard them?", or the same of the lower patch. **Cancel** goes back; **Discard**
loads the new patch.

If a patch cannot be loaded, the list's heading says why, for example "BELL is not a valid patch
file." or "BELL is in patch format 2; this version of phaisor-synth reads format 1.", with the
file's path in the heading's tooltip, and the patch on that side stays as it was.

### Searching

Type part of a name in the search box to show only the patches whose names contain it, ignoring
case. Escape clears the box. An empty box shows the whole bank; "No matches" means no name
contains what you typed. Each list has its own search box, and changing the bank keeps what you
typed.

### Names that look alike

DX7 patches pad their names with spaces, and different patches often share a name. When two patches
in a list would read alike, each is shown by its file name instead, which carries a number, such as
`woody 2 (3)`.

## HOME and MY SOUNDS

**HOME** holds fourteen patches that come with the instrument: Bass, Distorted Piano, Electric
Piano, Flute, Horn, Koto, Marimba, Organ, Piano, Pipe Organ, Strings, Syn Clav, Tubular Bells and
Warm Lead. It is read-only: you cannot save into it, rename it, delete it, or move or delete its
patches. If its files are changed or removed, the instrument restores them when it starts and
whenever the banks are listed, as when a bank chooser opens. You can copy HOME's patches into another
bank and change the copies.

**MY SOUNDS** is your own bank. The save dialog offers it for a patch from HOME, and saving there
creates it if you have no other bank.

Nothing you put into the HOME folder yourself is lost. A patch file copied into it is moved into MY
SOUNDS. A HOME patch changed in a text editor is copied into MY SOUNDS with your changes, and HOME's
own is put back. Either way, if MY SOUNDS already holds a patch of that name, the one arriving is
given a number, such as `Piano (2)`.

## Starting a new patch

Press **New** in the Algorithm group. The new patch has one operator, a carrier with the near-sine
waveform. If the patch on that side has unsaved changes, the instrument asks first: "This patch has
unsaved changes. Discard them?"

## Saving a patch

Press **Save** in the Algorithm group. The save dialog, headed "Patch name", opens with the patch's
name, without **(edited)**, and under **Bank** the bank the patch came from. A new patch has no name
and opens on the bank its list shows. Change the name, the bank or both, and press **Save** or
Enter. To put an edited patch into another bank, choose that bank and save. A save with no name says
"Enter a name."

HOME is not offered. For a patch from HOME, or a new patch while its list shows HOME, the dialog
says "HOME is read-only. Save to:" and opens on **MY SOUNDS**, or on your first bank if you have
other banks and no MY SOUNDS.

After saving, the list on that side shows the bank saved into, and the heading shows the patch's name
without **(edited)**.

If the bank already holds a patch of that name, the instrument asks first, for example "A patch
called Distorted Piano is already in MY SOUNDS. Replace it?" **Replace** saves over it; **Cancel**
goes back to the save dialog with the name still there. Saving an edited patch back under its own name
asks too. Names are compared as the files they are saved in, so "Distorted  Piano" with two spaces is
the same name as "Distorted Piano".

If the other side of a split holds the patch you replaced, that side keeps the patch it had, and
its heading shows **(edited)**, since it no longer matches the saved patch.

## Renaming and deleting a patch

**Rename** and **Delete**, below **Save** in the Algorithm group, act on the saved patch being
edited, in the bank it came from. Both are greyed for a patch from HOME and for a patch never saved.

**Rename** opens the save dialog on the patch's name, without a bank. Change the name and press
**Rename** or Enter. The patch is renamed in its bank, and its list and heading show the new name.
Unsaved changes stay in the editor; the renamed file holds the patch as last saved. If the bank
already holds a patch of that name, the dialog says so, for example "A patch called TAKEN is already in
MINE. Nothing was renamed.", and nothing is replaced. Change the name, or press **Cancel**.

If the program is terminated in the middle of a rename, nothing is lost. The patch is written under
its new name before the old file is removed, so it is still listed under its old name, its new
name, or both. A rename that changes the name only where a file name cannot show it, such as a run
of spaces or a slash, keeps the patch's file; if the program is terminated at the wrong moment, it
can leave the patch in the bank's folder in a file ending `.renaming`, which no list shows. Rename
that file to end in `.phaisor` to bring the patch back.

**Delete** asks first: "Delete patch BELL LEAD from MINE? This cannot be undone." If the patch has
unsaved changes, the question says so: "Delete patch BELL LEAD from MINE, with its unsaved changes?
This cannot be undone." **Cancel** changes nothing. **Delete** removes the patch's file from its
bank, and the first patch in the bank is selected and loaded in its place. If the bank is then
empty, HOME's Piano is selected and loaded, and the list shows HOME. If the other side of the split
holds the same patch and you have changed it there, it keeps its changes as an unsaved patch;
otherwise it loads the same patch in its place.

## The bank manager

Press **Banks**, beside the upper bank chooser, to open the bank manager. It shows two banks side by
side, each chosen with the chooser at the top of its column. **Close**, a press outside it, or Escape
closes it.

<img src="images/bank-manager.png" alt="The bank manager, with HOME on the left and MY SOUNDS on the right" width="800">

The line above **Import** and **Close** says what the last action did, or why it could not be done.

### Making, renaming and deleting banks

Under each column:

- **New bank** asks for a name, "New bank name", and makes an empty bank with **Create**.
- **Rename** asks for a new name for the bank in that column, "Rename bank MINE". A loaded patch
  from that bank stays loaded.
- **Delete bank** deletes the bank in that column, after asking how many patches will go: "Delete
  bank MY SOUNDS and its 3 patches? This cannot be undone.", or "Delete bank EMPTY? It holds no
  patches. This cannot be undone." A bank folder holding anything other than patches, such as a
  sub-folder or a text file put there by hand, is not deleted; the bank manager names what is in the
  way instead of asking: "The bank Kept holds the folder Older Banks and the file notes.txt, which
  are not patches, so it was not deleted." A bank the instrument cannot read is shown as unreadable,
  with the reason, and is not deleted.
- **Delete patches** deletes the patches selected in that column, after asking, for example "Delete
  2 patches from MINE? This cannot be undone."

Under a column showing HOME, only **New bank** is offered. A bank cannot be given the name of
another, ignoring case, so making or renaming a bank never replaces one.

### Copying and moving patches

Select patches in one column and press a button between the columns:

- **Copy →** and **← Copy** copy the selected patches into the other column's bank.
- **Move →** and **← Move** move them.

Select as in a file manager: a click selects one patch, **Ctrl**-click adds or removes one, and
**Shift**-click selects a run. Pressing one with nothing selected says "Select patches first." A
patch arriving in a bank that holds a different patch of the same name is kept under a numbered
name; copying and moving never replace a patch. A loaded patch that is moved stays loaded, and its
list then shows its new bank. From HOME only copying out is offered, and nothing can go into it.

### Importing DX7 banks

The instrument reads DX7 voice banks in the 32-voice SysEx format, usually `.syx` files.

1. In the bank manager, press **Import**. The **Import DX7 banks** dialog opens.
2. Press **File…** to import one file, or **Folder…** to import every bank in a folder and its
   subfolders. The system's file dialog opens in the folder last used: after a folder, in its
   parent, so that you can pick the next folder beside it; after a file, in that file's folder. The
   first time in a session, it opens in your home folder. The dialog then shows the path chosen, in
   place of "No file or folder chosen."
3. Under **Bank**, choose an existing bank, or **New bank**, named after what you chose unless you
   type another name. HOME is not offered.
4. Press **Import**. With nothing chosen, the dialog says "Choose a file or folder first."

While the import runs, the bank manager counts the patches as they come in, "Importing… 1,024
patches" and so on, and the window remains responsive. When it finishes, the right-hand column shows
the bank imported into, and one line gives the result, for example:

> Imported 1,240 patches into My Imports; 3,310 duplicates skipped.

- **Duplicates are skipped.** A patch the same as one already imported in this run, or already in the
  destination bank, is not imported again, whatever its name. Collections often hold the same patch in
  many bank files, so this can be most of a large collection. The first copy keeps its name.
- **Nothing in the bank is replaced.** An imported patch whose name the bank already holds, for a
  different patch, is kept under a numbered name.
- **Empty slots are skipped.** A slot named only with hyphens, spaces or nothing is not imported.
- **Names are shown as a DX7 shows them**, including the few characters the DX7 displays differently
  from ordinary text.
- **Files that are not DX7 32-voice banks are refused.** Importing one file that is not a bank says
  "Nothing imported:" and why, such as "Not a DX7 32-voice bank (unrecognised SysEx header)". From a
  folder, the result line says how many files could not be read, naming the first five and counting
  the rest, for example "6 files could not be read: bad 1.syx, bad 2.syx, bad 3.syx, bad 4.syx,
  bad 5.syx and 1 more". A new bank that ends up empty is removed.

An imported patch sounds close to the same patch on a DX7, with these approximations:

- With LFO key sync on, the LFO restarts at the first note of a phrase; the DX7 restarts it at every
  note. See [Key sync](06-pitch-envelope-and-lfo.md#key-sync).
- The LFO delay restarts at the first note of a phrase; the DX7 restarts it at every note.
- The fastest envelope rates run slightly more slowly: no segment is shorter than about 3 ms, so
  that no segment produces a click.
- DX7 feedback settings 5 to 7, where the feedback loop is chaotic, reproduce the DX7's spectrum
  approximately but not its samples; the DX7 does not reproduce its own samples at these settings
  either.

The bank manager's result line does not say which patches these affect.
[Differences from the DX7](11-differences-from-the-dx7.md) lists the other differences that affect
an imported patch.
