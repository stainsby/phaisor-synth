//! The phaisor-synth synthesis engine: six operators whose phases modulate each other, each
//! computed exactly at any moment rather than read from a table.
//!
//! Component `CMP.ENGINE`, specified in `docs/specifications/`.
//!
//! Modules:
//!
//! - [`wave`] — the waveform, `CMP.ENGINE.WAVE`: the shape of one cycle of an operator's
//!   output, and the four controls that set it.
//! - [`op`] — one operator, `CMP.ENGINE.OP`: an oscillator at a set frequency whose phase other
//!   operators modulate.
//! - [`graph`] — the algorithm, `CMP.ENGINE.GRAPH`: which of six operators modulate which, which
//!   are carriers, and the thirty-two DX7 algorithms.
//! - [`lfo`] — the LFO and the pitch envelope, `CMP.ENGINE.LFO`. The LFO is global, one for the
//!   instrument, and supplies pitch modulation to every operator and amplitude modulation to each
//!   operator whose sensitivity asks for it.
//! - [`render`] — rendering to samples, `CMP.ENGINE.RENDER`, with selectable oversampling so
//!   that content above the Nyquist frequency is filtered out before it can alias.
//! - [`chorus`] — the chorus on the summed output, `CMP.ENGINE.CHORUS`.
//! - [`reverb`] — the reverb on the summed output, `CMP.ENGINE.REVERB`.
//! - [`bounded!`] — the one rule for a number held within bounds, which the settings and
//!   quantities above are declared with.
//!
//! # A note, rendered
//!
//! Two operators, a modulator at twice the carrier's frequency, rendered at the default
//! oversampling setting in blocks of 512 samples. A voice is plain data; the renderer holds the
//! buffers and the caller holds what the voice carries from block to block.
//!
//! ```
//! use phaisor_engine::graph::FeedbackState;
//! use phaisor_engine::lfo::LfoClock;
//! use phaisor_engine::op::{Frequency, FrequencyRatio, ModulationIndex, Moment};
//! use phaisor_engine::render::{Level, Quality, Renderer, SampleRate, Voice};
//! use phaisor_engine::wave::{Controls, MOST_LIKE_A_SINE, Phase, Unit, prepare};
//!
//! let [interior, first, second, third] = MOST_LIKE_A_SINE.map(|value| Unit::new(value).unwrap());
//! let sine = prepare(Controls { interior, shape: [first, second, third] });
//! let voice = Voice::carrier_and_modulator(
//!     &sine,
//!     Frequency::new(220.0).unwrap(),
//!     Phase::new(0.0).unwrap(),
//!     Level::DX7_FULL,
//!     &sine,
//!     FrequencyRatio::new(2.0).unwrap(),
//!     ModulationIndex::new(0.5).unwrap(),
//! );
//! let rate = SampleRate::new(48_000.0).unwrap();
//! let mut renderer = Renderer::new(Quality::DEFAULT, 512);
//! let mut history = FeedbackState::new();
//! let mut block = [0.0; 512];
//! for index in 0..4 {
//!     let from = Moment::new(f64::from(index) * 512.0 / rate.get()).unwrap();
//!     renderer.render(&voice, rate, from, LfoClock::alone(from), &mut history, &mut block);
//!     assert!(block.iter().all(|sample| sample.abs() <= 1.0));
//! }
//! ```

// The public interface is what the modules export and nothing more: an item marked `pub` that no
// path from the crate's root reaches is a warning, so a narrowing cannot be undone unseen.
#![warn(unreachable_pub)]

mod bounded;
pub mod chorus;
mod convert;
mod delay_line;
pub mod graph;
pub mod lfo;
pub mod op;
mod ramp;
pub mod render;
pub mod reverb;
#[cfg(test)]
mod test_support;
pub mod wave;

pub use bounded::OutOfRange;

#[cfg(test)]
mod platform {
    //! Checks that this machine's arithmetic is the arithmetic the engine's mathematics
    //! assumes: 64-bit binary floating point as defined by the IEEE 754 standard. The waveform
    //! mathematics in [`super::wave`] rests on it, and these checks make that a measurement rather
    //! than an assumption.
    //!
    //! These are checks on the platform, not on any algorithm. Every operand goes through
    //! `black_box`, which hides a value from the optimiser: without it the compiler folds the
    //! arithmetic at build time, and a test checks its constant evaluator rather than the machine.

