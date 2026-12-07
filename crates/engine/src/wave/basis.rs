//! The six quintic Hermite basis functions, their exact integrals, and the preparation and
//! evaluation of a waveform built from them.

#[cfg(test)]
use nalgebra::Vector6;
use nalgebra::{Matrix4, Matrix5, Matrix6, OMatrix, U4, U5, U6, Vector4, Vector5};

#[cfg(test)]
use super::Measurement;
use super::sphere::sphere_point;
use super::{Controls, Phase, Unit, Waveform};

/// How far the interior point is kept from the ends of the cycle.
///
/// Not a musical restriction. The two pieces of the cycle would have no width at 0 or 1, which is
/// arithmetic that cannot be done rather than a shape that sounds bad. Measured on 2026-08-08, the
/// Cholesky factorisation that preparation depends on is as well behaved at 0.001 as at 0.5: its
/// smallest diagonal varies by about a third across the whole range and never approaches zero. So
/// this guard is as small as it can usefully be, and the controls still accept their full range of
/// 0 to 1.
///
/// A musical restriction is a separate matter, which the specification places in the interface,
/// where it can be tuned by ear.
const INTERIOR_GUARD: f64 = 0.001;

/// The six basis functions at a phase within one piece of the cycle, ordered value, slope and
/// curvature at the start, then the same three at the end.
///
/// The definition the folded coefficients and the exact integrals below are derived from. The
/// samples come from the folded form; this is the reference the tests check it against.
#[cfg(test)]
pub(super) fn basis(u: f64) -> Vector6<f64> {
    let (u2, u3) = (u * u, u * u * u);
    let (u4, u5) = (u3 * u, u3 * u2);
    Vector6::new(
        1.0 - 10.0 * u3 + 15.0 * u4 - 6.0 * u5,
        u - 6.0 * u3 + 8.0 * u4 - 3.0 * u5,
        0.5 * u2 - 1.5 * u3 + 1.5 * u4 - 0.5 * u5,
        10.0 * u3 - 15.0 * u4 + 6.0 * u5,
        -4.0 * u3 + 7.0 * u4 - 3.0 * u5,
        0.5 * u3 - u4 + 0.5 * u5,
    )
}

/// One piece's six basis coefficients as a plain polynomial in the phase, lowest power first,
/// which is the order Horner's rule reads them in.
///
/// This only collects the terms of the six basis functions: a weighted sum of six fixed quintics
/// is one quintic, whose coefficients are a fixed linear map of the weights. Written out rather
/// than as a matrix product because the matrix is mostly zeros, and every entry of it is in
/// `basis` above, where anyone checking this will look.
fn folded(c: &[f64; 6]) -> [f64; 6] {
    [
        c[0],
        c[1],
        0.5 * c[2],
        -10.0 * c[0] - 6.0 * c[1] - 1.5 * c[2] + 10.0 * c[3] - 4.0 * c[4] + 0.5 * c[5],
        15.0 * c[0] + 8.0 * c[1] + 1.5 * c[2] - 15.0 * c[3] + 7.0 * c[4] - c[5],
        -6.0 * c[0] - 3.0 * c[1] - 0.5 * c[2] + 6.0 * c[3] - 3.0 * c[4] + 0.5 * c[5],
    ]
}

/// The integral of each basis function over one piece.
///
/// Exact rational values, written as divisions so that the compiler produces the nearest
/// representable number rather than a hand-rounded decimal. Re-derived from the basis functions,
/// and identical to those in section 2.2 of `docs/reference/neo-dx7-design-v0.2.md`.
#[cfg(test)]
fn basis_integrals() -> Vector6<f64> {
    Vector6::new(
        1.0 / 2.0,
        1.0 / 10.0,
        1.0 / 120.0,
        1.0 / 2.0,
        -1.0 / 10.0,
        1.0 / 120.0,
    )
}

