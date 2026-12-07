//! The settings file's text: written by [`text_of`], read by [`read`].
//!
//! The file is YAML, read by the same YAML reader as the patch files. It is written field by field
//! rather than serialised, so that it carries the comments that make it readable and repairable by
//! hand, in the order a person reads it. The comments are part of the format: changing one changes
//! the bytes of every file written.

use std::borrow::Borrow;
use std::cell::Cell;
use std::fmt::{self, Display, Write as _};

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{Glide, GlideMode, GlideTime, Polyphony};
use phaisor_io::perform::{BendRange, BendStep, ModAssign, ModRange, Performance, Tune};
use phaisor_io::sound::{Cutoff, ReleaseCurve, Volume};
use yaml_rust2::{Yaml, YamlLoader};

use phaisor_patch::format::write_double_quoted;

use super::{CONTENTS, NO_SPLIT, Remembered, RememberedSplit, Unusable};
use crate::scaling::Scale;
use crate::side::{BySide, Side};

/// Every name the settings file holds a value under, written here once so that the writer and the
/// reader cannot name one differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Key {
    Contents,
    Volume,
    ReverbAmount,
    ReverbSize,
    ReverbWidth,
    Chorus,
    Spread,
    Oversampling,
    PitchBend,
    BendRange,
    BendStep,
    ModRange,
    ModReachesPitch,
    ModReachesAmplitude,
    ModReachesVolume,
    Tuning,
    WindowScale,
    Polyphony,
    Glide,
    GlideTime,
    Glissando,
    SplitPoint,
    NoteCutoff,
    CutoffThreshold,
    CutoffMasking,
    CutoffMaskingThreshold,
    CutoffHold,
    CutoffRelease,
    CutoffCurve,
    Output,
    Keyboard,
    /// One split's section, which holds its [`Key::Patch`] and [`Key::Bank`].
    Split(Side),
    /// In a split's section, the saved patch it was playing.
    Patch,
    /// In a split's section, the bank its list showed.
    Bank,
    EditingUpper,
    ComputerKeyboard,
}

impl Key {
    /// The name as the file writes it.
    const fn name(self) -> &'static str {
        match self {
            Self::Contents => "contents",
            Self::Volume => "volume",
            Self::ReverbAmount => "reverb amount",
            Self::ReverbSize => "reverb size",
            Self::ReverbWidth => "reverb width",
            Self::Chorus => "chorus",
            Self::Spread => "spread",
            Self::Oversampling => "oversampling",
            Self::PitchBend => "pitch bend",
            Self::BendRange => "bend range",
            Self::BendStep => "bend step",
            Self::ModRange => "mod range",
            Self::ModReachesPitch => "mod reaches pitch",
            Self::ModReachesAmplitude => "mod reaches amplitude",
            Self::ModReachesVolume => "mod reaches volume",
            Self::Tuning => "tuning",
            Self::WindowScale => "window scale",
            Self::Polyphony => "polyphony",
            Self::Glide => "glide",
            Self::GlideTime => "glide time",
            Self::Glissando => "glissando",
            Self::SplitPoint => "split point",
            Self::NoteCutoff => "note cutoff",
            Self::CutoffThreshold => "cutoff threshold",
            Self::CutoffMasking => "cutoff masking",
            Self::CutoffMaskingThreshold => "cutoff masking threshold",
            Self::CutoffHold => "cutoff hold",
            Self::CutoffRelease => "cutoff release",
            Self::CutoffCurve => "cutoff curve",
            Self::Output => "sound output",
            Self::Keyboard => "keyboard",
            Self::Split(Side::Lower) => "lower split",
            Self::Split(Side::Upper) => "upper split",
            Self::Patch => "patch",
            Self::Bank => "bank",
            Self::EditingUpper => "editing upper",
            Self::ComputerKeyboard => "computer keyboard",
        }
    }
}

impl Display for Key {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.name())
    }
}

