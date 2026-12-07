//! Tests for the reverb.

use super::{Network, OPENING_WIDTH, ROOM_AGAINST_INSTRUMENT, Reverb, ReverbSettings};
use crate::render::SampleRate;
use crate::test_support::{
    count_to_f64, larger_or_nan, largest_step, peak_of, root_mean_square as rms, sample_rate, unit,
};

/// The tolerance table for the reverb.
///
/// Each entry carries the date of the measurement it came from, copied from the measurement's
/// printed output.
mod bounds {
    /// The most the reverb may add to the peak of a full-scale 220 Hz sine, as a fraction of full
    /// scale, at the largest wet mix and room size.
    ///
    /// Measured at 0.327 on 2026-08-15, with a full-scale 220 Hz note held for eleven seconds. Set
    /// a little above the measurement so that an ordinary change to the reverb's arithmetic need
    /// not move it. It holds at 220 Hz only; at other pitches see
    /// [`ROOM_ADDS_AT_MOST_AT_ANY_KEY`].
    pub(super) const ROOM_ADDS_AT_MOST: f64 = 0.4;

    /// The most the reverb may add to the peak of a full-scale sine at any key of an 88-key
    /// keyboard, A0 to C8, as a fraction of full scale, at the largest wet mix and room size.
    ///
    /// Measured at 4.943 on 2026-11-30, at key 56 through the independent network; 3.479 (key 25)
    /// through the left and 4.521 (key 34) through the right. A note near a comb filter's
    /// resonance builds far higher than one between them, which the 220 Hz figure above does not
    /// see. Set a little above the measurement. The instrument's output is kept inside full scale
    /// by `CMP.IO`'s output peak limiter, not by this bound.
    pub(super) const ROOM_ADDS_AT_MOST_AT_ANY_KEY: f64 = 5.0;

    /// The largest interaural cross-correlation the two channels' tails may have at full width, fed
    /// the same input: the largest correlation over lags up to 1 ms either way.
    ///
    /// Measured at 0.060, 0.045 and 0.031 for room sizes 0, 0.5 and 1 on a noise burst on
    /// 2026-11-04; at the default width 0.122, 0.104 and 0.058; at zero width 1. A 350 Hz sine
    /// burst gives 0.245, 0.142 and 0.163 at full width, because a small room's early reflections
    /// are close together on a slowly changing waveform; that figure is printed and not bounded.
    pub(super) const SIDES_CORRELATE_AT_MOST: f64 = 0.1;

    /// The largest peak of the two channels' tails, summed and halved, at full width, as a fraction
    /// of the peak of the left network's tail alone.
    ///
    /// Measured at most 0.68 on 2026-11-04 (0.52 to 0.68 across three room sizes and two inputs).
    /// At every width the RMS and peak of the sum are also asserted no greater than one network's
    /// outright; above zero width the RMS measured 2.7 to 6.2 dB lower.
    pub(super) const MONO_PEAK_AGAINST_ONE_ROOM: f64 = 0.85;

    /// The largest step between consecutive samples of the right channel while the width is
    /// switched between 0 and 1 every block, as a multiple of the same with the width held at 0.
    ///
    /// Measured at 1.19 on 2026-11-04 (0.02493 against 0.02088).
    pub(super) const WIDTH_SWEEP_STEP_AGAINST_STILL: f64 = 1.3;
}

fn rate() -> SampleRate {
    sample_rate(44_100.0)
}

/// A steady sine at 0.3 of full scale, standing in for the instrument's output.
fn a_block(samples: usize) -> Vec<f64> {
    (0..samples)
        .map(|index| (count_to_f64(index) * 0.05).sin() * 0.3)
        .collect()
}

/// Whether two runs of samples are the same, bit for bit.
fn same_bits(one: &[f64], other: &[f64]) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(a, b)| a.to_bits() == b.to_bits())
}