/// The integrals of every product of two basis functions over one piece.
///
/// Also exact rationals, also re-derived and identical to those in the same section of the design
/// document. They turn the mean square of a waveform into a quadratic form that is computed exactly
/// instead of by sampling. The matrix is symmetric; the upper triangle is written out.
fn basis_products() -> Matrix6<f64> {
    let upper = [
        [
            181.0 / 462.0,
            311.0 / 4620.0,
            281.0 / 55440.0,
            25.0 / 231.0,
            -151.0 / 4620.0,
            181.0 / 55440.0,
        ],
        [
            0.0,
            52.0 / 3465.0,
            23.0 / 18480.0,
            151.0 / 4620.0,
            -19.0 / 1980.0,
            13.0 / 13860.0,
        ],
        [
            0.0,
            0.0,
            1.0 / 9240.0,
            181.0 / 55440.0,
            -13.0 / 13860.0,
            1.0 / 11088.0,
        ],
        [
            0.0,
            0.0,
            0.0,
            181.0 / 462.0,
            -311.0 / 4620.0,
            281.0 / 55440.0,
        ],
        [0.0, 0.0, 0.0, 0.0, 52.0 / 3465.0, -23.0 / 18480.0],
        [0.0, 0.0, 0.0, 0.0, 0.0, 1.0 / 9240.0],
    ];
    Matrix6::from_fn(|row, column| upper[row.min(column)][row.max(column)])
}

/// Maps the five amplitudes onto the six basis coefficients of each piece of the cycle.
///
/// The first piece runs from the start of the cycle to the interior point; the second runs from
/// there back to the start, which is where periodicity appears: the second piece ends on the
/// first piece's starting slope and curvature. Slopes and curvatures are scaled from the cycle's
/// time to the piece's.
fn piece_selectors(interior: f64) -> (OMatrix<f64, U6, U5>, OMatrix<f64, U6, U5>) {
    let (first_width, second_width) = (interior, 1.0 - interior);
    let (mut first, mut second) = (
        OMatrix::<f64, U6, U5>::zeros(),
        OMatrix::<f64, U6, U5>::zeros(),
    );

    // Piece one: starts at zero, ends at the interior point.
    first[(1, 0)] = first_width; // slope at the start
    first[(2, 1)] = first_width * first_width; // curvature at the start
    first[(3, 2)] = 1.0; // value at the interior point
    first[(4, 3)] = first_width; // slope there
    first[(5, 4)] = first_width * first_width; // curvature there

    // Piece two: starts at the interior point, ends back at zero with the cycle's own starting
    // slope and curvature.
    second[(0, 2)] = 1.0;
    second[(1, 3)] = second_width;
    second[(2, 4)] = second_width * second_width;
    second[(4, 0)] = second_width;
    second[(5, 1)] = second_width * second_width;

    (first, second)
}

/// The six basis coefficients of each piece, from the interior point and the five amplitudes.
fn piece_coefficients(interior: f64, amplitudes: &[f64; 5]) -> [[f64; 6]; 2] {
    let column = Vector5::from(*amplitudes);
    let (first, second) = piece_selectors(interior);
    [(first * column).into(), (second * column).into()]
}

/// The row that turns the five amplitudes into the waveform's mean over one cycle.
#[cfg(test)]
fn mean_row(interior: f64) -> Vector5<f64> {
    let (first, second) = piece_selectors(interior);
    let weights = basis_integrals();
    (first.transpose() * weights) * interior + (second.transpose() * weights) * (1.0 - interior)
}

/// The matrix that turns the five amplitudes into the waveform's mean square over one cycle.
fn mean_square_matrix(interior: f64) -> Matrix5<f64> {
    let (first, second) = piece_selectors(interior);
    let products = basis_products();
    (first.transpose() * products * first) * interior
        + (second.transpose() * products * second) * (1.0 - interior)
}

