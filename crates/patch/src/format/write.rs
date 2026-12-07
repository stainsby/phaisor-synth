//! Writing a patch as the text of its file.
//!
//! One function per block of the file, in the order the file holds them. The comments written into
//! the file are part of it: changing one changes the bytes of every file written, HOME's presets
//! included, which read and write back byte for byte.

use std::fmt::{self, Display, Write as _};

use phaisor_engine::graph::{self, OPERATORS, Operator};
use phaisor_engine::lfo::Lfo;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::op::Tuning;

use super::{CONTENTS_VERSION, HANDLES_PER_OPERATOR, unscaled};
use crate::{OperatorSetting, Patch, Transpose};

/// A patch as the text of its file, with its own name and its waveform dial positions where the
/// caller gives them.
pub(crate) fn text_of(
    patch: &Patch,
    name: Option<&str>,
    handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
) -> String {
    PatchFile {
        patch,
        name,
        handles,
    }
    .to_string()
}

/// What one file holds, written by its [`Display`].
struct PatchFile<'a> {
    patch: &'a Patch,
    name: Option<&'a str>,
    handles: Option<&'a [[f64; HANDLES_PER_OPERATOR]]>,
}

impl Display for PatchFile<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let patch = self.patch;
        out.write_str(
            "# A phaisor-synth patch: a whole instrument setting.\n\
             # Readable and repairable by hand. Numbers carry enough digits to come back\n\
             # exactly as they went in.\n",
        )?;
        writeln!(out, "contents: {CONTENTS_VERSION}\n")?;
        if let Some(name) = self.name {
            write_name(out, name)?;
        }
        if let Some(handles) = self.handles {
            write_handles(out, handles)?;
        }
        write_transpose(out, patch.transpose)?;
        write_algorithm(out, &patch.algorithm)?;
        // Oscillator key sync is written only where it is off: on is the DX7's default.
        if !patch.osc_key_sync {
            write_osc_key_sync_off(out)?;
        }
        // Written wherever it differs from rest, not only where it is audible: pitch modulation
        // sensitivity is audible only with a depth, so a test of audibility would drop a patch's
        // sensitivity whenever its depths are 0.
        if patch.lfo != Lfo::STILL {
            write_lfo(out, patch.lfo)?;
        }
        // Written wherever it differs from flat, for the same reason: a pitch envelope with its
        // levels at 50 and its rates moved would otherwise lose the rates.
        if patch.pitch_envelope != PitchEnvelope::FLAT {
            write_pitch_envelope(out, patch.pitch_envelope)?;
        }
        if let Some(own) = &patch.own_pitch_envelopes {
            write_own_pitch_envelopes(out, own)?;
        }
        if patch.envelopes_linked {
            write_envelopes_linked(out)?;
        }
        if patch.keyboard_scaling_linked {
            write_keyboard_scaling_linked(out)?;
        }
        out.write_str(
            "\n# Every operator that is part of this sound, each saying which one it is.\n\
             # Operators not listed are not part of it.\n\
             operators:\n",
        )?;
        for (number, operator) in (1..).zip(&patch.operators) {
            if patch.present[number - 1] {
                write_operator(out, number, operator)?;
            }
        }
        Ok(())
    }
}

/// A float written with seventeen significant figures, which reads back as the same `f64`.
#[derive(Clone, Copy)]
struct Exact(f64);

impl Display for Exact {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{:.17e}", self.0)
    }
}

/// A flow sequence, `[a, b, c]`.
struct Listed<I>(I);

impl<I> Display for Listed<I>
where
    I: Clone + IntoIterator,
    I::Item: Display,
{
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_char('[')?;
        for (at, value) in self.0.clone().into_iter().enumerate() {
            if at > 0 {
                out.write_str(", ")?;
            }
            write!(out, "{value}")?;
        }
        out.write_char(']')
    }
}

/// The patch's own name.
///
/// A file name cannot hold every character a name can, such as a slash or a colon, so the file name
/// is made safe and this line keeps the name exact. Written only where the caller gives a name; a
/// file without the line is called by its file name.
fn write_name(out: &mut fmt::Formatter<'_>, name: &str) -> fmt::Result {
    out.write_str("# What this sound is called, exactly as it was named.\nname: \"")?;
    write_double_quoted(out, name)?;
    out.write_str("\"\n\n")
}

