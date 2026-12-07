//! Tests for a patch's transpose: its range, and the nearest transpose to an untrusted number.

use super::Transpose;

/// The type holds exactly [`Transpose::FURTHEST`] either way, so the constant the interface reads
/// its dial's range from and the range the type enforces cannot drift apart.
#[test]
fn the_range_is_the_furthest_transpose_either_way() {
    let furthest = Transpose::FURTHEST;
    for semitones in i8::MIN..=i8::MAX {
        let inside = (-furthest..=furthest).contains(&semitones);
        assert_eq!(
            Transpose::new(semitones).map(Transpose::get),
            inside.then_some(semitones),
            "{semitones} semitones is {} the range",
            if inside { "inside" } else { "outside" }
        );
    }
    assert_eq!(Transpose::NONE.get(), 0);
}

/// A number from outside is rounded to the nearest whole semitone, half away from zero, and held
/// inside the range; not-a-number is no transpose.
#[test]
fn the_nearest_transpose_is_rounded_and_held_inside_the_range() {
    for (semitones, expected) in [
        (0.0, 0),
        (-0.0, 0),
        (5.4, 5),
        (5.5, 6),
        (-5.5, -6),
        (23.6, 24),
        (24.4, 24),
        (-24.4, -24),
        (1_000.0, 24),
        (-1_000.0, -24),
        (f64::INFINITY, 24),
        (f64::NEG_INFINITY, -24),
        (f64::NAN, 0),
    ] {
        assert_eq!(
            Transpose::nearest(semitones).get(),
            expected,
            "{semitones} should be taken as {expected}"
        );
    }
}
