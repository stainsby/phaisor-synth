//! Reading a patch file back.
//!
//! The file is parsed once ([`parse`]) and the parsed document read for the patch ([`patch_of`]),
//! its own name ([`name_of`]) and its waveform dial positions ([`handles_of`]). One function reads
//! each block of the file, through [`Fields`], which holds the format's one rule for every field.

use std::path::Path;

use yaml_rust2::{Yaml, YamlLoader};

use phaisor_engine::graph::{self, Algorithm, CLASSIC_ALGORITHMS, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::{self, PitchEnvelope};
use phaisor_engine::lfo::{
    AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use phaisor_engine::op::{
    Curve, Detune, Envelope, Frequency, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate,
    RateScaling, ScalingDepth, Tuning, VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Orientation, Phase, Unit};

use super::{CONTENTS_VERSION, HANDLES_PER_OPERATOR, unscaled};
use crate::{Error, OperatorSetting, Patch, Transpose};

/// A patch file's text, parsed: its first YAML document.
///
/// # Errors
///
/// [`Error::NotTheFormat`] where the text is not YAML, and [`Error::NotAPatch`] where it holds no
/// document.
pub(crate) fn parse(text: &str, file: &Path) -> Result<Yaml, Error> {
    let mut documents = YamlLoader::load_from_str(text).map_err(|because| Error::NotTheFormat {
        file: file.to_path_buf(),
        because,
    })?;
    if documents.is_empty() {
        return Err(Error::NotAPatch {
            file: file.to_path_buf(),
            because: "it is empty".to_owned(),
        });
    }
    Ok(documents.swap_remove(0))
}

/// The patch's own name, or `None` where the file carries none, and is called by its file name.
///
/// # Errors
///
/// [`Error::NotAPatch`] where the file names a name that is not text, under the format's rule for
/// every field.
pub(crate) fn name_of(document: &Yaml, file: &Path) -> Result<Option<String>, Error> {
    Fields::top(document, file).optional("name", None, |name| {
        name.as_str().map(|name| Some(name.to_owned()))
    })
}

/// The four waveform dial positions for each operator, where the file carries them.
///
/// A malformed block returns `None` rather than a partial reading, since the interface can always
/// work the dials out from the waveform controls. Nothing is checked about the positions but their
/// count.
pub(crate) fn handles_of(document: &Yaml) -> Option<Vec<[f64; HANDLES_PER_OPERATOR]>> {
    document["handles"]
        .as_vec()?
        .iter()
        .map(|row| {
            let values: Vec<f64> = row.as_vec()?.iter().map(float).collect::<Option<_>>()?;
            values.try_into().ok()
        })
        .collect()
}

/// The patch a parsed file describes, with the file named so that every refusal can say which.
///
/// # Errors
///
/// [`Error::FormatNotRead`] for a file naming a contents version this one does not read,
/// [`Error::Loops`] for routing with a loop in it, and [`Error::NotAPatch`] for anything else that
/// is missing or not a value this instrument can use.
pub(crate) fn patch_of(document: &Yaml, file: &Path) -> Result<Patch, Error> {
    contents_of(document, file)?;
    let top = Fields::top(document, file);
    let (operators, present) = operators_of(&top)?;
    Ok(Patch {
        algorithm: algorithm_of(&top, present)?,
        operators,
        lfo: top.optional_block("lfo", Lfo::STILL, "the LFO's ", lfo_of)?,
        pitch_envelope: top.optional_block(
            "pitch envelope",
            PitchEnvelope::FLAT,
            "the pitch envelope's ",
            pitch_envelope_of,
        )?,
        present,
        transpose: top.optional("transpose", Transpose::NONE, |value| {
            small(value).and_then(Transpose::new)
        })?,
        osc_key_sync: top.optional("oscillator key sync", true, Yaml::as_bool)?,
        own_pitch_envelopes: own_pitch_envelopes_of(&top)?,
        envelopes_linked: top.optional("envelopes linked", false, Yaml::as_bool)?,
        keyboard_scaling_linked: top.optional("keyboard scaling linked", false, Yaml::as_bool)?,
    })
}

/// One mapping of a patch file read field by field: the whole file, an operator, or a block.
///
/// It holds the format's one rule: absent means the default the caller gives, and present but not a
/// value this instrument can use is refused, naming the file and the field.
struct Fields<'a> {
    /// The mapping.
    map: &'a Yaml,
    /// The file it came from.
    file: &'a Path,
    /// Whose fields these are, as a refusal names them, ending in a space: `its ` for the top
    /// level, `operator 3's ` for an operator, `the LFO's ` for the LFO block.
    whose: &'a str,
}

impl<'a> Fields<'a> {
    /// The whole file's fields: the top level of `document`, read from `file`.
    fn top(document: &'a Yaml, file: &'a Path) -> Self {
        Self {
            map: document,
            file,
            whose: "its ",
        }
    }

    /// A field's value, or `None` where the mapping does not name it.
    fn get(&self, name: &str) -> Option<&'a Yaml> {
        let value = &self.map[name];
        (!value.is_badvalue()).then_some(value)
    }

    /// The refusal of a field that is missing where every file has it, or not a usable value.
    fn wrong(&self, name: &str) -> Error {
        not_a_patch(
            self.file,
            format!(
                "{}{name} is not a value this instrument can use",
                self.whose
            ),
        )
    }

    /// A field every file holds, read by `read`.
    fn required<T>(
        &self,
        name: &str,
        read: impl FnOnce(&'a Yaml) -> Option<T>,
    ) -> Result<T, Error> {
        self.get(name)
            .and_then(read)
            .ok_or_else(|| self.wrong(name))
    }

    /// A field that may be left out: `default` where absent.
    fn optional<T>(
        &self,
        name: &str,
        default: T,
        read: impl FnOnce(&'a Yaml) -> Option<T>,
    ) -> Result<T, Error> {
        match self.get(name) {
            None => Ok(default),
            Some(value) => read(value).ok_or_else(|| self.wrong(name)),
        }
    }

    /// A list of exactly `N` values, each read by `read`.
    fn each<T, const N: usize>(
        &self,
        name: &str,
        read: impl Fn(&'a Yaml) -> Option<T>,
    ) -> Result<[T; N], Error> {
        self.required(name, |value| {
            let read: Vec<T> = value.as_vec()?.iter().map(read).collect::<Option<_>>()?;
            read.try_into().ok()
        })
    }

    /// A block that may be left out, read by `read` as fields of its own named by `whose`:
    /// `default` where absent.
    fn optional_block<T>(
        &self,
        name: &str,
        default: T,
        whose: &str,
        read: impl FnOnce(&Fields<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.get(name).map_or(Ok(default), |map| {
            read(&Fields {
                map,
                file: self.file,
                whose,
            })
        })
    }
}

/// [`Error::NotAPatch`] for `file`.
fn not_a_patch(file: &Path, because: String) -> Error {
    Error::NotAPatch {
        file: file.to_path_buf(),
        because,
    }
}

/// A number as the file holds it. The writer emits a float; a person repairing a file by hand
/// writes `1` rather than `1.0e0`, which parses as an integer, so both are read.
fn float(value: &Yaml) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_i64().map(integer_as_float))
}

/// An integer written in a file, as a float.
#[expect(
    clippy::cast_precision_loss,
    reason = "an integer beyond 2^53 has no exact float, and the nearest is the only reading of it \
              there is; every field's own range check then judges it"
)]
fn integer_as_float(whole: i64) -> f64 {
    whole as f64
}