/// A name as the inside of a YAML double-quoted string: every character that form cannot carry as
/// itself is escaped, and nothing else.
///
/// That is the backslash and the quotation mark; the line breaks, which would carry the name onto a
/// second line that the reader refuses and that the cheap listing ([`crate::named_files_in`])
/// never reads; and the characters YAML does not count as printable, which a reader may refuse.
/// The C0 and C1 controls and delete are those, with the byte order mark and the two non-characters
/// at the top of the basic plane; the next-line, line and paragraph separators are line breaks in
/// YAML 1.1, and are escaped so that no reader of either version breaks the line there.
///
/// Public because the interface writes the names in its settings file the same way, and an escape
/// written twice is one whose copies can drift apart.
///
/// # Errors
///
/// Where `out` cannot be written to.
pub fn write_double_quoted(out: &mut impl fmt::Write, name: &str) -> fmt::Result {
    for character in name.chars() {
        match character {
            '\\' => out.write_str("\\\\")?,
            '"' => out.write_str("\\\"")?,
            '\n' => out.write_str("\\n")?,
            '\r' => out.write_str("\\r")?,
            '\t' => out.write_str("\\t")?,
            _ if character.is_control()
                || matches!(
                    character,
                    '\u{2028}' | '\u{2029}' | '\u{feff}' | '\u{fffe}' | '\u{ffff}'
                ) =>
            {
                write!(out, "\\u{:04x}", u32::from(character))?;
            }
            _ => out.write_char(character)?,
        }
    }
    Ok(())
}

/// The four waveform dial positions for each operator, written only where the caller gives them:
/// four numbers per operator, in the order the interface gave them. The conversion between them and
/// the waveform belongs to the interface.
fn write_handles(
    out: &mut fmt::Formatter<'_>,
    handles: &[[f64; HANDLES_PER_OPERATOR]],
) -> fmt::Result {
    out.write_str(
        "# Where the four waveform dials were left, for each operator in turn. The\n\
         # sound comes from the controls below; these are what the screen shows.\n\
         handles:\n",
    )?;
    for row in handles.iter().take(OPERATORS) {
        writeln!(out, "  - {}", Listed(row.map(Exact)))?;
    }
    out.write_char('\n')
}

fn write_transpose(out: &mut fmt::Formatter<'_>, transpose: Transpose) -> fmt::Result {
    writeln!(
        out,
        "# How far the whole sound sits from the note played, in whole semitones. Nought\n\
         # means a note sounds at the pitch of the key struck; -12 is an octave down.\n\
         transpose: {}\n",
        transpose.get()
    )
}

/// The algorithm: what modulates what, the carriers, and a feedback loop from one operator into
/// another where there is one.
fn write_algorithm(out: &mut fmt::Formatter<'_>, algorithm: &graph::Algorithm) -> fmt::Result {
    out.write_str("# Which operators modulate which, as pairs, counting from one.\nmodulates:\n")?;
    let mut any = false;
    for from in Operator::ALL {
        for to in Operator::ALL {
            if algorithm.modulates(from, to) {
                writeln!(out, "  - [{from}, {to}]")?;
                any = true;
            }
        }
    }
    if !any {
        // An empty sequence is written explicitly: a bare key with nothing under it reads as null,
        // and "no connections" is a value, not a missing one.
        out.write_str("  []\n")?;
    }
    let carriers = Operator::ALL
        .into_iter()
        .filter(|operator| algorithm.is_carrier(*operator));
    writeln!(
        out,
        "\n# Which operators are carriers.\ncarriers: {}",
        Listed(carriers)
    )?;
    if let Some(graph::LongLoop { tapped, into }) = algorithm.long_loop() {
        writeln!(
            out,
            "\n# A feedback loop from one operator into another: the operator it is taken from,\n\
             # then the operator it returns into. Its amount is the first operator's feedback.\n\
             feedback loop: [{tapped}, {into}]"
        )?;
    }
    Ok(())
}

fn write_osc_key_sync_off(out: &mut fmt::Formatter<'_>) -> fmt::Result {
    out.write_str(
        "\n# Oscillator key sync: whether every operator starts its cycle afresh at each key\n\
         # press. True makes every note identical; false lets the operators run on between\n\
         # notes, so each key press catches them somewhere different and no two notes are\n\
         # quite the same.\n\
         oscillator key sync: false\n",
    )
}

fn write_lfo(out: &mut fmt::Formatter<'_>, lfo: Lfo) -> fmt::Result {
    writeln!(
        out,
        "\n# The LFO, one for the whole sound, applying pitch modulation and amplitude\n\
         # modulation. Rate, delay and the two depths are settings from 0 to 99; the pitch\n\
         # modulation sensitivity runs 0 to 7.\n\
         lfo:\n  \
         rate: {}\n  \
         delay: {}\n  \
         pitch modulation depth: {}\n  \
         amplitude modulation depth: {}\n  \
         pitch modulation sensitivity: {}\n  \
         waveform: {}\n  \
         key sync: {}",
        lfo.rate.get(),
        lfo.delay.get(),
        lfo.pitch_depth.get(),
        lfo.amp_depth.get(),
        lfo.pitch_sensitivity.get(),
        lfo.waveform.name(),
        lfo.key_sync,
    )
}

