//! Note cutoff: a released note ended early at a threshold below its own peak, or below
//! everything else sounding, without a step, never while it is held, and not by an LFO's dip.

use phaisor_engine::lfo::PitchSensitivity;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform};
use phaisor_engine::op::{Envelope, Rate, RateScaling};
use phaisor_engine::render::Level;
use phaisor_engine::wave::Unit;

use super::{
    BLOCK, blocks_in, falling_to, larger_or_nan, largest_step, note_off, note_on, ordinary_tone,
    peak, play, player_for, seconds_of, tolerances,
};
use crate::notes::Message;
use crate::play::Player;
use crate::sound::{Cutoff, ReleaseCurve, Sound};
use crate::test_support::key;

/// A patch whose carrier releases slowly after the note-off, and whose release reaches silence.
///
/// A slow release on purpose, because note cutoff gains nothing on a note that ends before it
/// could act, and a library of DX7 patches is full of slow releases.
fn slowly_falling() -> Sound {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.operators[0].level = Level::DX7_FULL;
    sound.operators[0].envelope = falling_to(0.0, 50);
    sound
}

/// The same, except that its release stops well short of silence, so the note never ends of its
/// own accord.
///
/// The case note cutoff's first trigger exists for: 35 of the 1,312 patches in the collection of
/// 41 DX7 banks behave this way and are otherwise held until their voice is stolen. Their sustained
/// level sits more than 40 dB below their own peak, which is why a threshold reaches it.
fn never_falling_silent() -> Sound {
    let mut sound = slowly_falling();
    sound.operators[0].envelope = falling_to(0.002, 50);
    sound
}

/// Plays one note, with its note-off after `held_blocks`, and returns every sample rendered.
fn one_note(player: &mut Player, note: u8, held_blocks: usize, blocks: usize) -> Vec<f64> {
    play(player, blocks, |player, at| {
        if at == 0 {
            player.apply(note_on(note, 100), at);
        } else if at == (held_blocks * BLOCK) as u64 {
            player.apply(note_off(note), at);
        }
    })
}

/// The index of the last nonzero sample, or `None` where every sample is exactly zero.
fn last_sounding(samples: &[f64]) -> Option<usize> {
    samples.iter().rposition(|sample| *sample != 0.0)
}

/// The first block whose peak is at or below `share` of the peak of the whole.
fn first_block_below(samples: &[f64], share: f64) -> Option<usize> {
    let bar = peak(samples) * share;
    samples.chunks(BLOCK).position(|block| peak(block) <= bar)
}

/// Turning note cutoff on changes no sample until it fires: up to the end of the block in which
/// the note first falls below the threshold, every sample is identical with note cutoff on and
/// off; and the cutoff does fire, ending the note sooner.
///
/// The most important guarantee of note cutoff: a note differs only at its cutoff, and everything
/// before is bit for bit the same. It is asserted rather than assumed because the bookkeeping the
/// setting needs, a running peak of every note every block, sits in the middle of the signal path.
///
/// The decision is made from the block just rendered, so the ramp can begin no earlier than the
/// block after the one in which the note first falls below the threshold. Every sample up to the
/// end of that block must be identical.
#[test]
fn turning_note_cutoff_on_changes_no_sample_before_it_fires() {
    let sound = slowly_falling();
    let blocks = blocks_in(2.0);
    let held = blocks_in(0.05);

    let mut off = player_for(&sound);
    let plain = one_note(&mut off, 60, held, blocks);

    let mut shortening = sound;
    shortening.cutoff = Cutoff {
        on: true,
        threshold: 60.0,
        ..Cutoff::OFF
    };
    let mut on = player_for(&shortening);
    let shortened = one_note(&mut on, 60, held, blocks);

    // Found on the samples as they entered the output peak limiter, which is where the cutoff
    // decides, and compared on the output up to where the first changed sample can leave the
    // limiter's delay line.
    let delay = off.limiter.delay_in_samples();
    let crossed =
        first_block_below(&plain[delay..], 0.001).expect("the note falls 60 dB below its peak");
    let same_until = (crossed + 1) * BLOCK + delay;
    for index in 0..same_until {
        #[expect(clippy::float_cmp, reason = "bit for bit the same is the claim")]
        let same = plain[index] == shortened[index];
        assert!(
            same,
            "sample {index} of {same_until} differs before the cutoff could have begun: \
             {} against {}",
            plain[index], shortened[index]
        );
    }

    // And it did fire, or the comparison above would be vacuous.
    let plain_until = last_sounding(&plain).expect("the plain note sounds");
    let short_until = last_sounding(&shortened).expect("the shortened note sounds");
    assert!(
        short_until < plain_until,
        "the shortened note was produced for {short_until} samples and the plain one for \
         {plain_until}: the cutoff never fired"
    );
    println!(
        "identical for the first {same_until} samples; produced for {short_until} against \
         {plain_until}, a saving of {:.3} s",
        seconds_of(plain_until - short_until)
    );
}