/// The four free coordinates, mapped onto the five amplitudes with the zero-mean requirement
/// already solved.
///
/// An explicit formula rather than a general decomposition, deliberately: a general routine
/// returns *a* valid answer with no guarantee that it varies smoothly as the interior point
/// moves, and a discontinuity there would break any morph between shapes. This is a polynomial in
/// the interior point and is manifestly smooth.
fn free_coordinate_map(interior: f64) -> OMatrix<f64, U5, U4> {
    let alpha = -(2.0 * interior - 1.0) / 5.0;
    let beta = -(interior.powi(3) + (1.0 - interior).powi(3)) / 60.0;
    let mut map = OMatrix::<f64, U5, U4>::zeros();
    map[(0, 0)] = 1.0;
    map[(1, 1)] = 1.0;
    map[(2, 0)] = alpha;
    map[(2, 1)] = beta;
    map[(2, 2)] = -alpha;
    map[(2, 3)] = beta;
    map[(3, 2)] = 1.0;
    map[(4, 3)] = 1.0;
    map
}

/// Where the interior point actually sits, for a given control value.
fn interior_position(control: Unit) -> f64 {
    INTERIOR_GUARD + (1.0 - 2.0 * INTERIOR_GUARD) * control.get()
}

/// Turns four control values into a usable shape.
///
/// This is the expensive step. It happens once when the controls move, never while samples
/// are being produced.
///
/// implements: CAP.ENGINE.WAVE.PREPARE
/// uses: X.NALGEBRA
#[must_use]
pub fn prepare(controls: Controls) -> Waveform {
    prepare_from_point(controls.interior, sphere_point(controls))
}

/// The same, taking the point on the sphere directly instead of the three controls that choose
/// it.
///
/// This is where the work happens. It is separate because the layer's guarantee that a shape and
/// its inverse are exact mirrors is a statement about this map: it is linear in the point, so
/// negating the point negates the waveform with no arithmetic error at all. Reaching the opposite
/// point through the controls instead goes through a sine and a cosine of an angle half a turn
/// away, which is correct to within a rounding step but not exact. Keeping this entry point lets
/// the guarantee be tested as it is stated.
pub(super) fn prepare_from_point(interior_control: Unit, point: [f64; 4]) -> Waveform {
    Whitening::at(interior_control).waveform(point)
}

/// What every waveform at one interior point shares: the map from the four free coordinates onto
/// the five amplitudes, and the transposed Cholesky factor of the mean-square form in those
/// coordinates.
///
/// Solving against the factor is what makes the RMS level exactly one and equal control movement
/// give equal change in the waveform. Built once for an interior point and used for any number of
/// points on the sphere, each giving the same waveform, to the bit, as preparing it alone.
pub(super) struct Whitening {
    /// Where the interior point sits.
    interior: f64,
    /// The four free coordinates onto the five amplitudes.
    map: OMatrix<f64, U5, U4>,
    /// The Cholesky factor of the mean-square form, transposed: upper triangular.
    upper: Matrix4<f64>,
}

impl Whitening {
    /// The whitening at the interior point a control value gives.
    pub(super) fn at(interior_control: Unit) -> Self {
        let interior = interior_position(interior_control);
        let map = free_coordinate_map(interior);
        let whitened = map.transpose() * mean_square_matrix(interior) * map;
        // A mean-square form on a four-dimensional space is positive definite, so this cannot
        // fail; `INTERIOR_GUARD` records how far from failing it is measured to be.
        let factor = nalgebra::Cholesky::new(whitened)
            .expect("the mean-square form is positive definite everywhere in range");
        Self {
            interior,
            map,
            upper: factor.l().transpose(),
        }
    }

    /// The waveform at a point on the unit sphere.
    pub(super) fn waveform(&self, point: [f64; 4]) -> Waveform {
        let solved: Vector4<f64> = self
            .upper
            .solve_upper_triangular(&Vector4::from(point))
            .expect("the factor is triangular with a non-zero diagonal");
        Waveform::of(self.interior, (self.map * solved).into())
    }
}

impl Waveform {
    /// A prepared shape from the two things that decide it.
    ///
    /// The only way a `Waveform` is built, so that the stored coefficients cannot be out of step
    /// with the amplitudes they come from.
    pub(super) fn of(interior: f64, amplitudes: [f64; 5]) -> Self {
        let [first, second] = piece_coefficients(interior, &amplitudes);
        Self {
            interior,
            amplitudes,
            powers: [folded(&first), folded(&second)],
        }
    }

