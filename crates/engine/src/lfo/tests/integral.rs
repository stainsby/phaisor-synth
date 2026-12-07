//! The waveform integrals: the linear form, the exact form, and how they agree.

use crate::lfo::LfoWaveform;

/// The linear form, `LfoWaveform::area`, the integral of each waveform's bipolar value, is zero
/// over any whole number of cycles, except for sample-and-hold.
///
/// For five of the six waveforms only the partial cycle counts. Sample-and-hold is excluded
/// because held random values need not average to zero; that is a property of the waveform, not a
/// fault, and its integral is a table lookup instead. The engine uses the exact form, whose
/// integral over a whole cycle is not zero; see
/// `whole_cycles_accumulate_because_a_deep_lfo_runs_sharp`.
#[test]
fn the_area_under_each_shape_returns_to_nothing_over_a_cycle() {
    for shape in LfoWaveform::ALL {
        for cycles in [1.0, 2.0, 7.0, 40.0] {
            let area = shape.area(cycles);
            if shape == LfoWaveform::Random {
                continue;
            }
            assert!(
                area.abs() < 1e-12,
                "the {} shape has an area of {area} after {cycles} whole cycles",
                shape.name()
            );
        }
    }
}

/// The closed-form linear integral, `LfoWaveform::area`, agrees with a 400,000-step trapezoidal
/// sum of each waveform's bipolar value to within 2e-5.
///
/// The two are computed by independent routes, so their agreement checks the algebra rather than
/// restating it.
#[test]
fn the_closed_form_area_agrees_with_adding_the_swing_up() {
    for shape in LfoWaveform::ALL {
        for &upto in &[0.13, 0.5, 0.77, 1.0, 2.4, 5.9] {
            let steps = 400_000;
            let mut summed = 0.0;
            for n in 0..steps {
                let a = upto * f64::from(n) / f64::from(steps);
                let b = upto * f64::from(n + 1) / f64::from(steps);
                summed += 0.5 * (shape.swing(a) + shape.swing(b)) * (b - a);
            }
            let closed = shape.area(upto);
            assert!(
                (closed - summed).abs() < 2e-5,
                "the {} shape's area to {upto} cycles is {closed} in closed form and {summed} \
                 added up",
                shape.name()
            );
        }
    }
}

/// The exact form, `LfoWaveform::exact_area`, the integral of `e^(k·swing) - 1`, agrees with a
/// 400,000-step trapezoidal sum to within 5e-5 for every waveform.
///
/// The same check as `the_closed_form_area_agrees_with_adding_the_swing_up`, on the form the
/// engine uses. The closed forms were derived by hand: an exponential of a linear function for
/// four of the waveforms, a Bessel series for the sine and a power series for sample-and-hold. A
/// numerical sum reached by a different route is what checks hand algebra.
///
/// The values of `k`, the depth in octaves times ln 2, are zero; 0.083, the median in the library
/// of 1,312 DX7 patches described in `docs/reference/dx7-parameter-coverage.md`; 0.21, where the
/// linear form's error passes 1%; 0.42, twice that; and 0.688, the largest the DX7 allows.
#[test]
fn the_exact_area_agrees_with_adding_two_to_the_swing_up() {
    for shape in LfoWaveform::ALL {
        for &k in &[0.0, 0.083, 0.21, 0.42, 0.688] {
            for &upto in &[0.13, 0.5, 0.77, 1.0, 2.4, 5.9] {
                let steps = 400_000;
                let mut summed = 0.0;
                for n in 0..steps {
                    let a = upto * f64::from(n) / f64::from(steps);
                    let b = upto * f64::from(n + 1) / f64::from(steps);
                    let at_a = (k * shape.swing(a)).exp() - 1.0;
                    let at_b = (k * shape.swing(b)).exp() - 1.0;
                    summed += 0.5 * (at_a + at_b) * (b - a);
                }
                let closed = shape.exact_area(upto, k);
                assert!(
                    (closed - summed).abs() < 5e-5,
                    "the {} shape's exact area to {upto} cycles at depth {k} is {closed} in \
                     closed form and {summed} added up",
                    shape.name()
                );
            }
        }
    }
}

/// As the depth vanishes, the exact form divided by `k` approaches the linear form, its first-order
/// term.
///
/// The linear form is `k` times the integral of the swing; the exact form is the integral of
/// `e^(k·swing) - 1`, whose first-order term in `k` is exactly that. Their agreement in the limit
/// shows they are the same arithmetic; if it fails, one of them is wrong.
#[test]
fn the_exact_area_becomes_the_linear_one_as_the_depth_vanishes() {
    let k = 1e-7;
    for shape in LfoWaveform::ALL {
        for &upto in &[0.13, 0.77, 1.0, 3.5] {
            let exact = shape.exact_area(upto, k) / k;
            let linear = shape.area(upto);
            assert!(
                (exact - linear).abs() < 1e-6,
                "the {} shape to {upto} cycles reads {exact} exactly and {linear} linearly at a \
                 vanishing depth",
                shape.name()
            );
        }
    }
}

/// Deep LFO pitch modulation runs sharp on average, so the exact phase offset accumulates over
/// whole cycles: it is positive after one cycle and the same for every cycle.
///
/// The DX7 behaves this way and the linear form does not. A swing symmetric in octaves is not
/// symmetric in frequency: the top reaches `2^d` and the bottom falls only to `2^-d`, whose mean is
/// above one.
#[test]
fn whole_cycles_accumulate_because_a_deep_lfo_runs_sharp() {
    let k = 0.688;
    for shape in LfoWaveform::ALL {
        if shape == LfoWaveform::Random {
            // Sample-and-hold holds a different value each cycle, so its accumulation is uneven;
            // the agreement test above covers it.
            continue;
        }
        let one = shape.exact_area(1.0, k);
        assert!(
            one > 0.0,
            "the {} shape's area over one cycle is {one}, so a deep move under the LFO would not run sharp",
            shape.name()
        );
        for cycles in [2.0, 7.0, 40.0] {
            let many = shape.exact_area(cycles, k);
            assert!(
                (many - one * cycles).abs() < 1e-9,
                "the {} shape reads {many} after {cycles} cycles where one cycle is {one}",
                shape.name()
            );
        }
    }
}