/// Where a value is in the file: at the top level, or in one split's section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Top(Key),
    InSplit(Side, Key),
}

/// What the instrument was left set to, as the text of its settings file. The two patches are not
/// in it: they are kept in files of their own.
pub(super) fn text_of(remembered: &Remembered) -> String {
    SettingsFile(remembered).to_string()
}

/// What one settings file holds, written by its [`Display`].
struct SettingsFile<'a>(&'a Remembered);

impl Display for SettingsFile<'_> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let remembered = self.0;
        out.write_str(
            "# What this instrument was left set to, written when it last closed.\n\
             # Readable and repairable by hand. Delete it and the instrument opens as new.\n",
        )?;
        entry(out, Key::Contents, CONTENTS)?;
        out.write_char('\n')?;
        write_volume_effects_and_quality(out, remembered)?;
        write_performance(out, &remembered.performance)?;
        write_playing(out, remembered)?;
        write_cutoff(out, &remembered.cutoff)?;
        write_names(out, remembered)?;
        out.write_str("\n# Whether the panels were showing the upper split.\n")?;
        entry(out, Key::EditingUpper, remembered.editing == Side::Upper)?;
        out.write_str("\n# Whether the computer keyboard plays notes. Absent, it reads as off.\n")?;
        entry(out, Key::ComputerKeyboard, remembered.computer_keys)
    }
}

/// One value on a line of its own, under its name.
fn entry(out: &mut fmt::Formatter<'_>, key: Key, value: impl Display) -> fmt::Result {
    writeln!(out, "{key}: {value}")
}

/// Volume, the reverb, the chorus, Spread and the oversampling.
fn write_volume_effects_and_quality(
    out: &mut fmt::Formatter<'_>,
    remembered: &Remembered,
) -> fmt::Result {
    let reverb = &remembered.reverb;
    out.write_str("# How loud the whole instrument is, as the gain it multiplies by.\n")?;
    entry(out, Key::Volume, remembered.volume.get())?;
    out.write_str("\n# The reverb: its level and its room size.\n")?;
    entry(out, Key::ReverbAmount, reverb.amount.get())?;
    entry(out, Key::ReverbSize, reverb.size.get())?;
    out.write_str("# The reverb's stereo width, from 0 (mono) to 1 (full width).\n")?;
    entry(out, Key::ReverbWidth, reverb.width.get())?;
    writeln!(
        out,
        "\n# The chorus, by name: {}.",
        one_of(&ChorusMode::ALL.map(ChorusMode::name))
    )?;
    entry(out, Key::Chorus, remembered.chorus.name())?;
    out.write_str("\n# Keyboard spread across the stereo field, from 0 (off) to 1 (widest).\n")?;
    entry(out, Key::Spread, remembered.spread.get())?;
    out.write_str("\n# The oversampling setting, by name.\n")?;
    entry(out, Key::Oversampling, remembered.quality.name())
}

/// The pitch bend, mod wheel and tuning settings.
fn write_performance(out: &mut fmt::Formatter<'_>, performance: &Performance) -> fmt::Result {
    out.write_str(
        "\n# The pitch bend, mod wheel and tuning settings. Where the wheels were left is not\n\
         # saved.\n",
    )?;
    entry(out, Key::PitchBend, performance.bend_on)?;
    entry(out, Key::BendRange, performance.bend_range.get())?;
    entry(out, Key::BendStep, performance.bend_step.get())?;
    entry(out, Key::ModRange, performance.mod_range.get())?;
    entry(out, Key::ModReachesPitch, performance.mod_assign.pitch)?;
    entry(out, Key::ModReachesAmplitude, performance.mod_assign.amp)?;
    entry(out, Key::ModReachesVolume, performance.mod_assign.volume)?;
    entry(out, Key::Tuning, performance.tune.get())
}