/// A whole number that fits `T`, which every setting the DX7 numbers is.
fn small<T: TryFrom<i64>>(value: &Yaml) -> Option<T> {
    value.as_i64().and_then(|whole| T::try_from(whole).ok())
}

/// The file's contents version, checked against the one this version reads.
fn contents_of(document: &Yaml, file: &Path) -> Result<(), Error> {
    let contents = document["contents"].as_i64().ok_or_else(|| {
        not_a_patch(
            file,
            "it has no contents version, so it is not a patch".to_owned(),
        )
    })?;
    let contents = u32::try_from(contents)
        .ok()
        .filter(|contents| *contents > 0)
        .ok_or_else(|| {
            not_a_patch(
                file,
                "its contents version is not a value this instrument can use".to_owned(),
            )
        })?;
    if contents > CONTENTS_VERSION {
        return Err(Error::FormatNotRead {
            file: file.to_path_buf(),
            found: contents,
        });
    }
    Ok(())
}

/// The algorithm: a feedback loop from one operator into another where the file names one, what
/// modulates what, and the carriers. An operator that is not present is silent and connected to
/// nothing, whatever the file says.
fn algorithm_of(top: &Fields<'_>, present: [bool; OPERATORS]) -> Result<Algorithm, Error> {
    let mut algorithm = top.optional("feedback loop", Algorithm::empty(), |value| {
        match value.as_vec()?.as_slice() {
            [tapped, into] => looping(small(tapped)?, small(into)?),
            _ => None,
        }
    })?;
    for operator in Operator::ALL {
        algorithm = algorithm.set_carrier(operator, false);
    }
    let operator = |value: &Yaml| small::<u8>(value).and_then(Operator::new);
    let routing = |what: &str| not_a_patch(top.file, format!("it has no {what}"));
    let unusable = || {
        not_a_patch(
            top.file,
            "its list of what modulates what is not a value this instrument can use".to_owned(),
        )
    };
    let pairs = top
        .get("modulates")
        .and_then(Yaml::as_vec)
        .ok_or_else(|| routing("list of what modulates what"))?;
    for pair in pairs {
        let Some([from, to]) = pair.as_vec().map(Vec::as_slice) else {
            return Err(unusable());
        };
        let (Some(from), Some(to)) = (operator(from), operator(to)) else {
            return Err(unusable());
        };
        algorithm = algorithm
            .connect(from, to)
            .map_err(|because| Error::Loops {
                file: top.file.to_path_buf(),
                because,
            })?;
    }
    let carriers = top
        .get("carriers")
        .and_then(Yaml::as_vec)
        .ok_or_else(|| routing("list of carriers"))?;
    for carrier in carriers {
        let carrier = operator(carrier).ok_or_else(|| top.wrong("list of carriers"))?;
        algorithm = algorithm.set_carrier(carrier, true);
    }
    // Nothing this program writes connects an absent operator, because removing an operator removes
    // its connections, but a file edited by hand can; a hidden carrier, or a hidden operator
    // modulating a visible one, is worse than a file silently tidied.
    for (absent, _) in Operator::ALL
        .into_iter()
        .zip(present)
        .filter(|(_, present)| !*present)
    {
        algorithm = algorithm.set_carrier(absent, false);
        for other in Operator::ALL {
            algorithm = algorithm
                .disconnect(absent, other)
                .disconnect(other, absent);
        }
    }
    Ok(algorithm)
}