/// A lower threshold ends the note sooner, and every threshold ends it sooner than note cutoff off:
/// at 40, 50, 60 and 72 dB, each later than the one before and all earlier than with it off.
///
/// The savings are functions of the threshold, a median of 0.63 s a note at 40 dB against 0.05 s at
/// 72 dB across the collection's 1,312 patches, so a threshold that did not move the cutoff would
/// make the control meaningless.
#[test]
fn a_lower_threshold_ends_a_note_sooner() {
    let sound = slowly_falling();
    let blocks = blocks_in(2.0);
    let held = blocks_in(0.05);

    let mut off = player_for(&sound);
    let plain = last_sounding(&one_note(&mut off, 60, held, blocks)).expect("the note sounds");

    let mut sooner = usize::MAX;
    for threshold in [40.0, 50.0, 60.0, 72.0] {
        let mut shortening = sound;
        shortening.cutoff = Cutoff {
            on: true,
            threshold,
            ..Cutoff::OFF
        };
        let mut player = player_for(&shortening);
        let until =
            last_sounding(&one_note(&mut player, 60, held, blocks)).expect("the note sounds");
        assert!(
            until < plain,
            "at {threshold} dB the note was produced for {until} samples, no fewer than the \
             {plain} it takes with note cutoff off"
        );
        assert!(
            until >= sooner || sooner == usize::MAX,
            "a threshold of {threshold} dB ended the note sooner than a lower one did"
        );
        sooner = until;
        println!(
            "-{threshold:.0} dB: produced for {:.3} s against {:.3} s",
            seconds_of(until),
            seconds_of(plain)
        );
    }
}

/// A note ended by note cutoff ends without a step: across thresholds from 10 to 90 dB, ramps of
/// 2, 10 and 50 ms and every release curve, the step the cutoff adds stays within the click bound.
///
/// `CMP.IO`'s constraint on note endings applied to note cutoff: a note stopped at a threshold is
/// not at zero, so stopping it outright would be exactly the click the constraint forbids. Both
/// ends of both ranges are tried, because a 2 ms ramp at the 10 dB threshold is the steepest this
/// control can ask for, and where a step would appear first.
///
/// The bottom of the sweep is 10 dB, where a note is ended at a third of its own peak. The range
/// reaches that so that its end is plainly audible; what should be heard there is the note ending
/// early, never the ending itself.
#[test]
fn note_cutoff_adds_no_step_at_any_threshold_or_curve() {
    let sound = slowly_falling();
    let blocks = blocks_in(2.0);
    let held = blocks_in(0.05);
    let mut worst_seen = 0.0_f64;
    let mut worst_case = String::new();

    // The same note with note cutoff off, to measure each cutoff's own step against.
    let mut plain_player = player_for(&sound);
    let plain = one_note(&mut plain_player, 60, held, blocks);

    for shape in ReleaseCurve::ALL {
        for threshold in [10.0, 20.0, 30.0, 45.0, 60.0, 75.0, 90.0] {
            for length in [2.0, 10.0, 50.0] {
                let mut shortening = sound;
                shortening.cutoff = Cutoff {
                    on: true,
                    threshold,
                    release: length,
                    curve: shape,
                    ..Cutoff::OFF
                };
                let mut player = player_for(&shortening);
                let samples = one_note(&mut player, 60, held, blocks);
                let Some(until) = last_sounding(&samples) else {
                    continue;
                };
                // What the cutoff added, and only that: the step over the ramp less the step the
                // uncut note has over exactly the same samples.
                //
                // Simpler forms read the note rather than the cutoff. Subtracting the motion of a
                // loud block reads zero whatever happens, because 60 dB down the note's own motion
                // is a thousandth of what it was. Subtracting nothing works down to about 30 dB and
                // then fails: at 10 dB the note stands at a third of its peak and its own waveform
                // moves by 0.021 a sample, which fails this test while the cutoff adds a thirtieth
                // of that.
                #[expect(
                    clippy::float_cmp,
                    reason = "the cutoff begins at the first sample it changes at all"
                )]
                let begins = plain
                    .iter()
                    .zip(samples.iter())
                    .position(|(was, is)| was != is)
                    .unwrap_or(until);
                let from = begins.saturating_sub(8);
                let region = from..(until + 2).min(samples.len());
                let mine = largest_step(&samples[region.clone()]);
                let theirs = largest_step(&plain[region]);
                let excess = larger_or_nan(mine - theirs, 0.0) / peak(&samples);
                // What stopping dead instead would have cost, so that a passing figure can be read
                // against the fault it guards against rather than against nothing.
                let stopped_dead = plain[begins].abs() / peak(&samples);
                if excess > worst_seen {
                    worst_seen = excess;
                    worst_case = format!(
                        "{} at -{threshold:.0} dB over {length:.0} ms, where stopping dead would \
                         have stepped by {stopped_dead:.5}",
                        shape.name()
                    );
                }
                assert!(
                    excess <= tolerances::click_bound(),
                    "{} at -{threshold:.0} dB over {length:.0} ms: the cutoff stepped by \
                     {excess:.5} of the note's level, over the click bound of {}",
                    shape.name(),
                    tolerances::click_bound()
                );
            }
        }
    }
    println!(
        "the worst cutoff step across every curve, threshold and length: {worst_seen:.6} of the \
         note's level, on {worst_case}, against a bound of {:.5}",
        tolerances::click_bound()
    );
}