/// The window's scale factor, polyphony, portamento and the split point.
fn write_playing(out: &mut fmt::Formatter<'_>, remembered: &Remembered) -> fmt::Result {
    out.write_str(
        "\n# The window's scale factor. 1 is the opening size; the Settings menu offers a few\n\
         # sizes, and the command line takes any factor the window can open at.\n",
    )?;
    entry(out, Key::WindowScale, remembered.scale.factor())?;
    out.write_str("\n# Polyphony: how many notes can sound at once.\n")?;
    entry(out, Key::Polyphony, remembered.polyphony.get())?;
    out.write_str(
        "\n# Portamento: when it applies, the glide time in seconds per octave, and whether it\n\
         # is a glissando through the notes between.\n",
    )?;
    entry(out, Key::Glide, glide_mode_reads(remembered.glide.mode))?;
    entry(out, Key::GlideTime, remembered.glide.time.seconds())?;
    entry(out, Key::Glissando, remembered.glide.glissando)?;
    let keys: Vec<String> = crate::instrument::split_keys_between_the_ends()
        .map(|key| key.get().to_string())
        .collect();
    writeln!(
        out,
        "\n# The split point, as a MIDI note number: one of the keys the Split slider offers,\n\
         # {}; or 0, below the lowest key, so every\n\
         # key plays the upper patch; or -1 where the keyboard is not split and every key plays\n\
         # the lower patch. Any other key is ignored.",
        one_of(&keys)
    )?;
    entry(
        out,
        Key::SplitPoint,
        remembered
            .split_point
            .map_or(NO_SPLIT, |key| i64::from(key.get())),
    )
}

/// Note cutoff's seven settings.
fn write_cutoff(out: &mut fmt::Formatter<'_>, cutoff: &Cutoff) -> fmt::Result {
    writeln!(
        out,
        "\n# Note cutoff: when a released note too quiet to hear is ended. The threshold is in dB\n\
         # below the note's own peak, the masking threshold in dB below everything sounding. The\n\
         # hold and the release are in milliseconds.\n\
         # The curve, by name: {}.",
        one_of(&ReleaseCurve::ALL.map(ReleaseCurve::name))
    )?;
    entry(out, Key::NoteCutoff, cutoff.on)?;
    entry(out, Key::CutoffThreshold, cutoff.threshold)?;
    entry(out, Key::CutoffMasking, cutoff.mask)?;
    entry(out, Key::CutoffMaskingThreshold, cutoff.masking_threshold)?;
    entry(out, Key::CutoffHold, cutoff.hold)?;
    entry(out, Key::CutoffRelease, cutoff.release)?;
    entry(out, Key::CutoffCurve, cutoff.curve.name())
}

/// The values a setting can be written as, for the comment above it: `Off, I or II`.
fn one_of<T: Borrow<str>>(names: &[T]) -> String {
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => {
            format!("{} or {}", rest.join(", "), last.borrow())
        }
        _ => names.concat(),
    }
}

/// The devices by name, and for each split the saved patch it was playing and the bank its list
/// showed.
fn write_names(out: &mut fmt::Formatter<'_>, remembered: &Remembered) -> fmt::Result {
    out.write_str(
        "\n# The audio output and the MIDI input, by name. If either is missing when the instrument\n\
         # opens, it says so and opens anyway.\n",
    )?;
    write_named(out, "", Key::Output, remembered.output.as_deref())?;
    write_named(out, "", Key::Keyboard, remembered.keyboard.as_deref())?;
    out.write_str(
        "\n# Each split: the saved patch it was playing, by its file, written as BANK/file, or empty\n\
         # where it was not a saved patch; and the bank its patch list showed. The patches\n\
         # themselves are saved separately either way. Where a bank is absent, that list opens on\n\
         # HOME.\n",
    )?;
    for side in Side::BOTH {
        let split = &remembered.splits[side];
        writeln!(out, "{}:", Key::Split(side))?;
        write_named(out, SECTION_INDENT, Key::Patch, split.named.as_deref())?;
        write_named(out, SECTION_INDENT, Key::Bank, split.bank.as_deref())?;
    }
    Ok(())
}