/// An algorithm with no connections, no carriers, and a feedback loop from `tapped` into `into`,
/// or `None` where no ready-made algorithm has that loop.
///
/// Such a loop comes only from a ready-made algorithm, DX7 algorithm 4 or 6, and editing the
/// routing keeps it. The routing a file describes is therefore rebuilt on the ready-made algorithm
/// with that loop, as the screen edits it, rather than on an empty one.
fn looping(tapped: u8, into: u8) -> Option<Algorithm> {
    let mut algorithm = (1..)
        .take(CLASSIC_ALGORITHMS)
        .filter_map(graph::classic)
        .find(|algorithm| {
            algorithm
                .long_loop()
                .is_some_and(|found| (found.tapped.get(), found.into.get()) == (tapped, into))
        })?;
    for from in Operator::ALL {
        algorithm = algorithm.set_carrier(from, false);
        for to in Operator::ALL {
            algorithm = algorithm.disconnect(from, to);
        }
    }
    Some(algorithm)
}

/// Every operator the file describes, and which are present.
///
/// The operator an entry describes is its `number`, or else its position in the list, so that a
/// file listing six operators without numbers, as one written by hand may, holds all six. A slot
/// the file does not describe holds [`OperatorSetting::unused`].
fn operators_of(
    top: &Fields<'_>,
) -> Result<([OperatorSetting; OPERATORS], [bool; OPERATORS]), Error> {
    let listed = top
        .get("operators")
        .and_then(Yaml::as_vec)
        .ok_or_else(|| not_a_patch(top.file, "it has no operators".to_owned()))?;
    if listed.is_empty() || listed.len() > OPERATORS {
        return Err(not_a_patch(
            top.file,
            format!("it has no settings for between one and {OPERATORS} operators"),
        ));
    }
    let mut operators = [OperatorSetting::unused(); OPERATORS];
    let mut present = [false; OPERATORS];
    for (position, map) in (1..).zip(listed) {
        let at_position = Fields {
            map,
            file: top.file,
            whose: "an operator's ",
        };
        let which = at_position.optional("number", position, |value| {
            small::<usize>(value).filter(|number| (1..=OPERATORS).contains(number))
        })?;
        if present[which - 1] {
            return Err(not_a_patch(
                top.file,
                format!("it describes operator {which} twice"),
            ));
        }
        let whose = format!("operator {which}'s ");
        let mut operator = operator_of(&Fields {
            map,
            file: top.file,
            whose: &whose,
        })?;
        // An absent keyboard level scaling block is no scaling with the headroom that follows from
        // Level and Vel sens, since the block is written wherever it holds anything else.
        if map["keyboard level scaling"].is_badvalue() {
            operator.level_scaling = unscaled(&operator);
        }
        operators[which - 1] = operator;
        present[which - 1] = true;
    }
    Ok((operators, present))
}

