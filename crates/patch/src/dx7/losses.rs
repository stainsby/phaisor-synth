//! What an import could not reproduce exactly about a voice.
//!
//! implements: CAP.PATCH.IMPORT

use super::Unpacked;

/// The envelope rate from which this instrument plays a full rise or a full fall more slowly than
/// the DX7 does.
///
/// A decision of the engine's, not a limit of the reading: its click bound and its shortest segment
/// take precedence over reproducing the DX7 exactly, so from this rate up a segment between silence
/// and full level is lengthened. Fifteen of the hundred rates are affected: at rate 85 a full rise
/// takes 3.7 ms, and the fastest full fall takes 15.0 ms (measured through the engine's
/// `seconds_between` on 2026-12-05). `the_fastest_rates_reported_are_those_the_engine_lengthens`
/// fails if the engine comes to lengthen from another rate.
pub(super) const FASTER_THAN_THE_FLOOR: u8 = 85;

/// One thing an import could not reproduce exactly about one voice: reproduced, but not exactly.
///
/// `CAP.PATCH.IMPORT` returns the setting together with a plain statement of what could not be
/// honoured, and `ST.PATCH.02` criterion 3 asks that the statement be about that voice and say for
/// each item whether it was ignored or approximated. Every DX7 parameter is imported, so nothing is
/// ignored, and every item is approximated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loss {
    /// What was not reproduced exactly, as the person reads it.
    pub what: String,
}

/// What this instrument cannot reproduce exactly about one voice of a bank.
///
/// Every item is found from that voice's own settings, never from a general list, because a
/// statement true of DX7 voices in general tells a person nothing about the one they imported. A
/// voice that uses none of these returns an empty list, which is a real answer.
///
/// The items are the parameters `docs/reference/dx7-parameter-coverage.md` records as not fully
/// supported. When this instrument reproduces one exactly, its line here goes.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn what_was_lost(sound: &Unpacked) -> Vec<Loss> {
    let mut lost = Vec::new();
    let mut say = |what: String| lost.push(Loss { what });

    // Not reported, because each is reproduced exactly: velocity sensitivity and rate scaling, by
    // the DX7's own tables; keyboard level scaling (`level_scaling_of` in `convert.rs`), which the
    // renderer applies as a gain at the note played; amplitude modulation sensitivity, by the
    // DX7's own arithmetic; detune, on a ratio operator by the DX7's rule, which narrows the
    // detune as the note rises, and on a fixed-frequency operator upward
    // (`Detune::factor_when_fixed`); and the pitch envelope, whose segments are linear in octaves
    // as the engine renders them.

    // The LFO is imported in full: speed, delay, both depths, waveform and pitch modulation
    // sensitivity. Both instruments have one LFO for all voices, and with key sync off both run it
    // freely. In poly mode the DX7 hardware (firmware 1.8) restarts the LFO at every note-on when
    // key sync is on, and restarts its delay at every note-on whatever key sync is set to; this
    // instrument restarts both only at the first note of a phrase (`ST.TONE.07` criterion 7), as
    // Dexed does. Each difference is reported where either depth is non-zero.
    let lfo_heard = sound.lfo.pitch_depth != 0 || sound.lfo.amp_depth != 0;
    if lfo_heard && sound.lfo.key_sync {
        say(
            "LFO key sync on: the LFO restarts at the first note of a phrase, where the DX7 \
             restarts it at every note, so a note added while others are held does not restart \
             the LFO"
                .to_owned(),
        );
    }
    if lfo_heard && sound.lfo.delay != 0 {
        say(
            "LFO delay: the delay restarts at the first note of a phrase, where the DX7 restarts \
             it at every note, so a note added while others are held does not delay the LFO again"
                .to_owned(),
        );
    }
    // Transpose and oscillator key sync are read and played, so neither is reported.

    // Envelopes are reproduced as the DX7 renders them, four levels and four rates with the segment
    // shapes measured from the reference renderer, except that the fastest rates are slowed so that
    // nothing clicks; a voice using one of those rates is reported.
    if sound
        .operators
        .iter()
        .flat_map(|operator| operator.rates)
        .any(|rate| rate >= FASTER_THAN_THE_FLOOR)
    {
        say(
            "the fastest envelope rates, which this instrument plays a little more slowly so that \
             nothing clicks"
                .to_owned(),
        );
    }
    // All eight feedback settings are reachable, because the feedback operator steps forward in
    // time as the DX7's does. From setting 5 the loop does not settle, so its character is
    // reproduced and its exact samples are not; a voice at such a setting is reported.
    if sound.feedback >= 5 {
        say(
            "feedback at 5 or above, where the loop is chaotic: its character is reproduced and \
             its exact samples are not, as is true of the DX7 itself"
                .to_owned(),
        );
    }

    lost
}
