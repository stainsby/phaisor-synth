> Template for a user story. Copy this file, rename it to the story's identifier, and fill
> it in. Add a line for it in `docs/stories/README.md`.
>
> How to use it: read the whole template before filling any of it, then fill it in one section
> at a time. Delete these instruction lines from your copy. Keep every section. If a section does
> not fit the story, that says something about the template: propose a change to the template
> rather than dropping the section.
>
> The rules that catch most mistakes.
> - The story's own sentence is at most thirty words: the Agile Alliance's 26-word example, with room
>   for naming an instrument.
> - One story, one person, one goal. Two of either means two stories, and two behaviours joined by
>   "and" in one sentence are two stories.
> - Nothing about the story's own history goes in the file: no dates, no "this said X until Y", no
>   account of who found what. The status says what is currently true; git holds how it came to be.
> - Say what the person wants, never how the software does it. A story naming a control, a function
>   or a formula has crossed into describing the solution.
> - The story knows nothing about the solution: no component names, no capability identifiers. The
>   link runs the other way — a specification cites a story, never the reverse — so that stories
>   survive the software being rebuilt.
>   - One exception: a story may name a component, a capability or a document where it says where
>     something is recorded — a measurement, a divergence from what the story asks for, a drawing of
>     the screen — and never in its role, its description of what the person wants, or an
>     acceptance criterion. The test is whether deleting the reference leaves the story saying the
>     same thing: a pointer to evidence passes, a description of how the software works does not. A
>     pointer says where to look and does not describe the solution, which is what the rule protects.
>   - Forbidden without exception: naming a component or capability anywhere in the role, the story
>     sentence, *How the person interacts*, or any acceptance criterion.
> - Describe how the person interacts before writing what must be true. Criteria are written in
>   terms of what the person can see, hear or do, never in terms of what happens inside.

# ST.AREA.NN — {a short title, in plain English}

- **Role:** {the person this story belongs to, exactly as `docs/stories/README.md` names
  them. Never "user" or "the system".}
- **Status:** draft | ready | ready, not verified | fulfilled | withdrawn
  - The status word comes first, followed only by what is still owed: a review of the wording, a
    verification that no longer holds, a reason the story cannot yet be verified. Not the date it
    was agreed or how it came to be; git holds that.
  - The line is short enough to sit in a table cell, because the table in `docs/stories/README.md`
    copies it. Detail after the status line goes in an indented bullet, which the table does not
    copy.
  - What each status means is set out in `docs/stories/README.md`. A story that is
    `ready, not verified` says which criterion could not be shown to hold, and why.
- **Earliest release that could fulfil it:** {a release named in
  `docs/overview/build-order.md`, as `R` and its number, or "not scheduled". No range is given
  here, because a stated range goes stale; the release history is the list.}

## The story

As {the role}, I want {the goal, in the person's own terms}, so that {the benefit, which must be
something that could be shown to be false, or it cannot anchor acceptance}.

## How the person interacts

{How they start the interaction, and what they observe in response. Written before the criteria
below, because the criteria are written in these terms and no others. If the interface does not
exist yet, describe the interaction the story assumes and say that it does not exist yet.}

## Acceptance criteria

{At least two, and at least one covering a boundary or an unwanted case; a story with only a happy
path is incomplete. Each is written as: given a starting situation, when an action is taken, then
an expected observable result.}

1. **Given** {starting situation}, **when** {action}, **then** {observable result}.
2. **Given** {…}, **when** {…}, **then** {…}.

{A criterion that waits on a decision is written in full and marked. Some criteria cannot be
stated until a number is fixed or a preference settled — an audible level, a default, what counts
as good enough. Write the criterion in full, in the same given-when-then form, and append
**`— blocked on: {the decision}`**. Do not soften it into something testable but wrong, and do not
leave it out: an absent criterion looks satisfied, and a criterion marked blocked cannot be counted
as met when the story is verified.}

## How this could be checked by machine

{This project's rule: a check that reads pixels is worth more than one that reads numbers the
interface reports about itself, and what nothing checks is stated rather than implied. Say here
whether a machine could check the criteria above, and what it would need to do so.
If no machine can stand in, because the criterion is about how something sounds or feels, say so;
the criterion is then checked by a person at the running instrument, which is a legitimate
answer.}

## What this story does not ask for

{Optional. Say what a reader might reasonably expect this story to cover that it deliberately does
not, with the reason, so that an absence can be told from an oversight. The specification template's
last section does the same job.}

## Anything else this story needs

{Optional, and there is no list of allowed headings below this line. Anything the story needs beyond
the sections above goes here, under a heading that says what it is: for example, where a number came
from, or what a term means across every story that uses it.

The template requires only that the four sections above it — the story, how the person interacts,
the acceptance criteria and how they could be checked by machine — are present and in that order.}