fn write_pitch_envelope(out: &mut fmt::Formatter<'_>, envelope: PitchEnvelope) -> fmt::Result {
    writeln!(
        out,
        "\n# How the whole sound's pitch moves over the life of a note. Four segments: the\n\
         # pitch begins where the fourth level says, travels to the first, then the second,\n\
         # then the third, and holds there until the key comes up, when it returns to the\n\
         # fourth. Levels and rates are settings from 0 to 99; a level of 50 is no shift at\n\
         # all, and higher rates are faster. An operator fixed to a pitch is not moved.\n\
         pitch envelope:\n  \
         rates: {}\n  \
         levels: {}",
        Listed(envelope.rates()),
        Listed(envelope.levels()),
    )
}

/// Each operator's own pitch envelope, written only where the operators do not share one.
fn write_own_pitch_envelopes(
    out: &mut fmt::Formatter<'_>,
    own: &[PitchEnvelope; OPERATORS],
) -> fmt::Result {
    out.write_str(
        "\n# Each operator's own pitch envelope, first to sixth, written where the operators\n\
         # do not share the one above. Settings as above; an operator's own envelope moves it\n\
         # even at a fixed pitch.\n\
         pitch envelope per operator:\n",
    )?;
    for envelope in own {
        writeln!(
            out,
            "  - rates: {}\n    levels: {}",
            Listed(envelope.rates()),
            Listed(envelope.levels())
        )?;
    }
    Ok(())
}

fn write_envelopes_linked(out: &mut fmt::Formatter<'_>) -> fmt::Result {
    out.write_str(
        "\n# Whether one edit to an operator's envelope is made to all six.\n\
         envelopes linked: true\n",
    )
}

fn write_keyboard_scaling_linked(out: &mut fmt::Formatter<'_>) -> fmt::Result {
    out.write_str(
        "\n# Whether one edit to an operator's keyboard scaling or Vel sens is made to all six.\n\
         keyboard scaling linked: true\n",
    )
}

/// One operator, numbered from one.
fn write_operator(
    out: &mut fmt::Formatter<'_>,
    number: usize,
    operator: &OperatorSetting,
) -> fmt::Result {
    let controls = &operator.controls;
    writeln!(
        out,
        "  - number: {number}\n    \
         interior: {}\n    \
         shape: {}",
        Exact(controls.interior.get()),
        Listed(controls.shape.map(|shape| Exact(shape.get()))),
    )?;
    if operator.orientation.inverted {
        out.write_str("    invert: true\n")?;
    }
    if operator.orientation.reversed {
        out.write_str("    reverse: true\n")?;
    }
    // A ratio and a fixed frequency are two keys rather than one with a mode switch beside it, so
    // that a file cannot say both, just as `Tuning` is one of two variants. Each detune is written
    // only where there is one.
    match operator.tuning {
        Tuning::Ratio { ratio, detune } => {
            writeln!(out, "    ratio: {}", Exact(ratio.get()))?;
            if !detune.is_none() {
                writeln!(out, "    detune: {}", detune.get())?;
            }
        }
        Tuning::Fixed { at, detune } => {
            writeln!(out, "    fixed: {}", Exact(at.get()))?;
            if !detune.is_none() {
                writeln!(out, "    fixed detune: {}", detune.get())?;
            }
        }
    }
    let envelope = &operator.envelope;
    writeln!(
        out,
        "    start: {}\n    \
         modulation index: {}\n    \
         feedback: {}\n    \
         level: {}\n    \
         levels: {}\n    \
         rates: {}\n    \
         rate scaling: {}\n    \
         velocity sensitivity: {}",
        Exact(operator.start.get()),
        Exact(operator.amount.get()),
        Exact(operator.feedback.get()),
        Exact(operator.level.get()),
        Listed(envelope.levels.map(|level| Exact(level.get()))),
        Listed(envelope.rates.map(phaisor_engine::op::Rate::get)),
        envelope.scaling.get(),
        operator.velocity.get(),
    )?;
    // Omitted where it says nothing a reader cannot work out: no scaling, and the headroom that
    // follows from Level and Vel sens. Six values saying so on every operator would make the file
    // harder to read by hand. An imported voice's break point and curves are kept even where both
    // depths are 0: they are heard as soon as a depth is raised.
    let scaling = &operator.level_scaling;
    if *scaling != unscaled(operator) {
        writeln!(
            out,
            "    keyboard level scaling:\n      \
             break point: {}\n      \
             left depth: {}\n      \
             right depth: {}\n      \
             left curve: {}\n      \
             right curve: {}\n      \
             headroom: {}",
            scaling.break_point.get(),
            scaling.left.get(),
            scaling.right.get(),
            u8::from(scaling.left_curve),
            u8::from(scaling.right_curve),
            scaling.headroom,
        )?;
    }
    if operator.amp_mod_sensitivity != phaisor_engine::lfo::AmpModSensitivity::NONE {
        writeln!(
            out,
            "    amplitude modulation sensitivity: {}",
            operator.amp_mod_sensitivity.get()
        )?;
    }
    Ok(())
}