/// Off, the reverb leaves both channels unchanged bit for bit, whatever the room size and width.
///
/// The reverb is off by default, so this keeps the default output unchanged.
/// It is asserted because a reverb that altered the last bit of every sample would break the
/// engine's bit-for-bit repeatability, and no listener would hear it. The two channels carry
/// different signals, so that one written over the other is seen.
#[test]
fn nothing_is_changed_while_it_is_off() {
    let mut room = Reverb::new(rate());
    let left = a_block(2_000);
    let right: Vec<f64> = left.iter().rev().copied().collect();
    let (mut l, mut r) = (left.clone(), right.clone());
    for _ in 0..4 {
        room.apply(&mut l, &mut r, &ReverbSettings::OFF, &ReverbSettings::OFF);
    }
    assert!(
        same_bits(&l, &left) && same_bits(&r, &right),
        "a room that is off must not touch either channel"
    );

    // A room size and width changed while the wet mix is zero change nothing either.
    let (mut l, mut r) = (left.clone(), right.clone());
    room.apply(
        &mut l,
        &mut r,
        &ReverbSettings::nearest(0.0, 1.0).with_width(0.0),
        &ReverbSettings::nearest(0.0, 0.0).with_width(1.0),
    );
    assert!(same_bits(&l, &left) && same_bits(&r, &right));
}

/// On, the reverb changes both channels, and the dry signal is kept: the samples before the first
/// reflection can return are unchanged.
#[test]
fn turned_on_it_is_heard_and_the_instrument_is_still_under_it() {
    let mut room = Reverb::new(rate());
    let original = a_block(4_000);
    let (mut left, mut right) = (original.clone(), original.clone());
    let on = ReverbSettings::nearest(1.0, 0.6);
    room.apply(&mut left, &mut right, &on, &on);

    for (side, block) in [("left", &left), ("right", &right)] {
        let moved = block
            .iter()
            .zip(original.iter())
            .map(|(after, before)| (after - before).abs())
            .fold(0.0, f64::max);
        assert!(
            moved > 1e-4,
            "a room at full amount must be heard on the {side}, and moved it {moved}"
        );

        // The reverb is summed with the dry signal, not crossfaded with it, so the first 200
        // samples, before any reflection can return, are unchanged.
        for index in 0..200 {
            assert!(
                (block[index] - original[index]).abs() < 1e-12,
                "sample {index} on the {side} arrives before any reflection could and must be \
                 untouched"
            );
        }
    }
}

/// A reverb switched off while its tail rings starts from silence when switched on again, at every
/// width.
///
/// With the wet mix at zero the delay lines are not run, so their contents would be held
/// indefinitely and heard as a burst when the wet mix is raised. They are flushed instead, which is
/// what a player expects of a control just turned off. The right channel is heard through a
/// different pair of networks at each width, so each width is tried: a network left unflushed is
/// silent at the widths that do not use it.
#[test]
fn a_room_that_is_switched_off_does_not_come_back_ringing() {
    for width in WIDTHS {
        let mut room = Reverb::new(rate());
        let on = ReverbSettings::nearest(1.0, 1.0).with_width(width);
        let (mut l, mut r) = (a_block(4_000), a_block(4_000));
        room.apply(&mut l, &mut r, &on, &on);

        // Off for one block, which flushes the delay lines.
        let (mut l, mut r) = (vec![0.0; 4_000], vec![0.0; 4_000]);
        room.apply(&mut l, &mut r, &ReverbSettings::OFF, &ReverbSettings::OFF);

        // On again with silence in: the output must stay silent for longer than the longest delay
        // line.
        let (mut l, mut r) = (vec![0.0; 2_000], vec![0.0; 2_000]);
        room.apply(&mut l, &mut r, &on, &on);
        let loudest = peak_of(&l).max(peak_of(&r));
        assert!(
            loudest < 1e-12,
            "a room switched off and on again at width {width} must begin quiet, and produced \
             {loudest}"
        );
    }
}

/// The wet mix is ramped across a block rather than stepped at its edge: turned from full to off
/// over one block, neither channel steps by as much as 0.01 between samples, from the last sample
/// of the block before to the last of this one.
///
/// The delay lines are primed first. From silence, the test would measure the reverb's own step
/// response, since the first return of a delay line is a real discontinuity in any delay-line
/// reverb, and report it as a click in the control. Primed with a constant input, the only thing
/// that can step is the ramp. The step into the block is measured too: a wet mix taken at its new
/// value from the block's first sample steps there and nowhere inside the block.
#[test]
fn the_amount_is_eased_across_the_block() {
    let mut room = Reverb::new(rate());
    let on = ReverbSettings::nearest(1.0, 0.5);
    // A constant input, long enough for every delay line to cycle several times.
    let mut before = (Vec::new(), Vec::new());
    for _ in 0..6 {
        let (mut l, mut r) = (vec![0.5; 4_000], vec![0.5; 4_000]);
        room.apply(&mut l, &mut r, &on, &on);
        before = (l, r);
    }
    let (mut l, mut r) = (vec![0.5; 3_000], vec![0.5; 3_000]);
    room.apply(&mut l, &mut r, &on, &ReverbSettings::OFF);
    let from_the_block_before = |before: &[f64], block: &[f64]| {
        let joined: Vec<f64> = before[before.len() - 1..]
            .iter()
            .chain(block)
            .copied()
            .collect();
        largest_step(&joined)
    };
    let biggest_step = larger_or_nan(
        from_the_block_before(&before.0, &l),
        from_the_block_before(&before.1, &r),
    );
    assert!(
        biggest_step < 0.01,
        "turning the room fully off across one block stepped by {biggest_step}, which is a click"
    );
}