    use std::hint::black_box;

    /// Arithmetic is correctly rounded: a sum that cannot be represented exactly lands on the
    /// nearest representable number. This is what lets a tolerance be stated as a small
    /// multiple of machine epsilon.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the standard defines these results exactly, so equality is what is checked"
    )]
    fn arithmetic_rounds_to_nearest() {
        // 0.1 and 0.2 are not exactly representable, and the exact sum of the two doubles lies
        // midway between the double nearest 0.3 and the one above it. Rounded to nearest, ties to
        // even, it is the one above, whose last bit is even: 0.300_000_000_000_000_04.
        let sum = black_box(0.1_f64) + black_box(0.2_f64);
        assert_ne!(
            sum, 0.3_f64,
            "if this were exact, the platform would not be IEEE 754"
        );
        assert_eq!(
            sum, 0.300_000_000_000_000_04,
            "the sum is not the correctly rounded result"
        );

        // 2^53, the point past which consecutive integers are no longer all representable.
        let big = black_box(2.0_f64.powi(53));
        assert_eq!(
            big + black_box(1.0),
            big,
            "the tie rounds to even, as the standard requires"
        );
        assert_ne!(big + black_box(2.0), big);
    }

    /// The square root is correctly rounded, and so exact where the result is representable,
    /// as the standard requires. The engine's RMS measure and the factorisation behind its
    /// waveform controls depend on it.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the standard defines these results exactly, so equality is what is checked"
    )]
    fn square_root_is_exact_where_it_can_be() {
        for n in 0..1_000_u32 {
            let square = black_box(f64::from(n) * f64::from(n));
            assert_eq!(
                square.sqrt(),
                f64::from(n),
                "sqrt of {n} squared should be {n}"
            );
        }
    }

    /// Multiplying and then dividing by the same power of two is exact, because it changes only
    /// the exponent. The engine scales waveforms by powers of two in several places, and this
    /// is why that introduces no error.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the standard defines these results exactly, so equality is what is checked"
    )]
    fn scaling_by_powers_of_two_is_exact() {
        let value = black_box(0.123_456_789_012_345_67_f64);
        for exponent in -60..=60 {
            let scale = black_box(2.0_f64.powi(exponent));
            assert_eq!(
                value * scale / scale,
                value,
                "scaling by 2^{exponent} lost precision"
            );
        }
    }

    /// The standard's special values behave as the standard defines. Code on the audio path
    /// must never produce them, and a test that checks for them relies on how they behave.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the standard defines these results exactly, so equality is what is checked"
    )]
    fn special_values_behave_as_the_standard_says() {
        let (nan, zero, negative_zero) = black_box((f64::NAN, 0.0_f64, -0.0_f64));
        assert!(nan.is_nan());
        assert_ne!(
            nan, nan,
            "not-a-number is equal to nothing, including itself"
        );
        assert!(black_box(f64::INFINITY) > black_box(f64::MAX));
        assert!((black_box(1.0_f64) / zero).is_infinite());
        assert!((zero / zero).is_nan());
        assert_eq!(zero, negative_zero, "the two zeros compare equal");
        assert!(
            negative_zero.is_sign_negative(),
            "but they are distinguishable by sign"
        );
    }

    /// The compiled code keeps floating-point arithmetic in the order it is written. Rust
    /// guarantees this, unlike a C compiler with fast-math enabled, and the engine's
    /// reproducibility (the same inputs give the same output on every run) depends on it. The
    /// operands are known only at run time, so it is the generated code that is checked.
    #[test]
    #[expect(
        clippy::float_cmp,
        reason = "the standard defines these results exactly, so equality is what is checked"
    )]
    fn arithmetic_is_not_reassociated() {
        let (a, b, c) = black_box((1.0_f64, 1.0e16_f64, -1.0e16_f64));
        // Adding left to right, the small value is lost before the large ones cancel.
        assert_eq!((a + b) + c, 0.0);
        // Grouped the other way, it survives. Code free to reassociate could make these agree,
        // and the engine's output would then depend on the optimiser.
        assert_eq!(a + (b + c), 1.0);
    }
}