/// A patch whose carrier never falls silent is given an ending by note cutoff, and by nothing
/// else: with note cutoff off the note sounds to the end of a four-second run, and at 40 dB it
/// ends before the last block.
///
/// Nineteen of the collection's 1,312 patches set their fourth envelope level above zero, and 35
/// never fall silent once every carrier is counted. Without note cutoff such a note is held until
/// its voice is stolen, which is the DX7's own behaviour and is right, but it is also where note
/// cutoff gains most, at every threshold measured.
#[test]
fn a_patch_whose_carriers_never_fall_silent_is_cut_off() {
    let sound = never_falling_silent();
    let blocks = blocks_in(4.0);
    let held = blocks_in(0.05);

    let mut off = player_for(&sound);
    let plain = one_note(&mut off, 60, held, blocks);
    let plain_until = last_sounding(&plain).expect("the note sounds");
    assert!(
        plain_until >= plain.len() - BLOCK,
        "this sound is supposed never to fall silent, and it stopped after {plain_until} of \
         {} samples",
        plain.len()
    );

    let sustained = peak(&plain[plain.len() - BLOCK..]) / peak(&plain);
    println!(
        "its sustained level sits {:.1} dB below its own peak",
        -20.0 * sustained.log10()
    );

    let mut shortening = sound;
    shortening.cutoff = Cutoff {
        on: true,
        threshold: 40.0,
        ..Cutoff::OFF
    };
    let mut on = player_for(&shortening);
    let shortened = one_note(&mut on, 60, held, blocks);
    let short_until = last_sounding(&shortened).expect("the note sounds");
    assert!(
        short_until < plain.len() - BLOCK,
        "with the cutoff on at 40 dB the note was still being produced after {short_until} of \
         {} samples",
        plain.len()
    );
    println!(
        "with note cutoff off it never ends; at -40 dB it ends after {:.3} s",
        seconds_of(short_until)
    );
}