/// The three kinds of network the reverb is built from, in the order
/// [`loudest_through_each_network`] gives them.
const NETWORKS: [&str; 3] = ["left", "right", "independent"];

/// The loudest sample through each kind of network while a full-scale sine at `hz` is held for
/// eleven seconds, so that the comb filters settle, at the largest wet mix and room size.
///
/// Each is read where it is the whole of a channel's tail: the left network on the left channel;
/// on the right channel, the slightly longer network at the default width and the independent
/// network at full width. A constant input would accumulate further and is excluded: every
/// operator oscillates, so the engine does not produce a sustained DC offset.
fn loudest_through_each_network(hz: f64) -> [f64; 3] {
    let held = |width: f64| {
        let most = ReverbSettings::nearest(1.0, 1.0).with_width(width);
        let mut room = Reverb::new(rate());
        let (mut loudest_left, mut loudest_right) = (0.0_f64, 0.0_f64);
        let mut phase = 0.0_f64;
        for _ in 0..60 {
            let mut left: Vec<f64> = (0..8_000)
                .map(|_| {
                    phase += std::f64::consts::TAU * hz / 44_100.0;
                    phase.sin()
                })
                .collect();
            let mut right = left.clone();
            room.apply(&mut left, &mut right, &most, &most);
            loudest_left = loudest_left.max(peak_of(&left));
            loudest_right = loudest_right.max(peak_of(&right));
        }
        (loudest_left, loudest_right)
    };
    let (left, longer) = held(OPENING_WIDTH.get());
    let (_, independent) = held(1.0);
    [left, longer, independent]
}

/// At the largest wet mix and room size, each of the three kinds of network adds no more than the
/// measured bound to the peak of a held full-scale 220 Hz sine.
///
/// A comb filter with a feedback gain of 0.98 fed a sustained input accumulates to many times that
/// input rather than only getting louder, so the bound is a measured figure, not a reasoned one.
#[test]
fn the_room_adds_no_more_than_its_stated_share() {
    for (name, loudest) in NETWORKS
        .into_iter()
        .zip(loudest_through_each_network(220.0))
    {
        println!(
            "the {name} network adds at most {:.3} to a held note at the edge",
            loudest - 1.0
        );
        assert!(
            loudest <= 1.0 + bounds::ROOM_ADDS_AT_MOST,
            "a full-scale input through the {name} network came out at {loudest}"
        );
    }
}

/// What the reverb adds at every key of an 88-key keyboard, A0 to C8, rather than at 220 Hz alone.
///
/// Each comb filter resonates in narrow bands at multiples of the reciprocal of its delay, about
/// 27 to 40 Hz apart, so a held note that lands near one of them builds far higher than one that
/// lands between them; which notes do depends on the delays, not on how high the note is. The
/// four allpass stages add to it: they are Freeverb's, which are not true allpass filters and
/// raise some frequencies. The note is a full-scale sine held for eleven seconds, as above, at
/// each equal-tempered key from A440, through each of the three kinds of network. Each key is
/// measured on a thread of its own.
#[test]
fn the_room_adds_no_more_than_its_stated_share_at_any_key() {
    let hz_of = |key: u8| 440.0 * 2.0_f64.powf((f64::from(key) - 69.0) / 12.0);
    let keys = 21_u8..=108;
    let measured: Vec<[f64; 3]> = std::thread::scope(|scope| {
        let running: Vec<_> = keys
            .clone()
            .map(|key| scope.spawn(move || loudest_through_each_network(hz_of(key))))
            .collect();
        running
            .into_iter()
            .map(|measuring| measuring.join().expect("measuring one key does not panic"))
            .collect()
    });
    let mut worst_of = [(0.0_f64, 0_u8); 3];
    for (key, loudest) in keys.zip(measured) {
        let hz = hz_of(key);
        for ((name, worst_here), loudest) in NETWORKS.into_iter().zip(&mut worst_of).zip(loudest) {
            let added = loudest - 1.0;
            println!("{name} network, key {key} ({hz:.2} Hz): adds {added:.3}");
            if added > worst_here.0 {
                *worst_here = (added, key);
            }
        }
    }
    let mut worst = 0.0_f64;
    for (name, (added, key)) in NETWORKS.into_iter().zip(worst_of) {
        println!("{name} network: adds at most {added:.3}, at key {key}");
        worst = worst.max(added);
    }
    assert!(
        worst <= bounds::ROOM_ADDS_AT_MOST_AT_ANY_KEY,
        "a held full-scale note gained up to {worst:.3} at some key, over the bound of {}",
        bounds::ROOM_ADDS_AT_MOST_AT_ANY_KEY
    );
}

