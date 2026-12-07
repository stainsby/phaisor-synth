//! The patch a new instrument opens with, and the waveform dial positions that go with it.
//!
//! One definition of the opening patch and the opening operator, for the instrument as it opens,
//! for New, and for an operator added or reset: separate copies of these numbers can disagree.

use phaisor_engine::graph::{Algorithm, OPERATORS};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo, PitchSensitivity};
use phaisor_engine::op::{
    FrequencyRatio, LevelScaling, ModulationIndex, Tuning, VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, MOST_LIKE_A_SINE, Orientation, Phase, Unit};
use phaisor_io::sound::default_envelope;
use phaisor_patch::{OperatorSetting, Patch, Transpose};

use super::operator::MODULATION_OPENS_AT;
use crate::controls::{HOW_MANY, Panel, unit_held};

/// The patch the instrument opens with.
///
/// One operator, present and a carrier, so that the player does not have to add the first operator
/// every time. The other five are set up ready to be added, with a
/// level and a modulation amount, so that adding one or routing it is audible at once.
///
/// Each operator is specified the DX7's way and raised to maximum velocity, as an import is
/// (`phaisor_patch::dx7::raised_to_full_velocity`), and then given Level at the top of its
/// dial (`at_full_level`).
pub fn opening_patch() -> Patch {
    let operators = std::array::from_fn(opening_operator_shaped);
    let mut present = [false; OPERATORS];
    present[0] = true;
    Patch {
        envelopes_linked: false,
        keyboard_scaling_linked: false,
        own_pitch_envelopes: None,
        algorithm: Algorithm::empty(),
        operators,
        // No LFO modulation, with pitch modulation sensitivity at maximum (and amplitude
        // modulation sensitivity at maximum on each operator), so that raising either depth is
        // heard at once. `Lfo::STILL` has both depths at 0, so this patch plays bit for bit as it
        // would with the sensitivities at 0, which
        // `the_opening_sound_is_unchanged_by_opening_the_oscillators_gates` asserts.
        lfo: Lfo {
            pitch_sensitivity: PitchSensitivity::STRONGEST,
            ..Lfo::STILL
        },
        pitch_envelope: PitchEnvelope::FLAT,
        present,
        transpose: Transpose::NONE,
        // Oscillator key sync on, the DX7's default: every operator restarts its phase at each
        // note, so every note starts identically.
        osc_key_sync: true,
    }
}

/// One operator's settings as the instrument opens with them, which an operator added with Add op
/// or restored with Reset op also gets.
pub(super) fn opening_operator() -> OperatorSetting {
    opening_operator_shaped(0)
}

/// One operator's settings as the instrument opens with them, at its index in the opening patch.
///
/// The operators differ only in their waveform: the first has the most sine-like one, the others
/// the waveform `opening_shapes` gives the operators set up ready to be added.
///
/// Specified the DX7's way, raised to maximum velocity, and given Level at the top of its dial.
fn opening_operator_shaped(which: usize) -> OperatorSetting {
    let (controls, orientation) = opening_shapes()[usize::from(which != 0)];
    at_full_level(OperatorSetting {
        // Raw control values, not handle positions, with the switches they need on the narrowed
        // dials. The first operator's is the most sine-like waveform the waveform layer can make:
        // a less sine-like opening waveform, with 0.91% of its energy at the fundamental, is heard
        // an octave high.
        controls,
        orientation,
        tuning: Tuning::from_ratio(FrequencyRatio::ONE),
        start: Phase::new(0.0).expect("zero is within the cycle"),
        amount: ModulationIndex::new(MODULATION_OPENS_AT).expect("a real amount"),
        feedback: ModulationIndex::NONE,
        // Specified at the DX7's full output level and raised, then put at the top of the Level
        // dial by `at_full_level`.
        level: Level::DX7_FULL,
        // Moderate velocity sensitivity. Velocity reaches the level only through each operator's
        // Vel sens, so at 0 an operator would play at one level whatever the velocity.
        velocity: VelocitySensitivity::new(2).expect("two is one of the eight settings"),
        level_scaling: LevelScaling::NONE,
        // Amplitude modulation sensitivity at maximum. That is not LFO modulation: nothing moves
        // until the LFO's Level (amplitude modulation depth) is raised, and when it is, it is
        // heard.
        amp_mod_sensitivity: AmpModSensitivity::STRONGEST,
        envelope: opening_envelope(),
    })
}

/// An operator specified the DX7's way, raised to maximum velocity, with its Level then put at the
/// top of the Level dial, which reads 0.0 dB.
///
/// A new operator's Level is at the top of its dial. Raised alone, an operator specified at the
/// DX7's full output level with Vel sens 2 opens 3.8 dB below the top. Its Modulation keeps
/// what the raise gave it; its keyboard level scaling headroom is worked out from the Level
/// wherever an operator is settled.
fn at_full_level(setting: OperatorSetting) -> OperatorSetting {
    OperatorSetting {
        level: Level::LOUDEST,
        ..phaisor_patch::dx7::raised_to_full_velocity(setting)
    }
}

