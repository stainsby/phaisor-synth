//! The four copies of each shape: inverted and reversed waveforms sound the same alone (tests 13,
//! 15 and 16) and not as modulators (test 17).

use super::{
    ARRANGEMENTS, Seeded, carriers, default_controls, harmonic_energy, harmonics, modulated, phase,
    redundancy,
};
use crate::wave::basis::prepare_from_point;
use crate::wave::sphere::sphere_point;
use crate::wave::{Waveform, prepare};

/// Test 13: a waveform reversed in time, and a waveform inverted, have the same magnitude as the
/// original at each of the first 24 harmonics.
///
/// Time-reversed waveforms sound the same heard alone, and inverted ones do too, so every distinct
/// timbre appears at least four times in the control range.
///
/// "The same" here means the same magnitude at every harmonic, which is exact for an operator heard
/// on its own. It is not true of a modulator, whose waveform and not only its spectrum reaches the
/// output, so narrowing the range on the strength of this test alone would lose sounds. Test 17
/// measures that limit.
#[test]
fn reversing_or_inverting_a_waveform_leaves_the_sound_unchanged() {
    let mut rng = Seeded::new(24_681_357);
    let (mut worst_reversed, mut worst_inverted) = (0.0_f64, 0.0_f64);
    for _ in 0..25 {
        let controls = rng.controls();
        let original = prepare(controls);

        // Reversal, written out rather than sampled backwards. Running time backwards moves the
        // interior point to its mirror and changes the sign of every slope, leaving values and
        // curvatures alone. Constructing it this way makes the test evidence about the parameters
        // rather than about a reversed array of samples.
        let a = original.amplitudes;
        let reversed = Waveform::of(1.0 - original.interior(), [-a[0], a[1], a[2], -a[3], a[4]]);
        let inverted = prepare_from_point(controls.interior, sphere_point(controls).map(|v| -v));

        let base = harmonic_energy(&original);
        for (there, back) in base.iter().zip(harmonic_energy(&reversed).iter()) {
            worst_reversed = worst_reversed.max((there - back).abs());
        }
        for (there, back) in base.iter().zip(harmonic_energy(&inverted).iter()) {
            worst_inverted = worst_inverted.max((there - back).abs());
        }
    }
    println!(
        "largest difference at any harmonic — reversed {worst_reversed:.3e}, inverted {worst_inverted:.3e}"
    );
    assert!(
        worst_reversed < 1e-9,
        "a time-reversed waveform differed by {worst_reversed} at some harmonic, so reversal is \
         not the symmetry this test claims and the range may not be narrowed on it"
    );
    assert!(
        worst_inverted == 0.0,
        "an inverted waveform differed by {worst_inverted}; this one is exact by construction, so \
         any difference at all means the mirror guarantee has broken"
    );
}

/// Test 15: playing a cycle backwards is a move on the four controls, and this is the move: the
/// waveform at the reversed setting equals the original read backwards, to within 1e-9.
///
/// Test 13 builds the reversed waveform by hand from the five amplitudes, which is evidence about
/// the arithmetic underneath the controls, not about the controls themselves, and does not say
/// which part of the range reversal makes redundant. This test does.
///
/// Reversal sends the Knot to its mirror and runs both angles backwards; the first shape control
/// does not move. It is exact rather than approximate, which is what allows a tolerance this tight.
/// Running a cycle backwards flips the sign of every slope and leaves values and curvatures alone,
/// a diagonal operation on the five amplitudes. Carried back through the layer's construction,
/// that becomes a diagonal operation on the four free coordinates, and the RMS-level form at the
/// mirrored Knot is the form at the original with the same signs applied on both sides, so the
/// two factorisations differ only by those signs, which cancel. What remains is a change of sign
/// on two of the four coordinates of the point on the sphere: a reflection of both angles.
///
/// The residue is therefore rounding in the sines and cosines, not a modelling error.
#[test]
fn playing_a_cycle_backwards_is_a_move_on_the_four_controls() {
    let mut rng = Seeded::new(90_210_573);
    let mut worst = 0.0_f64;

    for _ in 0..200 {
        let controls = rng.controls();
        let original = prepare(controls);

        // What the layer produces at the reversed setting.
        let by_controls = prepare(redundancy::reversed(controls));

        // The same waveform read backwards: the value at `at` in the reversed cycle is the value
        // at `1 - at` in the original. This is the definition, and it is what the claim is
        // measured against.
        for step in 0..256 {
            let at = (f64::from(step) + 0.5) / 256.0;
            let there = by_controls.evaluate(phase(at));
            let back = original.evaluate(phase(1.0 - at));
            worst = worst.max((there - back).abs());
        }
    }

    println!(
        "largest difference between the reversed setting and the cycle read backwards: {worst:.3e}"
    );
    assert!(
        worst < 1e-9,
        "reversing the cycle is not the move on the controls this test claims — worst difference \
         {worst}. Nothing may narrow the control range on the strength of reversal until this holds"
    );
}