/// Built for twice the sample rate, every comb delay line is twice as long in samples, so the
/// delay times are the same.
#[test]
fn the_room_is_the_same_size_whatever_the_device_runs_at() {
    let slow = Network::new(sample_rate(44_100.0));
    let fast = Network::new(sample_rate(88_200.0));
    for (a, b) in slow.combs.iter().zip(fast.combs.iter()) {
        let ratio = count_to_f64(b.line.len()) / count_to_f64(a.line.len());
        assert!(
            (ratio - 2.0).abs() < 0.01,
            "a device at twice the rate needs twice the delay, and got {ratio}"
        );
    }
}

/// A non-finite wet mix becomes 0, bypass, and a non-finite room size 0.5; out-of-range values are
/// clamped to 0 to 1; off and the default are bypass.
#[test]
fn a_setting_that_is_not_a_number_becomes_off() {
    assert!(ReverbSettings::nearest(f64::NAN, f64::NAN).changes_nothing());
    assert_eq!(ReverbSettings::nearest(f64::NAN, f64::NAN).size, unit(0.5));
    assert_eq!(ReverbSettings::nearest(4.0, 4.0).amount, unit(1.0));
    assert_eq!(ReverbSettings::nearest(-4.0, -4.0).amount, unit(0.0));
    assert!(ReverbSettings::OFF.changes_nothing());
    assert!(ReverbSettings::default().changes_nothing());
}

/// A 10 ms noise burst from a fixed seed, the same every run, for measuring a reverb's impulse
/// response.
fn a_click() -> Vec<f64> {
    let mut state = 0x2545_f491_u64;
    (0..441)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            #[expect(
                clippy::cast_precision_loss,
                reason = "the state's top 53 bits over 2^53, both exact in f64"
            )]
            let uniform = (state >> 11) as f64 / (1u64 << 53) as f64;
            (uniform - 0.5) * 0.6
        })
        .collect()
}

/// A 50 ms sine burst.
fn a_burst_of_tone() -> Vec<f64> {
    a_block(2_205)
}

fn correlation(left: &[f64], right: &[f64]) -> f64 {
    let products: f64 = left.iter().zip(right).map(|(l, r)| l * r).sum();
    products / (rms(left) * rms(right) * count_to_f64(left.len()))
}

/// The interaural cross-correlation: the largest absolute normalised correlation of the two
/// channels over lags up to 1 ms either way. It is the standard measure of a reverb's spatial
/// width: two channels carrying one tail a few samples apart are heard as one source off-centre,
/// not as a wide space, and this measure detects that where a plain correlation does not.
fn interaural(left: &[f64], right: &[f64]) -> f64 {
    let reach = 44_isize;
    let size =
        (left.iter().map(|v| v * v).sum::<f64>() * right.iter().map(|v| v * v).sum::<f64>()).sqrt();
    (-reach..=reach)
        .map(|lag| {
            // A positive lag pairs each left sample with a later right one.
            let shift = lag.unsigned_abs();
            let (early, late) = if lag >= 0 {
                (left, &right[shift..])
            } else {
                (&left[shift..], right)
            };
            let sum = early.iter().zip(late).fold(0.0, |sum, (l, r)| sum + l * r);
            (sum / size).abs()
        })
        .fold(0.0_f64, f64::max)
}

/// A burst followed by three seconds of silence.
fn and_then_silence(burst: &[f64]) -> Vec<f64> {
    let mut dry: Vec<f64> = burst.to_vec();
    dry.extend(std::iter::repeat_n(0.0, 3 * 44_100));
    dry
}