/// The envelope a new operator opens with: the engine's own, with each level moved to the nearest
/// of the DX7's hundred envelope level settings.
///
/// The screen holds an envelope level on the DX7's levels, and a reading typed in sets that level
/// exactly (`ST.SCREEN.04` criterion 2). The engine's own opening levels, 0.7 and 0, are not on any
/// of those settings, so a player who read -3.0 dB off a new operator and typed it into another
/// would get 0.7071, not 0.7. Moved here, the opening patch is one the screen can describe. The
/// cost, reasoned rather than measured: the sustained level rises by 0.09 dB, and 0 becomes the
/// instrument's floor of 3.2e-5, which the engine plays identically because both are at or below
/// its envelope's floor.
fn opening_envelope() -> phaisor_engine::op::Envelope {
    let mut envelope = default_envelope();
    for level in &mut envelope.levels {
        let setting = phaisor_patch::dx7::envelope_setting(level.get());
        *level = Unit::new(phaisor_patch::dx7::envelope_strength(setting))
            .expect("a measured strength is within nothing to full");
    }
    envelope
}

/// Four raw control values, as controls, held inside their range.
///
/// Raw means the numbers the waveform layer consumes, not handle positions. The two differ wherever
/// the even-travel layout bends, which is nearly everywhere.
pub(super) fn raw_controls(values: [f64; HOW_MANY]) -> Controls {
    Controls {
        interior: unit_held(values[0]),
        shape: [
            unit_held(values[1]),
            unit_held(values[2]),
            unit_held(values[3]),
        ],
    }
}

/// Where to put the four handles so that the controls read these values, with the handles
/// wherever the instrument opens them.
///
/// The conversion itself is [`Panel::showing`], beside the forward conversion it reverses; this
/// only chooses the starting handles the interface passes. A patch arriving from a file gets the
/// opening positions, because the panel it replaces may be showing a different operator entirely.
pub(super) fn handles_for(setting: &OperatorSetting) -> Panel {
    handles_for_held(&setting.controls, setting.orientation, Panel::default())
}

/// The handle positions for each operator of the patch the instrument opens with.
///
/// Computed once and kept, as [`opening_shapes`] is: the computation is a numerical inversion,
/// measured at about 3 ms per operator, and every new setting needs the same twelve panels, which
/// would make each cost 40 ms.
pub(super) fn opening_panels() -> [Panel; OPERATORS] {
    static WORKED_OUT: std::sync::OnceLock<[Panel; OPERATORS]> = std::sync::OnceLock::new();
    *WORKED_OUT.get_or_init(|| {
        let patch = opening_patch();
        std::array::from_fn(|which| handles_for(&patch.operators[which]))
    })
}

/// An opening waveform, moved to the nearest one its four dials can describe.
///
/// So that the screen can describe a new operator exactly (`ST.SCREEN.04` criterion 2): its
/// handles are worked out and held on a step by [`handles_for`], and it plays the waveform those
/// handles give. The cost, measured by printing both: the handles move from 0.5000009 and 2.7e-8
/// to 0.5 and 0, and the largest of the engine's four controls moves by 6.4e-8 of its range
/// (0.180288526 to 0.180288462); the middle waveform moves by under 1e-15.
fn on_the_dials(controls: Controls) -> (Controls, Orientation) {
    let (_, switches) =
        Panel::showing_with_switches(&controls, Orientation::AS_IS, Panel::default());
    (
        handles_for_held(&controls, Orientation::AS_IS, Panel::default()).as_controls(),
        switches,
    )
}

/// The two waveforms a new operator opens with, the most sine-like and the middle of every
/// control, each moved onto the dials by [`on_the_dials`].
///
/// Computed once and kept, because the computation measures the Knot's travel a few hundred times,
/// and every new instrument, and every test that starts one, asks for these.
pub(super) fn opening_shapes() -> [(Controls, Orientation); 2] {
    static WORKED_OUT: std::sync::OnceLock<[(Controls, Orientation); 2]> =
        std::sync::OnceLock::new();
    *WORKED_OUT.get_or_init(|| {
        let [interior, first, second, third] = MOST_LIKE_A_SINE;
        [
            on_the_dials(raw_controls([interior, first, second, third])),
            on_the_dials(raw_controls([0.5, 0.5, 0.5, 0.5])),
        ]
    })
}

/// The same, told where the handles already sit.
///
/// Each handle is held on the nearest step its reading shows (`controls::READING_STEPS`), so a dial
/// worked out from a patch shows a number that, typed back, puts it exactly where it is. The
/// inversion is numerical and lands slightly off any step (the opening operator's Knot at
/// 0.5000009), and an unrounded position typed back as 0.50 would differ. The patch is not changed
/// by this: the operator's controls are left as they arrived until a dial is moved.
pub(super) fn handles_for_held(
    controls: &Controls,
    orientation: Orientation,
    held: Panel,
) -> Panel {
    let worked_out = Panel::showing_with_switches(controls, orientation, held)
        .0
        .values();
    Panel::at(std::array::from_fn(|which| {
        crate::controls::on_a_step(which, worked_out[which])
    }))
}