/// How far a value in a split's section is indented under the section's name.
const SECTION_INDENT: &str = "  ";

/// One name as a double-quoted value, empty where there is none.
fn write_named(
    out: &mut fmt::Formatter<'_>,
    indent: &str,
    key: Key,
    name: Option<&str>,
) -> fmt::Result {
    write!(out, "{indent}{key}: \"")?;
    write_double_quoted(out, name.unwrap_or(""))?;
    out.write_str("\"\n")
}

/// What a settings file's text holds, with how many of its values could not be read.
///
/// Each value that is absent or cannot be read is left at its value in `opening` and counted, except
/// Computer keys, which absent reads as off and is not counted. The two patches and their dial
/// positions are not in the text, and come back as `None`: the caller reads them from their own
/// files.
///
/// # Errors
///
/// [`Unusable`] where none of it can be used: it is not YAML, it does not say which version of the
/// file it is, or it is a version this instrument does not read.
pub(super) fn read(text: &str, opening: &Remembered) -> Result<(Remembered, usize), Unusable> {
    let document = YamlLoader::load_from_str(text)
        .map_err(Unusable::NotYaml)?
        .into_iter()
        .next()
        .unwrap_or(Yaml::BadValue);
    let contents = document[Key::Contents.name()]
        .as_i64()
        .and_then(|version| u32::try_from(version).ok())
        .ok_or(Unusable::NoVersion)?;
    if contents != CONTENTS {
        return Err(Unusable::FormatNotRead(contents));
    }
    let fields = Fields {
        document: &document,
        lost: Cell::new(0),
    };
    let top = |key| Place::Top(key);
    let remembered = Remembered {
        volume: fields.read(
            top(Key::Volume),
            |value| float(value).and_then(Volume::new),
            opening.volume,
        ),
        reverb: reverb_of(&fields, opening.reverb),
        chorus: fields.read(
            top(Key::Chorus),
            |value| named(value, &ChorusMode::ALL, ChorusMode::name),
            opening.chorus,
        ),
        spread: fields.read(
            top(Key::Spread),
            |value| float(value).map(Spread::nearest),
            opening.spread,
        ),
        quality: fields.read(
            top(Key::Oversampling),
            |value| named(value, &Quality::ALL, Quality::name),
            opening.quality,
        ),
        performance: performance_of(&fields, &opening.performance),
        polyphony: fields.read(
            top(Key::Polyphony),
            |value| small(value).and_then(Polyphony::new),
            opening.polyphony,
        ),
        glide: glide_of(&fields, opening.glide),
        split_point: fields.read(top(Key::SplitPoint), split_point_of, opening.split_point),
        cutoff: cutoff_of(&fields, &opening.cutoff),
        // A factor outside what the window will open at is refused as one typed on the command
        // line is, and the window opens at the opening factor.
        scale: fields.read(
            top(Key::WindowScale),
            |value| number_text(value).and_then(|text| Scale::read(&text).ok()),
            opening.scale,
        ),
        output: fields.read(top(Key::Output), name_of, opening.output.clone()),
        keyboard: fields.read(top(Key::Keyboard), name_of, opening.keyboard.clone()),
        // Absent, it reads as off, as the file's comment above the line says
        // (`CAP.UI.SETUP.COMPUTER.KEYS`).
        computer_keys: fields.read_absent_as(
            top(Key::ComputerKeyboard),
            Yaml::as_bool,
            false,
            opening.computer_keys,
        ),
        splits: BySide::from_fn(|side| {
            let opening = &opening.splits[side];
            RememberedSplit {
                named: fields.read(
                    Place::InSplit(side, Key::Patch),
                    name_of,
                    opening.named.clone(),
                ),
                // Absent, the list opens on HOME, as the file's comment above the sections says.
                bank: fields.read_absent_as(
                    Place::InSplit(side, Key::Bank),
                    name_of,
                    None,
                    opening.bank.clone(),
                ),
                patch: None,
                handles: None,
            }
        }),
        editing: fields.read(
            top(Key::EditingUpper),
            |value| value.as_bool().map(Side::upper_if),
            opening.editing,
        ),
    };
    Ok((remembered, fields.lost.get()))
}