/// The two wet tails of the stereo reverb, each channel fed its own burst and then three seconds of
/// silence: each channel's output minus its own dry input.
fn stereo_tails(
    setting: ReverbSettings,
    left_burst: &[f64],
    right_burst: &[f64],
) -> (Vec<f64>, Vec<f64>) {
    let (dry_left, dry_right) = (and_then_silence(left_burst), and_then_silence(right_burst));
    let (mut left, mut right) = (dry_left.clone(), dry_right.clone());
    let mut room = Reverb::new(rate());
    for (l, r) in left.chunks_mut(512).zip(right.chunks_mut(512)) {
        room.apply(l, r, &setting, &setting);
    }
    for (wet, dry) in [(&mut left, &dry_left), (&mut right, &dry_right)] {
        for (sample, was) in wet.iter_mut().zip(dry) {
            *sample -= was;
        }
    }
    (left, right)
}

/// The mono reverb's tail, worked out apart from `Reverb`: one network with the standard delays fed
/// the burst and then three seconds of silence, its wet signal added to the dry at the wet mix, less
/// the dry.
fn mono_tail(setting: ReverbSettings, burst: &[f64]) -> Vec<f64> {
    let mut one = Network::new(rate());
    let (feedback, amount) = (setting.comb_feedback(), setting.amount.get());
    and_then_silence(burst)
        .into_iter()
        .map(|dry| (dry + one.wet_of(dry, feedback) * amount * ROOM_AGAINST_INSTRUMENT) - dry)
        .collect()
}

const WIDTHS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// At zero width the two channels' tails are identical, and equal bit for bit to one network with
/// the standard delays, its wet signal added to the dry at the wet mix: the left network is the
/// mono reverb.
#[test]
fn at_no_width_the_two_sides_are_the_one_room() {
    let setting = ReverbSettings::nearest(0.8, 0.6).with_width(0.0);
    let burst = a_burst_of_tone();
    let (left, right) = stereo_tails(setting, &burst, &burst);
    assert!(
        same_bits(&left, &right),
        "at no width the two sides must be identical"
    );
    assert!(
        same_bits(&left, &mono_tail(setting, &burst)),
        "and the mono room it always was"
    );
}

/// Each channel is reverberated from its own input only. At every width, a burst into one side
/// with silence into the other leaves the silent side exactly silent; the left side's tail is the
/// mono reverb's, bit for bit, and the right side's is heard, and at zero width is the mono
/// reverb's too.
///
/// Every other test feeds both channels the same signal, and so cannot tell which input a channel
/// was reverberated from. `CMP.ENGINE.REVERB` says which: the left channel goes through the left
/// network and the right channel through the other three.
#[test]
fn each_side_hears_only_its_own_channel() {
    let burst = a_burst_of_tone();
    let silence = vec![0.0; burst.len()];
    for width in WIDTHS {
        let setting = ReverbSettings::nearest(0.8, 0.6).with_width(width);
        let mono = mono_tail(setting, &burst);

        let (left, right) = stereo_tails(setting, &burst, &silence);
        assert!(
            right.iter().all(|&sample| sample == 0.0),
            "at width {width} the right side must stay silent with nothing in it"
        );
        assert!(
            same_bits(&left, &mono),
            "at width {width} the left side's tail must be the mono reverb's"
        );

        let (left, right) = stereo_tails(setting, &silence, &burst);
        assert!(
            left.iter().all(|&sample| sample == 0.0),
            "at width {width} the left side must stay silent with nothing in it"
        );
        assert!(
            peak_of(&right) > 1e-3,
            "at width {width} the right side's tail must be heard"
        );
        if width == 0.0 {
            assert!(
                same_bits(&right, &mono),
                "at no width the right side's tail must be the mono reverb's"
            );
        }
    }
}

/// Fed the same input, the two channels' tails decorrelate as the width rises: their interaural
/// cross-correlation falls with each step of width and at full width is within the bound, at room
/// sizes 0, 0.5 and 1. It is measured on a noise burst, the usual input for comparing a reverb's
/// two channels; the plain correlation, and both measures for a sine burst, are printed beside it.
#[test]
fn the_two_sides_of_the_room_differ() {
    for size in [0.0, 0.5, 1.0] {
        let mut was = f64::INFINITY;
        for width in WIDTHS {
            let setting = ReverbSettings::nearest(1.0, size).with_width(width);
            let (click, tone) = (a_click(), a_burst_of_tone());
            let (left, right) = stereo_tails(setting, &click, &click);
            let measured = interaural(&left, &right);
            let (tone_left, tone_right) = stereo_tails(setting, &tone, &tone);
            println!(
                "room size {size}, width {width}: click {measured:.3} interaural, {:.3} plain; \
                 tone {:.3} interaural, {:.3} plain",
                correlation(&left, &right),
                interaural(&tone_left, &tone_right),
                correlation(&tone_left, &tone_right)
            );
            assert!(
                measured < was,
                "the correlation must fall as the width grows"
            );
            was = measured;
        }
        assert!(
            was.abs() <= bounds::SIDES_CORRELATE_AT_MOST,
            "at room size {size} and the full width the two sides correlate at {was:.3}"
        );
    }
}