/// Test 16: every distinct timbre appears exactly four times in the control range, and the first
/// quarter turn of the second shape control holds exactly one of each.
///
/// The range covers reflected and inverted waveforms; this says by how much and what would remove
/// it. Inversion and reversal are each their own inverse and commute, so the settings that sound
/// alike come in fours: the setting, its inversion, its reversal, and both together.
///
/// The restriction: for a setting whose second shape control is `s`, the four settings' values of
/// that control are `s`, `s + 1/2`, `1 - s` and `1/2 - s`. For `s` anywhere in the first quarter
/// turn those four land one in each quarter, so that control restricted to its first quarter turn
/// meets every group of four exactly once, and no timbre is lost. That is a fourfold reduction on
/// one control, the cheapest place to take it: the other three keep their whole range.
///
/// This test does not say whether the restriction is safe to make. Two settings that sound alike
/// alone need not sound alike as modulators, which test 17 measures. This test establishes the
/// geometry; that one decides whether it may be used.
#[test]
fn a_quarter_turn_of_spin_holds_every_distinct_tone_exactly_once() {
    let mut rng = Seeded::new(11_235_813);

    let (mut worst_sound_gap, mut inside_the_quarter) = (0.0_f64, 0);
    let mut orbits = 0;

    for _ in 0..250 {
        let controls = rng.controls();
        let family = redundancy::orbit(controls);

        // The four really are four different settings, or the claim of a fourfold cover is empty.
        // A random draw never lands on the measure-zero settings where two of them coincide.
        for (i, one) in family.iter().enumerate() {
            for (j, other) in family.iter().enumerate().skip(i + 1) {
                assert!(
                    redundancy::apart(*one, *other) > 1e-6,
                    "settings {i} and {j} of the group of four are the same setting, so this \
                     sample says nothing about a fourfold cover"
                );
            }
        }

        // Each of the four has the same timbre: compared by harmonic magnitudes rather than by the
        // layer's distance, which compares waveforms rather than spectra.
        let base = harmonic_energy(&prepare(family[0]));
        for other in &family[1..] {
            let theirs = harmonic_energy(&prepare(*other));
            for (there, back) in base.iter().zip(theirs.iter()) {
                worst_sound_gap = worst_sound_gap.max((there - back).abs());
            }
        }

        // Exactly one of the four has the second shape control in its first quarter turn.
        let count = family.iter().filter(|c| c.shape[1].get() < 0.25).count();
        inside_the_quarter += count;
        orbits += 1;
        assert_eq!(
            count, 1,
            "a group of four had {count} settings with the second shape control in its first \
             quarter turn, so that range is not a clean choice of one from each group"
        );
    }

    println!(
        "{orbits} groups of four, {inside_the_quarter} of them with exactly one setting in the \
         first quarter turn of the second shape control; largest difference at any harmonic \
         within a group {worst_sound_gap:.3e}"
    );
    assert!(
        worst_sound_gap < 1e-9,
        "settings in the same group differ by {worst_sound_gap} at some harmonic, so they are not \
         the same sound and the range may not be narrowed on them"
    );
}