/// Masking is a second trigger and never a replacement: alone it never ends a note that is the
/// only thing sounding, it does nothing without the first trigger, and adding it to the first never
/// lengthens a note.
///
/// As a replacement it would lose the case above, by arithmetic: a sustained note is never far
/// enough below a total it dominates. Of the 35 patches that never fall silent, the two rules
/// together end only 23 to 28 where the first alone ends all 35. The note ends at whichever
/// threshold is reached first.
#[test]
fn masking_is_a_second_trigger_and_never_a_replacement() {
    let sound = never_falling_silent();
    let blocks = blocks_in(4.0);
    let held = blocks_in(0.05);

    // 40 dB and not 60, and the difference is the test. This patch's sustained level sits 54 dB
    // below its own peak, so a threshold of 60 dB fires under neither rule and the test would pass
    // however masking were built. At 40 dB the two rules disagree: against the note's own peak it
    // fires, and against a total that is this note it cannot.
    //
    // The first trigger is on as well, at a threshold this patch never reaches, because masking
    // does not run without it, by design. What is tested is whether masking
    // judges against the total or against the note's own peak.
    let mut masking_only = sound;
    masking_only.cutoff = Cutoff {
        on: true,
        threshold: 90.0,
        mask: true,
        masking_threshold: 40.0,
        ..Cutoff::OFF
    };
    let mut player = player_for(&masking_only);
    let masked = one_note(&mut player, 60, held, blocks);
    let masked_until = last_sounding(&masked).expect("the note sounds");
    assert!(
        masked_until >= masked.len() - BLOCK,
        "judged against everything sounding, a note that is the only thing sounding was ended \
         after {masked_until} of {} samples — it cannot be far below a total it is",
        masked.len()
    );

    // And masking on its own changes nothing: it is not offered without the
    // first trigger, and the instrument agrees with the screen rather than allowing a state the
    // screen forbids.
    let mut second_half_alone = sound;
    second_half_alone.cutoff = Cutoff {
        mask: true,
        masking_threshold: 20.0,
        ..Cutoff::OFF
    };
    assert!(
        second_half_alone.cutoff.changes_nothing(),
        "the second half alone must on nothing at all"
    );

    let mut first_only = sound;
    first_only.cutoff = Cutoff {
        on: true,
        threshold: 40.0,
        ..Cutoff::OFF
    };
    let mut player = player_for(&first_only);
    let first = last_sounding(&one_note(&mut player, 60, held, blocks)).expect("the note sounds");

    let mut both = sound;
    both.cutoff = Cutoff {
        on: true,
        threshold: 40.0,
        mask: true,
        masking_threshold: 40.0,
        ..Cutoff::OFF
    };
    let mut player = player_for(&both);
    let together =
        last_sounding(&one_note(&mut player, 60, held, blocks)).expect("the note sounds");

    assert!(
        together <= first,
        "with both halves on the note was produced for {together} samples, longer than the \
         {first} the first half alone gives"
    );
    println!(
        "against its own peak it ends after {:.3} s; against everything sounding alone it never \
         ends; with both it ends after {:.3} s",
        seconds_of(first),
        seconds_of(together)
    );
}

/// A patch that decays a long way while the key is down, and then releases to silence.
///
/// The ordinary shape of a percussive patch, a piano or a plucked string, and the case the test
/// below exists for: the note falls far below its own peak while the key is held. Levels 1 and 2
/// are full, level 3 is the sustain level, and level 4 is where it goes after the note-off.
fn decaying_while_held() -> Sound {
    let full = Unit::new(1.0).expect("full strength is a fraction");
    let mut sound = slowly_falling();
    sound.operators[0].envelope = Envelope {
        levels: [
            full,
            full,
            Unit::new(0.002).expect("a level is a fraction"),
            Unit::new(0.0).expect("a level is a fraction"),
        ],
        rates: [
            Rate::new(99).expect("99 is a setting"),
            Rate::new(99).expect("99 is a setting"),
            Rate::new(55).expect("a speed under 100 is a setting"),
            Rate::new(50).expect("a speed under 100 is a setting"),
        ],
        scaling: RateScaling::NONE,
    };
    sound
}

