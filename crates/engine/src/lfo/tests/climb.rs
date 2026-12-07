//! The pitch while the delay climbs: the phase offset, integrated piece by piece over the climb,
//! is the integral of the pitch the depth reached at each moment.

use super::{allowed_by_the_depth, first_note_after, lfo, pitch_ratio_at};
use crate::lfo::dx7::LEAD;
use crate::lfo::vibrato::{MOST_PIECES, SINE_NODES, STRAIGHT_NODES};
use crate::lfo::{ControlDepth, LfoClock, LfoDepth, LfoWaveform, PreparedLfo};
use crate::test_support::{count_to_f64, moment};

/// The notes every climb test plays: each waveform at the slowest, a slow, a middling, a fast and
/// the fastest rate, with the shortest, a short, a middling and the two longest delays, at the
/// greatest depth with and without the mod wheel part way up, each struck as a first note on an
/// instrument just opened, as a first note on one open an hour with Key sync off, partway up the
/// climb, and half of `LEAD` either side of where the depth starts to rise and of where it reaches
/// full, where the delay's own arithmetic and the climb's meet. 4,200 notes.
fn climbing_notes() -> Vec<(String, PreparedLfo, LfoClock)> {
    let wheel = ControlDepth {
        pitch: LfoDepth::new(50).expect("a depth at or below 99"),
        amp: LfoDepth::NONE,
    };
    let mut notes = Vec::new();
    for shape in LfoWaveform::ALL {
        for rate in [0, 9, 30, 70, 99] {
            for delay in [1, 30, 64, 90, 99] {
                for controls in [ControlDepth::NONE, wheel] {
                    let prepared =
                        PreparedLfo::with_controls(&lfo(rate, delay, 99, 0, 7, shape), controls);
                    let ramp = prepared.ramp;
                    let rises =
                        ramp.waits + ramp.climbs * (prepared.octaves_at_once / prepared.octaves);
                    let full = ramp.waits + ramp.climbs;
                    // A note whose delay has run `waited` seconds; the depth the delay reports is
                    // read `LEAD` later than that.
                    let played = |waited: f64| LfoClock {
                        delay: waited.max(0.0),
                        phase: waited.max(0.0) + 0.37,
                    };
                    for (how, before) in [
                        ("just opened", LfoClock::AT_THE_BEGINNING),
                        ("open an hour", first_note_after(3600.0)),
                        (
                            "partway up the climb",
                            played(ramp.waits + ramp.climbs * 0.7 - LEAD),
                        ),
                        ("just before the rise", played(rises - LEAD * 1.5)),
                        ("just after the rise", played(rises - LEAD * 0.5)),
                        ("just before full depth", played(full - LEAD * 1.5)),
                        ("just after full depth", played(full - LEAD * 0.5)),
                    ] {
                        notes.push((
                            format!(
                                "{} at Rate {rate}, Delay {delay}, wheel {}, {how}",
                                shape.name(),
                                controls.pitch.get()
                            ),
                            prepared,
                            before,
                        ));
                    }
                }
            }
        }
    }
    notes
}

/// When the climb ends, in seconds into a note whose LFO state when it began is `before`.
fn climb_ends(prepared: &PreparedLfo, before: LfoClock) -> f64 {
    (prepared.ramp.waits + prepared.ramp.climbs - before.delay - LEAD).max(0.0)
}