/// One operator's settings.
fn operator_of(fields: &Fields<'_>) -> Result<OperatorSetting, Error> {
    let unit = |value: &Yaml| float(value).and_then(Unit::new);
    let rate = |value: &Yaml| small(value).and_then(Rate::new);
    let scaling_whose = format!("{}keyboard level scaling ", fields.whose);
    Ok(OperatorSetting {
        controls: Controls {
            interior: fields.required("interior", unit)?,
            shape: fields.each("shape", unit)?,
        },
        orientation: Orientation {
            inverted: fields.optional("invert", false, Yaml::as_bool)?,
            reversed: fields.optional("reverse", false, Yaml::as_bool)?,
        },
        tuning: tuning_of(fields)?,
        start: fields.required("start", |value| float(value).and_then(Phase::new))?,
        amount: fields.required("modulation index", |value| {
            float(value).and_then(ModulationIndex::new)
        })?,
        feedback: fields.optional("feedback", ModulationIndex::NONE, |value| {
            float(value).and_then(ModulationIndex::new)
        })?,
        // From silence to the loudest an operator can be, which is all the dial offers; the player
        // would otherwise clamp anything outside it with nothing said.
        level: fields.required("level", |value| float(value).and_then(Level::new))?,
        velocity: fields.optional("velocity sensitivity", VelocitySensitivity::NONE, |value| {
            small(value).and_then(VelocitySensitivity::new)
        })?,
        // Replaced by the headroom that follows from Level and Vel sens where absent
        // ([`operators_of`]).
        level_scaling: fields.optional_block(
            "keyboard level scaling",
            LevelScaling::NONE,
            &scaling_whose,
            level_scaling_of,
        )?,
        amp_mod_sensitivity: fields.optional(
            "amplitude modulation sensitivity",
            AmpModSensitivity::NONE,
            |value| small(value).and_then(AmpModSensitivity::new),
        )?,
        envelope: Envelope {
            levels: fields.each("levels", unit)?,
            rates: fields.each("rates", rate)?,
            scaling: fields.optional("rate scaling", RateScaling::NONE, |value| {
                small(value).and_then(RateScaling::new)
            })?,
        },
    })
}