/// A note the player is still holding is never cut off, however quiet it has become: held by the
/// key or by the sustain pedal, a note that decays more than 40 dB is bit for bit the same with
/// note cutoff and masking on as with them off.
///
/// A key that is down, or a note the sustain pedal holds, is the player asking for that note, and
/// this component does not overrule it: a held note that had been cut off could not come back when
/// whatever was masking it stopped.
///
/// Note cutoff therefore acts only on the release, never on the attack, decay or sustain. The patch
/// here decays to a fiftieth of a per cent of its peak while the key is down, far past every
/// threshold the control offers, and not one bit of it changes.
#[test]
fn a_note_still_held_is_never_shortened() {
    let sound = decaying_while_held();
    let blocks = blocks_in(4.0);

    let held_throughout = |cutoff: Cutoff| {
        let mut sound = sound;
        sound.cutoff = cutoff;
        let mut player = player_for(&sound);
        play(&mut player, blocks, |player, at| {
            if at == 0 {
                player.apply(note_on(60, 100), at);
            }
        })
    };

    let plain = held_throughout(Cutoff::OFF);
    let shortening = held_throughout(Cutoff {
        on: true,
        threshold: 40.0,
        mask: true,
        masking_threshold: 40.0,
        ..Cutoff::OFF
    });

    // The note does fall past the threshold while the key is down, or the assertion below would
    // pass on a note that never gave the cutoff anything to fire on.
    let top = peak(&plain);
    let settled = peak(&plain[plain.len() - BLOCK..]);
    let fell_by = -20.0 * (settled / top).log10();
    assert!(
        fell_by > 40.0,
        "this sound is supposed to fall past the threshold while the key is held, and it fell by \
         only {fell_by:.1} dB — so the assertion below proves nothing"
    );

    assert!(
        plain == shortening,
        "a key that never came up produced a different sound with the cutoff on"
    );
    assert!(
        last_sounding(&shortening).is_some_and(|until| until >= blocks * BLOCK - BLOCK),
        "a note whose key is still down stopped being produced"
    );
    println!(
        "held throughout, this sound falls {fell_by:.1} dB below its own loudest and the cutoff \
         changes not one bit of it"
    );

    // And the same for a note the sustain pedal holds, which reaches the note keeper by a
    // different route: the note-off does arrive, and the pedal defers the release. A note held that
    // way is held rather than in its release, so the same rule covers it, and that is asserted
    // rather than reasoned.
    let on_the_pedal = |cutoff: Cutoff| {
        let mut sound = sound;
        sound.cutoff = cutoff;
        let mut player = player_for(&sound);
        play(&mut player, blocks, |player, at| {
            if at == 0 {
                player.apply(Message::Sustain { down: true }, at);
                player.apply(note_on(60, 100), at);
            } else if at == BLOCK as u64 {
                player.apply(note_off(60), at);
            }
        })
    };
    let pedalled = on_the_pedal(Cutoff::OFF);
    let pedalled_with_cutoff = on_the_pedal(Cutoff {
        on: true,
        threshold: 40.0,
        mask: true,
        masking_threshold: 40.0,
        ..Cutoff::OFF
    });
    assert!(
        pedalled == pedalled_with_cutoff,
        "a note the pedal was holding produced a different sound with the cutoff on"
    );
    assert!(
        last_sounding(&pedalled_with_cutoff).is_some_and(|until| until >= blocks * BLOCK - BLOCK),
        "a note the pedal was holding stopped being produced"
    );
}