/// At every moment of a note, before, during and after the delay's climb, the phase offset changes
/// at exactly the frequency ratio the DX7 applies at that moment: two raised to the pitch
/// modulation the LFO stands at, with the depth the delay has admitted by then. Read as a central
/// difference over 0.1 µs either side, at 400 moments from the key to a tenth of a second past the
/// climb, on each of the 4,200 notes of `climbing_notes`, it agrees to 1e-5 of the frequency.
///
/// This is the whole of what the phase offset is for: its rate of change is the pitch, and the
/// pitch at a moment depends on the depth at that moment, not on the depth at any other. Any fault
/// in how the climb is integrated shows here as a difference: a corner of the climb moved or left
/// out, the depth taken at the wrong time, the wrong area for sample-and-hold, or a quadrature too
/// coarse for its pieces.
///
/// Moments where the waveform jumps within the 0.2 µs are skipped, since the rate there is between
/// two values and the reading is their mean. The tolerance is the reading's own error: a corner of
/// the climb, where the depth's rate of change steps, moves a central difference by up to a
/// quarter of the step times the interval, at most 37 times 0.1 µs, about 1e-6, and rounding in the
/// offsets about 1e-8.
#[test]
fn the_pitch_is_the_depth_reached_at_each_moment() {
    let step = 1e-7;
    let mut failures = Vec::new();
    for (name, prepared, before) in climbing_notes() {
        let vibrato = prepared.vibrato(before);
        let until = climb_ends(&prepared, before) + 0.1;
        let mut worst: f64 = 0.0;
        let mut worst_at = 0.0;
        for n in 0..400 {
            let at = step + until * f64::from(n) / 400.0;
            let on_each_side =
                [at - step, at + step].map(|side| prepared.state_at(moment(side), before).value);
            if (on_each_side[1] - on_each_side[0]).abs() > 0.01 {
                continue;
            }
            let expected = prepared
                .octaves(prepared.state_at(moment(at), before))
                .exp2()
                - 1.0;
            let read = pitch_ratio_at(&vibrato, at, step);
            if (read - expected).abs() > worst {
                worst = (read - expected).abs();
                worst_at = at;
            }
        }
        if worst > 1e-5 {
            failures.push(format!(
                "{name}: the pitch differs from the depth reached by {worst:e} of the frequency at \
                 {worst_at} s"
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of the notes:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The phase offset has no step where the climb is cut: at the climb's start and end and at every
/// half cycle of the LFO within it, the offsets a nanosecond either side differ by no more than the
/// pitch can carry the phase in two nanoseconds, and the offsets at the cut and at the doubles
/// either side of it by no more than rounding, on each note of `climbing_notes`.
///
/// `the_pitch_is_the_depth_reached_at_each_moment` reads the rate of change between the cuts; this
/// reads the cuts themselves, where the climb's running sums join, so that between them the two
/// say the offset is the integral of the pitch. A running sum one piece out, or a piece started
/// from the wrong place, is a step in the phase, heard as a click.
#[test]
fn the_phase_offset_does_not_step_where_the_climb_is_cut() {
    let either_side = 1e-9;
    let mut failures = Vec::new();
    for (name, prepared, before) in climbing_notes() {
        let vibrato = prepared.vibrato(before);
        let ends = climb_ends(&prepared, before);
        if ends <= 0.0 {
            continue;
        }
        // Asking for a moment past the climb works the climb out, which is what this test reads.
        let _ = vibrato.phase_offset_per_hz(moment(ends + 0.01));
        let climb = vibrato
            .climb
            .get()
            .expect("worked out by the moment past the climb");
        let mut cuts: Vec<f64> = (0..climb.pieces)
            .map(|piece| vibrato.piece_starts(climb, piece))
            .collect();
        cuts.push(climb.ends);
        let allowed = (allowed_by_the_depth(&prepared) + 1.0) * 2.0 * either_side + 1e-14;
        for cut in cuts {
            if cut - either_side < 0.0 {
                continue;
            }
            // A nanosecond either side, and the cut itself with the doubles on each side of it,
            // where the arithmetic chooses between its branches by rounding.
            let read = |at: f64| vibrato.phase_offset_per_hz(moment(at));
            let around = [
                cut - either_side,
                cut.next_down(),
                cut,
                cut.next_up(),
                cut + either_side,
            ];
            let readings = around.map(read);
            let step = readings[4] - readings[0];
            let close = readings[1..4]
                .iter()
                .map(|reading| (reading - readings[2]).abs())
                .fold(0.0, f64::max);
            if step.abs() > allowed || close > 1e-14 {
                failures.push(format!(
                    "{name}: the offset steps by {step:e} s across {cut} s into the note, where the \
                     pitch allows {allowed:e}, and by {close:e} s between neighbouring doubles"
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} cuts:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The phase offset at the end of the climb agrees with adding up the pitch the LFO stands at,
/// microsecond by microsecond from the key, by a route that shares nothing with the climb's
/// arithmetic but the LFO's state at each moment: for every waveform, at the slowest rate and a
/// middling one, with the mod wheel part way up on one of them.
///
/// The tolerance is the sum's own error. Where the waveform jumps, the midpoint of a microsecond
/// can fall either side, which is up to the jump times a microsecond; elsewhere the error is below
/// 1e-12. The jumps are counted as the sum goes.
#[test]
fn the_climb_agrees_with_adding_the_pitch_up() {
    let wheel = ControlDepth {
        pitch: LfoDepth::new(50).expect("a depth at or below 99"),
        amp: LfoDepth::NONE,
    };
    let step = 1e-6;
    for shape in LfoWaveform::ALL {
        for (rate, delay, controls) in [(0, 99, ControlDepth::NONE), (35, 70, wheel)] {
            let prepared = PreparedLfo::with_controls(&lfo(rate, delay, 99, 0, 7, shape), controls);
            let before = first_note_after(7.25);
            let until = climb_ends(&prepared, before) + 0.01;
            let mut summed = 0.0;
            let mut jumps = 0.0;
            let mut last = prepared.state_at(moment(0.0), before).value;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a few seconds in microseconds"
            )]
            let points = (until / step) as u32;
            for n in 0..points {
                let middle = (f64::from(n) + 0.5) * step;
                let state = prepared.state_at(moment(middle), before);
                if (state.value - last).abs() > 0.01 {
                    jumps += 1.0;
                }
                last = state.value;
                summed += (prepared.octaves(state).exp2() - 1.0) * step;
            }
            let end = f64::from(points) * step;
            let offset = prepared.vibrato(before).phase_offset_per_hz(moment(end));
            let allowed = jumps * 2.0 * step + 1e-9;
            assert!(
                (offset - summed).abs() <= allowed,
                "the {} shape at Rate {rate}, Delay {delay}: the offset is {offset} s and the \
                 pitch adds up to {summed} s, {} apart where {allowed:e} is allowed",
                shape.name(),
                (offset - summed).abs()
            );
        }
    }
}

/// A moment's phase offset is the same to the bit whichever moment first asked for the climb and
/// in whatever order moments are asked, so it does not depend on where a block begins or how long
/// it is. Checked against a fresh `Vibrato` for every moment, which works the climb out from that
/// moment alone.
#[test]
fn a_moment_reads_the_same_whichever_block_asks() {
    for (name, prepared, before) in climbing_notes().into_iter().step_by(7) {
        let until = climb_ends(&prepared, before) + 0.05;
        let mut moments: Vec<f64> = (0..200).map(|n| until * f64::from(n) / 200.0).collect();
        // Out of order, so that the shared one works its climb out at a moment in the middle.
        moments.rotate_left(117);
        moments.reverse();
        let shared = prepared.vibrato(before);
        for at in moments {
            assert_eq!(
                shared.phase_offset_per_hz(moment(at)).to_bits(),
                prepared
                    .vibrato(before)
                    .phase_offset_per_hz(moment(at))
                    .to_bits(),
                "{name}, {at} s into the note"
            );
        }
    }
}

/// Every climb, at every Rate and Delay, fits in the pieces kept for it: twice the cycles it
/// holds, plus a part-piece at each end, is no more than `MOST_PIECES`.
#[test]
fn every_climb_fits_in_its_pieces() {
    let mut most: f64 = 0.0;
    for rate in 0..=99 {
        for delay in 1..=99 {
            let prepared = PreparedLfo::of(&lfo(rate, delay, 99, 0, 7, LfoWaveform::Sine));
            most = most.max(2.0 * prepared.frequency * prepared.ramp.climbs + 2.0);
        }
    }
    println!("the most pieces a climb needs: {most}");
    assert!(
        most <= count_to_f64(MOST_PIECES),
        "a climb needs {most} pieces where {MOST_PIECES} are kept"
    );
}

/// Both quadrature rules integrate every polynomial up to the degree an `n`-point Gauss–Legendre
/// rule is exact for, 2n − 1, to rounding, and not the next degree, which shows the check can tell
/// a right table from a wrong one. At degree 2n the rules are out by 4.6e-5 and 1.8e-7, the rule's
/// known remainder.
#[test]
fn the_quadrature_is_exact_on_polynomials_it_should_be() {
    for nodes in [&STRAIGHT_NODES[..], &SINE_NODES[..]] {
        let points = 2 * nodes.len();
        let sum = |degree: i32| -> f64 {
            nodes
                .iter()
                .map(|&(node, weight)| weight * (node.powi(degree) + (-node).powi(degree)))
                .sum()
        };
        let exact = |degree: i32| -> f64 {
            if degree % 2 == 1 {
                0.0
            } else {
                2.0 / f64::from(degree + 1)
            }
        };
        let highest = i32::try_from(2 * points - 1).expect("a small degree");
        for degree in 0..=highest {
            assert!(
                (sum(degree) - exact(degree)).abs() < 1e-14,
                "the {points}-point rule gives {} for degree {degree}, where it is {}",
                sum(degree),
                exact(degree)
            );
        }
        assert!(
            (sum(highest + 1) - exact(highest + 1)).abs() > 1e-9,
            "the {points}-point rule is exact one degree beyond what Gauss–Legendre can be"
        );
    }
}