    /// Where the interior point sits within the cycle.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn interior(&self) -> f64 {
        self.interior
    }

    /// Whichever of the two pieces' coefficients a phase falls in, and the phase within that
    /// piece.
    fn in_piece<'a>(&self, both: &'a [[f64; 6]; 2], at: f64) -> (&'a [f64; 6], f64) {
        if at < self.interior {
            (&both[0], at / self.interior)
        } else {
            (&both[1], (at - self.interior) / (1.0 - self.interior))
        }
    }

    /// The waveform's value at a phase within the cycle.
    ///
    /// The hot path: it runs for every sample of every voice. It allocates nothing and waits for
    /// nothing. The result is always finite, and never larger, relative to the RMS level, than the
    /// bound asserted by `the_output_stays_within_headroom`; the bound is named rather than copied
    /// here, so that it has one copy.
    ///
    /// implements: CAP.ENGINE.WAVE.EVALUATE
    #[must_use]
    pub fn evaluate(&self, at: Phase) -> f64 {
        let (p, u) = self.in_piece(&self.powers, at.get());
        // Horner's rule, five fused multiply-adds and nothing else. Fused deliberately, and
        // requested rather than left to the compiler: a fused multiply-add rounds once instead of
        // twice, which changes the result, so Rust never fuses implicitly. `mul_add` is a defined
        // operation, not a permission, and gives the same result on every machine whether or not
        // the processor has the instruction. Rounding once is also the more accurate. Measured on
        // 2026-08-28, it made this function about 2% faster.
        p[5].mul_add(u, p[4])
            .mul_add(u, p[3])
            .mul_add(u, p[2])
            .mul_add(u, p[1])
            .mul_add(u, p[0])
    }

    /// The value at a phase given as a bare number, for the integrals of `distance_between` and of
    /// the overlap with a sine, whose phases are in the cycle by construction.
    ///
    /// The same polynomial as [`Self::evaluate`], but with each multiply and add rounded
    /// separately rather than fused, so the two can differ in the last bit. The distances and the
    /// even-travel mappings built on them are defined by this arithmetic.
    pub(super) fn evaluate_raw(&self, at: f64) -> f64 {
        let (p, u) = self.in_piece(&self.powers, at);
        (((((p[5] * u + p[4]) * u + p[3]) * u + p[2]) * u + p[1]) * u) + p[0]
    }

    /// The mean and the mean square over one cycle, computed exactly rather than by sampling.
    ///
    /// Computing these exactly is what lets the tests assert a tolerance near the limit of the
    /// arithmetic, instead of one dominated by how finely something was sampled.
    ///
    /// implements: CAP.ENGINE.WAVE.MEASURE
    #[cfg(test)]
    #[must_use]
    pub(crate) fn measure(&self) -> Measurement {
        let amplitudes = Vector5::from(self.amplitudes);
        Measurement {
            mean: mean_row(self.interior).dot(&amplitudes),
            mean_square: (amplitudes.transpose() * mean_square_matrix(self.interior) * amplitudes)
                [(0, 0)],
        }
    }
}

/// The route through the six basis functions, which the folded form is checked against.
#[cfg(test)]
impl Waveform {
    /// The six basis coefficients of each piece, rebuilt from the amplitudes exactly as
    /// [`Waveform::of`] builds them.
    pub(super) fn pieces(&self) -> [[f64; 6]; 2] {
        piece_coefficients(self.interior, &self.amplitudes)
    }

    /// The value at a phase as the weighted sum of the six basis functions.
    pub(super) fn evaluate_through_the_basis(&self, at: Phase) -> f64 {
        let pieces = self.pieces();
        let (coefficients, within) = self.in_piece(&pieces, at.get());
        let terms = basis(within);
        coefficients[0] * terms[0]
            + coefficients[1] * terms[1]
            + coefficients[2] * terms[2]
            + coefficients[3] * terms[3]
            + coefficients[4] * terms[4]
            + coefficients[5] * terms[5]
    }
}
