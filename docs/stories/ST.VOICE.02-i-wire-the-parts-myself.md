# ST.VOICE.02 — Custom operator routing

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R5

## The story

As a sound designer, I want to decide which operators modulate which and which are carriers, so that
I can build algorithms the ready-made ones do not cover.

Making and removing a connection while listening is also how a designer learns what each one does.

## How the person interacts

They see the six operators on the screen and the connections between them. They add a connection
from one operator to another, remove one, or change which operators are carriers. The sound follows
immediately — they do not restart, reload or press an apply button — and they can hear the effect of
a single connection by adding it while a note is sounding.

Some routings are refused. An operator cannot be routed to modulate itself through a chain of other
operators that comes back to it. When the sound designer tries to make one, the instrument says so
plainly at the moment they try, and the connection is not made.

A loop is not refused because it cannot be computed: an operator feeding itself is offered. A chain
that comes back on itself is refused because single-operator feedback is already offered as its own
control, where its amount is set directly and can be kept within the range that behaves predictably.
A loop drawn through several operators gives the same character with no such control, and with no
way for the person to see how strong it is. It is refused because it is a worse form of something
the instrument already does.

## Acceptance criteria

1. **Given** two operators that are not connected, **when** the sound designer routes the first to
   modulate the second and plays a note, **then** the sound changes.
2. **Given** a connection exists, **when** the sound designer removes it and plays the same note,
   **then** the sound returns to what it was before the connection was made.
3. **Given** any routing the sound designer has made, **when** they play a note twice with nothing
   changed in between, **then** the two notes are identical.
4. **Given** a routing in which an operator would end up modulating itself, directly or round a
   longer loop, **when** the sound designer tries to make the connection that would close the loop,
   **then** the instrument refuses it, says in plain words why, and leaves the sound unchanged. This
   is the unwanted case, and it decides whether the editor is usable: an instrument that accepts an
   impossible routing and then falls silent, distorts, or stops responding has lost the sound
   designer's work.
5. **Given** a note is sounding, **when** the sound designer adds or removes a connection, **then**
   the sound changes without clicking and without the note being left hanging.
6. **Withdrawn.** It asked what happens to a routing the designer has built when they then choose a
   ready-made algorithm. That behaviour is criterion 7 of `ST.VOICE.01`, where the algorithm list is.

## How this could be checked by machine

Criteria 1, 2, 3 and 5 can be checked by machine in full, on the rendered samples: a change, a return
to a previous state compared byte for byte, two identical renders, and a render with a change part-way
through examined for a step. Criterion 2 matters more than it looks: a routing change that cannot be
undone exactly is a fault that only a byte-for-byte comparison finds.

Criterion 4 can be checked by machine most thoroughly of all, because the loops are a property of the
connections alone and need no audio: every connection that would close a loop can be enumerated and
each one tried. The part that cannot be checked by machine is whether the words the sound designer is
shown are plain, which a person checks by reading them.

Criterion 6 is withdrawn, so nothing checks it.