/// A note far below everything else sounding is ended by masking: a released note buried under a
/// note at velocity 127 stops being rendered sooner with masking added to the first trigger than
/// with the first trigger alone.
///
/// `masking_is_a_second_trigger_and_never_a_replacement` shows that masking cannot end a note that
/// is the only thing sounding. This is the other side, without which masking could be entirely
/// inert unnoticed. It is the case masking exists for: notes that differ in level, worth about
/// 20 ms per dB of difference, 156 ms for a six-note chord and 390 ms for a soft note among loud
/// ones.
#[test]
fn a_note_far_below_everything_else_is_ended_by_the_second_half() {
    let sound = slowly_falling();
    let blocks = blocks_in(2.0);
    let held = blocks_in(0.05);
    // The loud note comes in well after the quiet one has been released and has fallen a long way.
    let loud_at = blocks_in(0.4) + held;

    let alive_for = |cutoff: Cutoff| {
        let mut sound = sound;
        sound.cutoff = cutoff;
        let mut player = player_for(&sound);
        let mut block = vec![0.0; BLOCK];
        let mut last_alive = 0_usize;
        for round in 0..blocks {
            let at = (round * BLOCK) as u64;
            if round == 0 {
                player.apply(note_on(60, 100), at);
            } else if round == held {
                player.apply(note_off(60), at);
            } else if round == loud_at {
                player.apply(note_on(67, 127), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            if player
                .notes()
                .released()
                .any(|fade| fade.note.note == key(60))
            {
                last_alive = round;
            }
        }
        last_alive
    };

    // Three runs rather than two, because masking does not run without the first trigger. So the
    // first trigger is on throughout, at a threshold this note does not reach inside the window,
    // and the comparison is that setting with masking added.
    let plain = alive_for(Cutoff::OFF);
    let alone = alive_for(Cutoff {
        on: true,
        threshold: 90.0,
        ..Cutoff::OFF
    });
    let masked = alive_for(Cutoff {
        on: true,
        threshold: 90.0,
        mask: true,
        masking_threshold: 20.0,
        ..Cutoff::OFF
    });

    assert!(
        masked < alone,
        "the quiet note was still being produced in block {masked}, no sooner than the {alone} it \
         reaches with the first half alone, although a note at velocity 127 came in over it"
    );
    println!(
        "a note let go and then buried under a loud one stops being produced after {:.3} s, \
         against {:.3} s with the first half alone and {:.3} s with note cutoff off",
        seconds_of(masked * BLOCK),
        seconds_of(alone * BLOCK),
        seconds_of(plain * BLOCK)
    );
}

/// A patch with deep, slow LFO amplitude modulation and a slow release.
///
/// Such a patch dips towards zero once every LFO cycle, so a rule that ends a note in the first
/// block below its threshold ends it in the first dip. On `CROSSING`, a DX7 patch, such a rule
/// cut a note 0.27 s in that sounds for 3.2 s.
fn with_a_deep_lfo() -> Sound {
    let mut sound = slowly_falling();
    sound.lfo = Lfo {
        // Rate 20, about 3.3 Hz: slow enough that each dip stays below the threshold for whole
        // blocks, which is what makes this hard.
        rate: LfoRate::new(20).expect("a real speed"),
        delay: LfoDelay::new(0).expect("no delay"),
        pitch_depth: LfoDepth::new(0).expect("no movement of pitch"),
        amp_depth: LfoDepth::new(99).expect("as deep as it goes"),
        pitch_sensitivity: PitchSensitivity::new(0).expect("none"),
        waveform: LfoWaveform::Triangle,
        key_sync: true,
    };
    sound.operators[0].amp_mod_sensitivity = AmpModSensitivity::new(3).expect("as far as it goes");
    sound
}

/// A note is ended by a fall, not by a dip: on a patch with deep LFO amplitude modulation, at the
/// default hold time nothing the cutoff discards rises back above the -60 dB threshold, while at a
/// hold time of 0 the cutoff discards something above it.
///
/// A patch with LFO amplitude modulation passes below any threshold once a cycle and comes back.
/// With no hold time the first dip ends the note, discarding sound a listener would plainly hear.
///
/// Both halves are asserted: that a hold time of 0 does cut the note early, so the test cannot
/// pass on an unremarkable patch; and that the default hold time, `Cutoff::OFF.hold`, does not.
#[test]
fn a_note_under_the_lfo_is_ended_by_a_fall_and_not_by_a_dip() {
    let sound = with_a_deep_lfo();
    let blocks = blocks_in(3.0);
    let held = blocks_in(0.05);

    let ends_at = |hold: f64| {
        let mut sound = sound;
        sound.cutoff = Cutoff {
            on: true,
            threshold: 60.0,
            hold,
            ..Cutoff::OFF
        };
        let mut player = player_for(&sound);
        last_sounding(&one_note(&mut player, 60, held, blocks))
    };

    let mut plain_sound = sound;
    plain_sound.cutoff = Cutoff::OFF;
    let mut player = player_for(&plain_sound);
    let plain = last_sounding(&one_note(&mut player, 60, held, blocks)).expect("the note sounds");

    let without = ends_at(0.0).expect("the note sounds");
    let resting = ends_at(Cutoff::OFF.hold).expect("the note sounds");

    assert!(
        without < plain / 2,
        "this sound is supposed to be cut early by a dip when no dip is ignored, and it was \
         produced for {without} of the {plain} samples it takes with note cutoff off — so the \
         test below proves nothing"
    );

    // The guarantee itself, not a longer number. The rule only takes back what is below the
    // threshold, so what it discarded must never rise back above it.
    let mut plain_sound = sound;
    plain_sound.cutoff = Cutoff::OFF;
    let mut player = player_for(&plain_sound);
    let full = one_note(&mut player, 60, held, blocks);
    let bar = peak(&full) * 0.001;
    let thrown_without = peak(&full[(without + 1).min(full.len())..]);
    let thrown_resting = peak(&full[(resting + 1).min(full.len())..]);
    assert!(
        thrown_without > bar,
        "ignoring no dips, this sound is supposed to throw away something audible, and it threw \
         away {thrown_without:.8} against a threshold of {bar:.8} — so the assertion below \
         proves nothing"
    );
    assert!(
        thrown_resting <= bar,
        "ignoring dips under {} ms still threw away {thrown_resting:.8}, which is above the \
         -60 dB threshold of {bar:.8} the cutoff judged the note by",
        Cutoff::OFF.hold
    );
    println!(
        "a note moving deeply under the LFO: produced for {:.3} s with note cutoff off, {:.3} s \
         ignoring no dips and {:.3} s at the resting setting; what was thrown away peaks at \
         {:.8} and {:.8} against a threshold of {bar:.8}",
        seconds_of(plain),
        seconds_of(without),
        seconds_of(resting),
        thrown_without,
        thrown_resting
    );
}
