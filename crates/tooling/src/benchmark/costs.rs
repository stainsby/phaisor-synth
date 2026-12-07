//! What single features of a patch cost: feedback, a pitch envelope per operator, and what a
//! struck sound saves once its operators have fallen silent.

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::LfoClock;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::op::{Frequency, ModulationIndex, Moment};
use phaisor_engine::render::{Quality, Renderer, Voice};

use super::sounds::{half_level, played, six_operators, start, struck_envelope};
use super::{Benchmark, render_from_the_start};
use crate::aliasing::test_waveform;

/// What feedback costs: the fastest time for the same one-operator block with feedback off and
/// with it on, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackCost {
    /// With feedback off.
    pub off: f64,
    /// With feedback at 0.5, the DX7's highest setting.
    pub on: f64,
}

impl FeedbackCost {
    /// How many times as long the block takes with feedback on as with it off.
    #[must_use]
    pub fn multiplier(&self) -> f64 {
        self.on / self.off.max(f64::MIN_POSITIVE)
    }
}

/// What a pitch envelope per operator costs: the fastest time for eight notes of the played
/// six-operator patch, in seconds, with one moving pitch envelope shared by every operator, with
/// two operators given their own, and with all six given their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchEnvelopeCost {
    /// One moving pitch envelope, shared by every operator.
    pub shared: f64,
    /// Two operators with their own moving pitch envelope, the other four flat.
    pub two_own: f64,
    /// Six operators, each with its own moving pitch envelope.
    pub six_own: f64,
}

impl PitchEnvelopeCost {
    /// How many times as long the block takes with two operators' own envelopes as with one
    /// shared.
    #[must_use]
    pub fn two_own_against_shared(&self) -> f64 {
        self.two_own / self.shared.max(f64::MIN_POSITIVE)
    }

    /// How many times as long the block takes with six operators' own envelopes as with one
    /// shared.
    #[must_use]
    pub fn six_own_against_shared(&self) -> f64 {
        self.six_own / self.shared.max(f64::MIN_POSITIVE)
    }
}

/// The notes of the chord a pitch envelope per operator is timed on, so that the figure is of a
/// chord rather than of one note.
const PITCH_ENVELOPE_NOTES: usize = 8;

impl Benchmark {
    /// Times a percussive patch well after note-on, when most of its operators have already
    /// fallen silent, and keeps the fastest run, in seconds.
    ///
    /// Every other measurement here renders a block from note-on, when every operator is in its
    /// attack and none has fallen silent: the one point in a note where the engine's skipping of
    /// silent operators saves nothing. A player playing a rapid sequence spends almost all of the
    /// time in the other case.
    ///
    /// The envelopes are percussive, a fast attack and a decay to silence, and the block is taken
    /// at `at` into the note.
    ///
    /// # Panics
    ///
    /// Never: every setting of the patch is a constant within its range.
    ///
    /// implements: CAP.TOOLING.BENCHMARK
    /// uses: CAP.ENGINE.RENDER.BLOCK
    /// uses: CAP.TOOLING.ANALYSIS.ALIASING
    #[must_use]
    pub fn time_struck_sound(&self, notes: usize, quality: Quality, at: Moment) -> f64 {
        let shape = test_waveform();
        let mut renderer = Renderer::new(quality, self.block.get());
        let mut buffer = vec![0.0; self.block.get()];
        let mut memories: Vec<FeedbackState> =
            (0..notes.max(1)).map(|_| FeedbackState::new()).collect();

        let times = self.timed(|_| {
            for (note, memory) in memories.iter_mut().enumerate() {
                let mut voice = six_operators(&shape, note);
                for operator in &mut voice.operators {
                    operator.envelope = struck_envelope();
                }
                renderer.render(
                    &voice,
                    self.rate,
                    at,
                    LfoClock::alone(at),
                    memory,
                    &mut buffer,
                );
            }
        });
        std::hint::black_box(&buffer);
        times.fastest
    }

    /// Times the same one-operator block with feedback off and then on.
    ///
    /// A separate measurement because the multiplier, not the raw time, is what a polyphony
    /// decision needs.
    ///
    /// Feedback steps a loop forward on the DX7's own sample grid, at 49,096 steps per second
    /// whatever this instrument's sample rate, so it adds a little over one waveform read per
    /// output sample and nothing more at a higher oversampling setting. The multiplier therefore
    /// falls as the oversampling setting rises.
    ///
    /// The amount used is 0.5, the DX7's highest feedback setting, because that is where the loop
    /// never settles, and a cost measured at a low setting would flatter the engine.
    ///
    /// # Panics
    ///
    /// Never: every setting of the patch is a constant within its range.
    #[must_use]
    pub fn feedback_cost(&self, quality: Quality) -> FeedbackCost {
        let shape = test_waveform();
        let mut renderer = Renderer::new(quality, self.block.get());
        let mut out = vec![0.0; self.block.get()];

        let mut fastest_with = |feedback: f64| {
            let mut voice = Voice::single(
                &shape,
                Frequency::new(220.0).expect("the benchmark pitch is above zero"),
                start(),
                half_level(),
            );
            voice.operators[0].feedback =
                ModulationIndex::new(feedback).expect("the benchmark amount is real");
            let times = self.timed(|_| {
                render_from_the_start(
                    &mut renderer,
                    &voice,
                    self.rate,
                    &mut FeedbackState::new(),
                    &mut out,
                );
            });
            std::hint::black_box(&out);
            times.fastest
        };

        FeedbackCost {
            off: fastest_with(0.0),
            on: fastest_with(0.5),
        }
    }

    /// Times eight notes of the played six-operator patch with one moving pitch envelope shared by
    /// every operator, then with two operators given their own, then with six.
    ///
    /// # Panics
    ///
    /// Never: every setting of the patch is a constant within its range.
    #[must_use]
    pub fn pitch_envelope_cost(&self, quality: Quality) -> PitchEnvelopeCost {
        let shape = test_waveform();
        let mut renderer = Renderer::new(quality, self.block.get());
        let mut out = vec![0.0; self.block.get()];
        let moving = |offset: u8| {
            PitchEnvelope::new(
                [60 + offset, 40, 30 + offset, 50],
                [70 - offset, 55 + offset, 45, 50],
            )
            .expect("settings within 0 to 99")
        };
        // `own` is the number of operators with their own moving pitch envelope: none, meaning one
        // shared, two, or all six.
        let mut fastest_with = |own: usize| {
            let mut memories: Vec<FeedbackState> = (0..PITCH_ENVELOPE_NOTES)
                .map(|_| FeedbackState::new())
                .collect();
            let times = self.timed(|_| {
                for (note, memory) in memories.iter_mut().enumerate() {
                    let mut voice = played(&shape, note);
                    if own > 0 {
                        let mut envelopes = [PitchEnvelope::FLAT; 6];
                        // Each operator's own envelope differs from the last by three settings.
                        for (envelope, offset) in
                            envelopes.iter_mut().zip((0_u8..).step_by(3)).take(own)
                        {
                            *envelope = moving(offset);
                        }
                        voice.own_pitch_envelopes = Some(envelopes);
                    } else {
                        voice.pitch_envelope = moving(0);
                    }
                    render_from_the_start(&mut renderer, &voice, self.rate, memory, &mut out);
                }
            });
            std::hint::black_box(&out);
            times.fastest
        };

        PitchEnvelopeCost {
            shared: fastest_with(0),
            two_own: fastest_with(2),
            six_own: fastest_with(6),
        }
    }
}