/// The width is ramped, so changing it while the reverb rings produces no click. The width is
/// switched between 0 and 1 every 64-sample block while a sine plays through the reverb, and the
/// right channel's largest step is bounded against the same with the width held at 0.
#[test]
fn moving_the_width_makes_no_click() {
    let dry = a_block(64 * 200);
    let steady = |thrown: bool| {
        let mut room = Reverb::new(rate());
        let mut right_all = Vec::new();
        let mut was = ReverbSettings::nearest(1.0, 0.7).with_width(0.0);
        for (number, part) in dry.chunks(64).enumerate() {
            let now = if thrown && number % 2 == 0 {
                was.with_width(1.0)
            } else {
                was.with_width(0.0)
            };
            let mut l = part.to_vec();
            let mut r = part.to_vec();
            room.apply(&mut l, &mut r, &was, &now);
            right_all.extend(r);
            was = now;
        }
        largest_step(&right_all[64 * 100..])
    };
    let (still, thrown) = (steady(false), steady(true));
    println!("largest step {thrown:.5} with the width thrown, {still:.5} with it still");
    assert!(thrown <= still * bounds::WIDTH_SWEEP_STEP_AGAINST_STILL);
}

/// Summed to mono, the stereo reverb is never louder than the mono reverb: at each width tested,
/// `(L + R) / 2` of the two tails has no greater RMS and no higher peak than the mono network's
/// tail, which is what both channels carry at zero width. At full width the peak is held to the
/// table's tighter bound.
///
/// The mono reverb's tail is worked out apart from `Reverb`, by [`mono_tail`], and the left
/// channel's tail must equal it bit for bit at every width: the left channel is the mono reverb
/// however wide the room.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "picks out the full width, which `WIDTHS` holds exactly"
)]
fn the_two_sides_together_are_no_louder_than_one() {
    for (size, burst, width) in [0.0, 0.5, 1.0].into_iter().flat_map(|size| {
        WIDTHS
            .into_iter()
            .flat_map(move |width| [(size, a_click(), width), (size, a_burst_of_tone(), width)])
    }) {
        let setting = ReverbSettings::nearest(1.0, size).with_width(width);
        let (left, right) = stereo_tails(setting, &burst, &burst);
        let one_room = mono_tail(setting, &burst);
        assert!(
            same_bits(&left, &one_room),
            "the left channel must be the mono reverb at width {width}"
        );
        let mono: Vec<f64> = left
            .iter()
            .zip(&right)
            .map(|(l, r)| (l + r) / 2.0)
            .collect();
        let (one, both) = (rms(&one_room), rms(&mono));
        let (peak_one, peak_both) = (peak_of(&one_room), peak_of(&mono));
        println!(
            "room size {size}, width {width}: one room's tail {one:.6} RMS, the two summed \
             {both:.6} RMS ({:+.2} dB); peaks {peak_one:.5} and {peak_both:.5}",
            20.0 * (both / one).log10()
        );
        assert!(
            both <= one,
            "the mono sum of the two sides is louder than one room"
        );
        assert!(peak_both <= peak_one, "the mono sum peaks above one room");
        if width == 1.0 {
            assert!(peak_both <= peak_one * bounds::MONO_PEAK_AGAINST_ONE_ROOM);
        }
    }
}

/// The left network has the standard comb lengths, so the left channel is the mono reverb; every
/// comb of the right network is longer.
#[test]
fn the_left_room_is_the_room_it_always_was() {
    let left = Network::new(rate());
    let lengths: Vec<usize> = left.combs.iter().map(|comb| comb.line.len()).collect();
    assert_eq!(
        lengths,
        vec![1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617]
    );
    let right = Network::right(rate());
    for (l, r) in left.combs.iter().zip(&right.combs) {
        assert!(r.line.len() > l.line.len());
    }
}
