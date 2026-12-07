//! Producing samples allocates no memory: the renderer, and the keyboard spread, the chorus and the
//! reverb that run after it on the same thread.
//!
//! A counting global allocator counts every allocation and release made on the rendering thread
//! while the count is switched on, and the count must stay at zero across blocks rendered at every
//! oversampling setting, with every LFO waveform, every DX7 algorithm (both long feedback loops
//! among them), self-feedback, shared and per-operator pitch envelopes, portamento with
//! glissando, a change of setting during the note, and the key's release; and across every block
//! put through the spread, both chorus settings and the stereo reverb, each switched on, changed
//! and switched off along the way. Renderers, effects and voices are built before counting starts,
//! because building them is where allocation belongs.
//!
//! It is its own test binary because a global allocator replaces the allocator of the whole
//! binary.

use phaisor_engine::chorus::{Chorus, ChorusMode};
use phaisor_engine::graph::{CLASSIC_ALGORITHMS, FeedbackState, OPERATORS, classic};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{
    AmpModSensitivity, ControlDepth, Lfo, LfoClock, LfoDelay, LfoDepth, LfoRate, LfoWaveform,
    PitchSensitivity,
};
use phaisor_engine::op::{FrequencyRatio, ModulationIndex, Moment, Tuning};
use phaisor_engine::render::spread::{self, Spread};
use phaisor_engine::render::{Level, PitchGlide, Quality, Renderer, SampleRate, Voice};
use phaisor_engine::reverb::{Reverb, ReverbSettings};
use phaisor_engine::wave::{Controls, Phase, Unit, Waveform, prepare};
use phaisor_test_support::allocations::{Counting, asked_for_in};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn unit(value: f64) -> Unit {
    Unit::new(value).expect("control values here are within 0 to 1")
}

fn waveform(interior: f64, first: f64) -> Waveform {
    prepare(Controls {
        interior: unit(interior),
        shape: [unit(first), unit(0.7), unit(0.2)],
    })
}

/// A voice on DX7 algorithm `which` with every source of per-block and per-value work in use: the
/// LFO with `lfo_waveform`, feedback, pitch envelopes shared or per operator, and portamento.
fn busy_voice(shapes: &[Waveform], which: u8, lfo_waveform: LfoWaveform) -> Voice<'_> {
    let algorithm = classic(which).expect("algorithms 1 to 32 exist");
    let mut voice = Voice::single(
        &shapes[0],
        phaisor_engine::op::Frequency::new(220.0).expect("a positive frequency"),
        Phase::new(0.0).expect("zero is a phase"),
        Level::DX7_FULL,
    );
    voice.algorithm = algorithm;
    for (place, operator) in voice.operators.iter_mut().enumerate() {
        operator.shape = &shapes[place % shapes.len()];
        operator.tuning = Tuning::from_ratio(
            FrequencyRatio::new(1.0 + 0.5 * f64::from(u8::try_from(place).unwrap_or(0)))
                .expect("ratios from 1 up are positive"),
        );
        operator.amount = ModulationIndex::new(0.8).expect("a modulation index");
        operator.feedback =
            ModulationIndex::new(if place == 5 { 0.3 } else { 0.0 }).expect("a feedback amount");
        operator.level = Level::new(0.7).expect("a level");
        operator.amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
    }
    voice.lfo = Lfo {
        rate: LfoRate::new(60).expect("a rate"),
        delay: LfoDelay::new(30).expect("a delay"),
        pitch_depth: LfoDepth::new(40).expect("a depth"),
        amp_depth: LfoDepth::new(40).expect("a depth"),
        pitch_sensitivity: PitchSensitivity::STRONGEST,
        waveform: lfo_waveform,
        key_sync: true,
    };
    voice.lfo_control = ControlDepth {
        pitch: LfoDepth::new(20).expect("a depth"),
        amp: LfoDepth::new(20).expect("a depth"),
    };
    let envelope =
        PitchEnvelope::new([90, 60, 50, 70], [70, 40, 50, 50]).expect("a pitch envelope");
    if which.is_multiple_of(2) {
        voice.own_pitch_envelopes = Some([envelope; OPERATORS]);
    } else {
        voice.pitch_envelope = envelope;
    }
    voice
}

#[test]
fn producing_samples_asks_for_no_memory() {
    const BLOCK: u16 = 256;
    let shapes = [waveform(0.5, 0.3), waveform(0.05, 0.9), waveform(0.95, 0.2)];
    let rate = SampleRate::new(48_000.0).expect("a sample rate");
    let mut renderers: Vec<Renderer> = Quality::ALL
        .iter()
        .map(|&quality| Renderer::new(quality, usize::from(BLOCK)))
        .collect();
    let mut voices = Vec::new();
    for which in 1..=u8::try_from(CLASSIC_ALGORITHMS).expect("thirty-two") {
        for lfo_waveform in LfoWaveform::ALL {
            voices.push(busy_voice(&shapes, which, lfo_waveform));
        }
    }
    let mut out = vec![0.0; usize::from(BLOCK)];
    let mut history = FeedbackState::new();
    let seconds_per_block = f64::from(BLOCK) / rate.get();
    let mut right = vec![0.0; usize::from(BLOCK)];
    let mut weighted = vec![0.0; usize::from(BLOCK)];
    let mut chorus = Chorus::new(rate);
    let mut reverb = Reverb::new(rate);
    let spreads = [Spread::OFF, Spread::OPENS_AT, Spread::WIDEST];
    let choruses = [ChorusMode::Off, ChorusMode::One, ChorusMode::Two];
    let reverbs = [
        ReverbSettings::OFF,
        ReverbSettings::nearest(0.6, 0.8).with_width(0.0),
        ReverbSettings::nearest(1.0, 0.3).with_width(1.0),
    ];

    let mut blocks = 0usize;
    let counted = asked_for_in(|| {
        for (index, voice) in voices.iter_mut().enumerate() {
            let renderer = &mut renderers[index % Quality::ALL.len()];
            history.forget();
            for block in 0..8u32 {
                let from = Moment::new(f64::from(block) * seconds_per_block).expect("a moment");
                if block == 4 {
                    voice.released = Some(from);
                    renderer.set_quality(Quality::ALL[(index + 1) % Quality::ALL.len()]);
                }
                voice.glide = PitchGlide {
                    remaining: 0.5,
                    per_second: 2.0,
                    phase_offset: 0.0,
                    offset_from: 0.0,
                    offset_to: 0.01,
                    ramp_duration: seconds_per_block,
                    glissando: block % 2 == 0,
                };
                renderer.render(
                    voice,
                    rate,
                    from,
                    LfoClock::alone(from),
                    &mut history,
                    &mut out,
                );
                // The effects after the voices, each setting changing every few blocks.
                let step = index * 8 + usize::try_from(block).unwrap_or(0);
                let (was, now) = (step.saturating_sub(1) / 3 % 3, step / 3 % 3);
                weighted.copy_from_slice(&out);
                spread::apply(&mut out, &mut right, &weighted, spreads[was], spreads[now]);
                if step % 2 == 0 {
                    chorus.apply_to_both(&mut out, &mut right, choruses[now]);
                } else if !chorus.apply(&mut out, &mut right, choruses[now]) {
                    right.copy_from_slice(&out);
                }
                reverb.apply(&mut out, &mut right, &reverbs[was], &reverbs[now]);
                blocks += 1;
            }
        }
    });
    println!("{blocks} blocks rendered, {counted} allocations and releases");
    assert!(
        blocks >= 32 * 6 * 8,
        "the renders this test counts across did not all run"
    );
    assert_eq!(counted, 0, "producing samples allocated or released memory");
}
