> Template for a component specification. Copy this file, rename it for the component, and
> fill it in. One specification per component.
>
> How to use it: read the whole template before filling any of it, then fill it in one section
> at a time. Delete these instruction lines from your copy. Keep every section. If a section does
> not fit, propose a change to the template rather than dropping the section.
>
> The rules that matter most:
> - A component with sub-components specifies only what it directly owns. Children specify
>   themselves.
> - A capability another component provides is cited by whoever consumes it, never written
>   into the provider's specification.
> - A capability whose contract cannot yet be stated is not ready for review. Say so and
>   leave it out rather than writing a vague one.
> - The edition below moves through its stages strictly in order: the specification is reviewed
>   before it is implemented. No stage is marked done except by doing the work it names.
> - No contractual number appears in this document; the test owns it. A guarantee is stated in
>   words and names the test that asserts it. The number lives in the component's tolerance table
>   in its test code, with the measurement it came from and its date. A measured bound written
>   into the contract text would make every re-measurement a change to the specification.
>   - Tightening a bound, or recording a newly measured value that still satisfies the stated
>     guarantee, is ordinary work.
>   - Loosening or removing a bound weakens a test. It is done only with the measurement that
>     forced it, and the maintainer reviews it before it is merged.
>   - Two exceptions, and only two. Worked examples and background may cite measurements, marked
>     as illustration with their source. Structural constants — numbers saying what the component
>     is rather than how well it performs — may appear. The test: would a measurement ever change
>     this number? If yes, it is a tolerance and belongs in the test code. An exception invented
>     while writing a document is not an exception.

# {CMP.IDENTIFIER} — {the component's name in plain English}

- **Identifier:** {CMP.…}
- **Parent:** {the component that contains this one, or "none" for the project itself}
- **Sub-components:** {list, or "none"}
- **User-facing:** {yes or no: does it present behaviour directly to a person, or to another
  system from outside?}

## Edition and its progress

Each significant revision is a numbered edition that moves through these stages in order. Only
the current edition is held here, with no note of what it changed; earlier editions are in git.
Each status gives the edition and the date the stage was reached.

| Stage | Status |
|---|---|
| Specified | |
| Human review | |
| Implemented | |
| Tested | |

**Current edition:** {number}

## What it is

{A few sentences that a reader who knows nothing about this project could follow: what this
component is for, and where it sits.}

## What drives it

{One line: either "called on demand by {the capability or component that calls it}", or
"self-driven", and if self-driven, on what clock and at what rate. The wiring block below records
what this component consumes, not what pulls it; without this line a reader can get the direction
of the whole signal path backwards while contradicting nothing.}

## What the person will see

{Required only where `User-facing` above says yes; delete this section otherwise. A mockup of what
the person will see: the layout, what is on it, and what changes when they do something. Embed it
or reference a picture file beside this document. It is a drawing, not a photograph of a running
program, because it is made before the program exists.

Keep it to boxes and labels, enough to answer "is this the screen you want?". A picture polished
until it looks finished invites the wrong conversation and costs more of the reviewer's time, not
less.

Render the picture and look at it before this document goes for review. A mockup nobody has looked
at has not been checked.

It goes here so that the picture and the contract are reviewed together.}

## Constraints it must hold under

{Anything that limits how it may be built or run: performance, memory, the environments it must
work in, and any rule fixed for the whole project that applies here. Say which are measured and
which are assumed.}

## Capabilities it owns

{One block per capability. Every capability needs all seven fields; a capability missing any of
them is not ready for review.}

### {CAP.…} — {short name}

- **What it does:** {one or two sentences}
- **Serves:** {exactly one of: the stories it fulfils, cited by identifier; "internal", meaning
  only other capabilities use it; or "composition", meaning it bundles others. There is no role
  field: a capability's roles are the roles of the stories it cites, read from each story's own
  `Role` line, and a second copy here would drift from the first.}
- **Takes in:** {each input, with its type and its permitted range}
- **Gives back:** {the result, with its type}
- **True before it is used:** {what the caller must guarantee}
- **Guaranteed afterwards:** {what this promises, stated in words, naming the test that owns the
  number where the guarantee is numerical. For example: "the peak never exceeds the RMS level by
  more than the bound asserted by `the_output_stays_within_headroom`, measured across the whole
  control range." Do not write the number here. It lives in the component's tolerance table, in its
  test code, with the measurement it came from and its date; the rule at the top of this template
  says why.}
- **How it fails:** {what happens when a precondition is broken. "It cannot fail" is acceptable
  only if it is true and the reason is given.}

## What it depends on

{Capabilities this component consumes from other components, each with the capability that
consumes it. External components — libraries this project uses but does not write — are listed here
too, with the version, where the version was checked, and the date it was checked.}

## Wiring, in a form a program can read

{A fenced TOML block. Read together across all specifications, the blocks show any loop, any
capability consumed that nobody provides, and any component connected to nothing. Keep it in step
with the prose above; the prose is for people and this is for a program to check.}

```toml
component = "CMP.…"
provides = ["CAP.…"]

[consumes]
"CAP.…" = ["CAP.…"]        # this capability consumes these
```

## How it will be tested

{Every capability listed above needs both a test of the capability on its own and a test of it
working with whatever it consumes. Say what evidence each test produces, and name the tolerance it
asserts. If a capability cannot be tested by machine, say so and say what stands in.}

## What is deliberately not here

{Decisions taken to leave something out, with the reason and when it would be revisited. This
section exists so that an absence can be told apart from an oversight.}