/// The top level of a settings file, read field by field, counting what could not be read.
struct Fields<'a> {
    /// The file's one document.
    document: &'a Yaml,
    /// How many values were absent or could not be read.
    lost: Cell<usize>,
}

impl<'a> Fields<'a> {
    /// The value at `place`, or `None` where the file does not carry it.
    fn value(&self, place: Place) -> Option<&'a Yaml> {
        let value = match place {
            Place::Top(key) => &self.document[key.name()],
            Place::InSplit(side, key) => &self.document[Key::Split(side).name()][key.name()],
        };
        (!value.is_badvalue()).then_some(value)
    }

    /// The value at `place` as `read` makes it, or `or` where it is absent or `read` refuses it,
    /// which counts as one value lost.
    fn read<T>(&self, place: Place, read: impl FnOnce(&'a Yaml) -> Option<T>, or: T) -> T {
        self.value(place).and_then(read).unwrap_or_else(|| {
            self.lost.set(self.lost.get() + 1);
            or
        })
    }

    /// As [`Fields::read`], for a value whose absence the file defines: absent, it is `absent`,
    /// and nothing is lost.
    fn read_absent_as<T>(
        &self,
        place: Place,
        read: impl FnOnce(&'a Yaml) -> Option<T>,
        absent: T,
        or: T,
    ) -> T {
        if self.value(place).is_none() {
            return absent;
        }
        self.read(place, read, or)
    }
}

/// The reverb's three settings.
fn reverb_of(fields: &Fields<'_>, opening: ReverbSettings) -> ReverbSettings {
    ReverbSettings::nearest(
        fields.read(Place::Top(Key::ReverbAmount), float, opening.amount.get()),
        fields.read(Place::Top(Key::ReverbSize), float, opening.size.get()),
    )
    .with_width(fields.read(Place::Top(Key::ReverbWidth), float, opening.width.get()))
}

/// The pitch bend, mod wheel and tuning settings.
fn performance_of(fields: &Fields<'_>, opening: &Performance) -> Performance {
    Performance {
        bend_on: fields.read(Place::Top(Key::PitchBend), Yaml::as_bool, opening.bend_on),
        bend_range: fields.read(
            Place::Top(Key::BendRange),
            |value| small(value).and_then(BendRange::new),
            opening.bend_range,
        ),
        bend_step: fields.read(
            Place::Top(Key::BendStep),
            |value| small(value).and_then(BendStep::new),
            opening.bend_step,
        ),
        mod_range: fields.read(
            Place::Top(Key::ModRange),
            |value| small(value).and_then(ModRange::new),
            opening.mod_range,
        ),
        mod_assign: ModAssign {
            pitch: fields.read(
                Place::Top(Key::ModReachesPitch),
                Yaml::as_bool,
                opening.mod_assign.pitch,
            ),
            amp: fields.read(
                Place::Top(Key::ModReachesAmplitude),
                Yaml::as_bool,
                opening.mod_assign.amp,
            ),
            volume: fields.read(
                Place::Top(Key::ModReachesVolume),
                Yaml::as_bool,
                opening.mod_assign.volume,
            ),
        },
        tune: fields.read(
            Place::Top(Key::Tuning),
            |value| small(value).map(Tune::nearest),
            opening.tune,
        ),
    }
}

/// Portamento's three settings.
fn glide_of(fields: &Fields<'_>, opening: Glide) -> Glide {
    Glide {
        mode: fields.read(
            Place::Top(Key::Glide),
            |value| named(value, &GlideMode::ALL, glide_mode_reads),
            opening.mode,
        ),
        time: fields.read(
            Place::Top(Key::GlideTime),
            |value| float(value).map(GlideTime::nearest_below),
            opening.time,
        ),
        glissando: fields.read(Place::Top(Key::Glissando), Yaml::as_bool, opening.glissando),
    }
}

/// Note cutoff's seven settings, held inside their ranges by the same call the screen's values go
/// through, so that a hand-edited file cannot set the engine to a value the screen could not.
fn cutoff_of(fields: &Fields<'_>, opening: &Cutoff) -> Cutoff {
    Cutoff {
        on: fields.read(Place::Top(Key::NoteCutoff), Yaml::as_bool, opening.on),
        threshold: fields.read(Place::Top(Key::CutoffThreshold), float, opening.threshold),
        mask: fields.read(Place::Top(Key::CutoffMasking), Yaml::as_bool, opening.mask),
        masking_threshold: fields.read(
            Place::Top(Key::CutoffMaskingThreshold),
            float,
            opening.masking_threshold,
        ),
        hold: fields.read(Place::Top(Key::CutoffHold), float, opening.hold),
        release: fields.read(Place::Top(Key::CutoffRelease), float, opening.release),
        curve: fields.read(
            Place::Top(Key::CutoffCurve),
            |value| named(value, &ReleaseCurve::ALL, ReleaseCurve::name),
            opening.curve,
        ),
    }
    .held_in_range()
}

/// A number as the file holds it. The writer writes `1` for one, which YAML reads as an integer,
/// and a person repairing the file may write either, so both are read. An integer too large for
/// any setting here is refused rather than rounded.
fn float(value: &Yaml) -> Option<f64> {
    value.as_f64().or_else(|| {
        value
            .as_i64()
            .and_then(|whole| i32::try_from(whole).ok())
            .map(f64::from)
    })
}

/// A whole number that fits `T`.
fn small<T: TryFrom<i64>>(value: &Yaml) -> Option<T> {
    value.as_i64().and_then(|whole| T::try_from(whole).ok())
}

/// A number exactly as the file writes it, for a reading that parses its own text.
fn number_text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::Real(text) => Some(text.clone()),
        Yaml::Integer(whole) => Some(whole.to_string()),
        _ => None,
    }
}