/// Test 17: the four settings that sound alike alone do not sound alike as modulators.
///
/// Tests 13, 15 and 16 establish that each distinct timbre appears four times in the control
/// range. Each listens to an operator on its own, where a listener hears the harmonic magnitudes
/// and nothing else. An operator is as often a modulator, and a modulator does not reach the output
/// through its own harmonics: it offsets another operator's phase, so its waveform itself is what
/// arrives. Inverting a modulator, or playing it backwards, changes that waveform.
///
/// So the redundancy holds for a carrier and not for a modulator, and this measures the difference
/// rather than asserting it. The figure printed is the largest change in any harmonic of the
/// modulated output, relative to its strongest harmonic, when the modulator is replaced by a
/// setting that sounds identical alone.
///
/// The consequence: narrowing any control's range would remove settings whose modulated output
/// nothing else in the range produces. A reformulation that only relabels or re-lays the controls
/// loses nothing; one that narrows them loses sounds.
///
/// Both operators start at the beginning of their cycle, because a note here begins at a zero
/// crossing so that it starts without a click. A modulator free to start anywhere in its cycle
/// would be a different question, and the instrument does not offer it.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "at zero depth the four settings must give the same samples, to the bit"
)]
fn the_redundant_settings_do_not_sound_alike_when_modulating() {
    let mut rng = Seeded::new(77_712_345);

    // Two carriers, because of the second. The opening tone is exactly odd about the middle of
    // the cycle, its second half its first half reversed and inverted, which is asserted below.
    // With such a carrier, inverting and reversing a modulator together is an exact symmetry of
    // the modulated output as well, so measuring against the opening tone alone would report a
    // redundancy that belongs to that carrier and not to the instrument. The second carrier is an
    // ordinary setting without that property, and the conclusion rests on it.
    let carriers = carriers();

    let names = ["itself", "turned upside down", "played backwards", "both"];
    let mut worst_alone = 0.0_f64;
    let mut worst_silent = 0.0_f64;
    // One figure per carrier per operation, so that the report says which operation changes what,
    // with which carrier.
    let mut worst_modulating = [[0.0_f64; 4]; 2];

    for _ in 0..12 {
        let controls = rng.controls();
        let family = redundancy::orbit(controls);
        let shapes = family.map(prepare);

        // The same four settings heard alone: the experiment's control, which must show no
        // difference.
        let alone = harmonic_energy(&shapes[0]);
        for other in &shapes[1..] {
            for (there, back) in alone.iter().zip(harmonic_energy(other).iter()) {
                worst_alone = worst_alone.max((there - back).abs());
            }
        }

        for ((_, carrier), worst) in carriers.iter().zip(worst_modulating.iter_mut()) {
            // The second control, on the measurement rather than the settings: at zero depth the
            // modulator contributes nothing, so all four must give the same samples, to the bit.
            // Any difference here would mean the differences below come from the measurement,
            // not the instrument.
            let silent = modulated(carrier, &shapes[0], 1.0, 0.0);
            for other in &shapes[1..] {
                for (there, back) in silent
                    .iter()
                    .zip(modulated(carrier, other, 1.0, 0.0).iter())
                {
                    worst_silent = worst_silent.max((there - back).abs());
                }
            }

            for (ratio, depth) in ARRANGEMENTS {
                let base = harmonics(&modulated(carrier, &shapes[0], ratio, depth));
                let loudest = base.iter().fold(0.0_f64, |a, b| a.max(*b));
                for (which, other) in shapes.iter().enumerate().skip(1) {
                    let theirs = harmonics(&modulated(carrier, other, ratio, depth));
                    for (there, back) in base.iter().zip(theirs.iter()) {
                        worst[which] = worst[which].max((there - back).abs() / loudest);
                    }
                }
            }
        }
    }

    println!("heard alone, the four settings differ by at most {worst_alone:.3e} at any harmonic");
    println!("with the depth at zero they differ by exactly {worst_silent:.3e}");
    for ((carrier_name, _), worst) in carriers.iter().zip(&worst_modulating) {
        for which in 1..4 {
            println!(
                "modulating {carrier_name}, the setting {} differs by up to {:.1}% of the \
                 strongest harmonic",
                names[which],
                worst[which] * 100.0
            );
        }
    }

    assert!(
        worst_alone < 1e-9,
        "the control on this experiment failed: the four settings differ by {worst_alone} even \
         heard on their own, so nothing can be concluded about modulating"
    );
    assert_eq!(
        worst_silent, 0.0,
        "with no modulation at all the four settings gave different samples, so what this test \
         measures is its own apparatus and not the instrument"
    );

    // The finding: against an ordinary carrier each of the three redundant settings produces a
    // different output, so no part of the fourfold redundancy may be removed from the control
    // range.
    for which in 1..4 {
        assert!(
            worst_modulating[1][which] > 0.01,
            "modulating an ordinary tone, the setting {} differs by only {} of the strongest \
             harmonic. If that is genuinely so, that part of the control range may be narrowed \
             after all, and this test — and everything written on the strength of it — must be \
             revisited rather than patched",
            names[which],
            worst_modulating[1][which]
        );
    }

    // Why the opening tone is not the carrier to measure against: it is exactly odd, so inverting
    // and reversing a modulator together is an exact symmetry of its modulated output. That is a
    // property of this carrier. Asserted so that the explanation accompanies the two very
    // different figures above.
    assert!(
        worst_modulating[0][3] < 1e-9,
        "inverting and reversing a modulator together changed what the opening tone produces, by \
         {}. Either the opening tone is no longer odd, or the reasoning that explains these \
         figures is wrong",
        worst_modulating[0][3]
    );
    let opening = prepare(default_controls());
    let mut worst_oddness = 0.0_f64;
    for step in 1..512 {
        let at = f64::from(step) / 512.0;
        let there = opening.evaluate(phase(at));
        let back = opening.evaluate(phase(1.0 - at));
        worst_oddness = worst_oddness.max((there + back).abs());
    }
    println!("the opening tone's departure from being exactly odd: {worst_oddness:.3e}");
    assert!(
        worst_oddness < 1e-9,
        "the opening tone is not odd — it departs by {worst_oddness} — so the explanation above \
         for why it behaves differently from an ordinary carrier does not hold"
    );
}