/// An operator's frequency: `fixed` where the file names one, else `ratio`, each with its own
/// detune.
fn tuning_of(fields: &Fields<'_>) -> Result<Tuning, Error> {
    let detune = |value: &Yaml| small(value).and_then(Detune::new);
    if fields.get("fixed").is_some() {
        Ok(Tuning::Fixed {
            at: fields.required("fixed", |value| float(value).and_then(Frequency::new))?,
            detune: fields.optional("fixed detune", Detune::NONE, detune)?,
        })
    } else {
        Ok(Tuning::Ratio {
            // Positive and finite: a negative or zero ratio would leave the operator silent with
            // nothing said.
            ratio: fields.required("ratio", |value| float(value).and_then(FrequencyRatio::new))?,
            detune: fields.optional("detune", Detune::NONE, detune)?,
        })
    }
}

/// An operator's keyboard level scaling block.
fn level_scaling_of(fields: &Fields<'_>) -> Result<LevelScaling, Error> {
    let depth = |value: &Yaml| small(value).and_then(ScalingDepth::new);
    let curve = |value: &Yaml| small(value).and_then(|number: u8| Curve::try_from(number).ok());
    Ok(LevelScaling {
        break_point: fields.required("break point", |value| small(value).and_then(Key::new))?,
        left: fields.required("left depth", depth)?,
        right: fields.required("right depth", depth)?,
        left_curve: fields.required("left curve", curve)?,
        right_curve: fields.required("right curve", curve)?,
        headroom: fields.required("headroom", small)?,
    })
}

/// The LFO block.
fn lfo_of(fields: &Fields<'_>) -> Result<Lfo, Error> {
    let depth = |value: &Yaml| small(value).and_then(LfoDepth::new);
    Ok(Lfo {
        rate: fields.required("rate", |value| small(value).and_then(LfoRate::new))?,
        delay: fields.required("delay", |value| small(value).and_then(LfoDelay::new))?,
        pitch_depth: fields.required("pitch modulation depth", depth)?,
        amp_depth: fields.required("amplitude modulation depth", depth)?,
        pitch_sensitivity: fields.required("pitch modulation sensitivity", |value| {
            small(value).and_then(PitchSensitivity::new)
        })?,
        // Written and read by name, so that a file edited by hand says `triangle` rather than 0. An
        // unknown name is refused rather than replaced by a waveform nobody chose.
        waveform: fields.required("waveform", |value| {
            let named = value.as_str()?;
            LfoWaveform::ALL
                .into_iter()
                .find(|waveform| waveform.name() == named)
        })?,
        key_sync: fields.required("key sync", Yaml::as_bool)?,
    })
}

/// One pitch envelope: four rates and four levels, each 0 to 99.
fn pitch_envelope_of(fields: &Fields<'_>) -> Result<PitchEnvelope, Error> {
    let rates: [u8; pitch_envelope::STAGES] = fields.each("rates", small)?;
    let levels: [u8; pitch_envelope::STAGES] = fields.each("levels", small)?;
    PitchEnvelope::new(rates, levels).ok_or_else(|| {
        not_a_patch(
            fields.file,
            format!("{}settings are not all from 0 to 99", fields.whose),
        )
    })
}

/// Each operator's own pitch envelope, where the file gives each one: `None` where the operators
/// share one.
fn own_pitch_envelopes_of(top: &Fields<'_>) -> Result<Option<[PitchEnvelope; OPERATORS]>, Error> {
    let Some(listed) = top.get("pitch envelope per operator") else {
        return Ok(None);
    };
    let listed: &[Yaml; OPERATORS] = listed
        .as_vec()
        .and_then(|listed| listed.as_slice().try_into().ok())
        .ok_or_else(|| {
            not_a_patch(
                top.file,
                format!("its pitch envelope per operator does not name {OPERATORS}"),
            )
        })?;
    let mut own = [PitchEnvelope::FLAT; OPERATORS];
    for ((slot, map), operator) in own.iter_mut().zip(listed).zip(Operator::ALL) {
        let whose = format!("operator {operator}'s pitch envelope's ");
        *slot = pitch_envelope_of(&Fields {
            map,
            file: top.file,
            whose: &whose,
        })?;
    }
    Ok(Some(own))
}