/// A name, `None` where it is written empty.
#[expect(
    clippy::option_option,
    reason = "the outer `None` is a value the file cannot use; the inner one is the field set to nothing"
)]
fn name_of(value: &Yaml) -> Option<Option<String>> {
    value
        .as_str()
        .map(|name| (!name.is_empty()).then(|| name.to_owned()))
}

/// The one of `choices` that `name` writes as the file's text, or `None` for text naming none of
/// them: how every choice the file writes by name is read back.
fn named<T: Copy>(value: &Yaml, choices: &[T], name: fn(T) -> &'static str) -> Option<T> {
    let written = value.as_str()?;
    choices
        .iter()
        .copied()
        .find(|choice| name(*choice) == written)
}

/// The split point: a key the Split slider offers, or no split where the number is below 0.
///
/// Any other key is a value the file cannot use, as an unknown chorus is. The screen shows the
/// split point as a place on the slider, so it could not show the key, and would show a place that
/// does not split the keyboard where the instrument does.
#[expect(
    clippy::option_option,
    reason = "the outer `None` is a value the file cannot use; the inner one is the field set to nothing"
)]
fn split_point_of(value: &Yaml) -> Option<Option<phaisor_engine::op::Key>> {
    let key = value.as_i64()?;
    if key < 0 {
        return Some(None);
    }
    let split_point = Some(
        u8::try_from(key)
            .ok()
            .and_then(phaisor_engine::op::Key::new)?,
    );
    crate::instrument::split_point_offered(split_point).then_some(split_point)
}

/// How a glide mode is written in the file.
const fn glide_mode_reads(mode: GlideMode) -> &'static str {
    match mode {
        GlideMode::Never => "never",
        GlideMode::Always => "every note",
        GlideMode::WhenOverlapping => "when notes overlap",
    }
}
