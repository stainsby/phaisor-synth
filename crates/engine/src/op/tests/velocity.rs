//! Velocity and velocity sensitivity.

use crate::op::{Velocity, VelocitySensitivity};

/// Vel sens only reduces level: at every setting and velocity the gain is at
/// most 1, and exactly 1 at the hardest velocity, so velocity never raises an operator above its
/// Level; only the + keyboard level scaling curves can.
/// The gain is the DX7's gain at that velocity divided by the DX7's gain at the hardest velocity,
/// so the response curve is the DX7's and only its offset differs: an operator raised by what the
/// DX7 adds at the hardest velocity plays as on the DX7 at every velocity.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the hardest velocity gives exactly the written level"
)]
fn velocity_only_takes_level_away() {
    for setting in 0..=7u8 {
        let sensitivity =
            VelocitySensitivity::new(setting).expect("nought to seven are the settings");
        let raised = sensitivity.dx7_gain_at(Velocity::MAX);
        assert!(
            raised >= 1.0,
            "the DX7 adds nothing below its written strength at the hardest strike: {raised}"
        );
        for how_hard in 1..=127u8 {
            let velocity = Velocity::new(how_hard).expect("a real strike");
            let gain = sensitivity.gain_at(velocity);
            assert!(
                gain <= 1.0,
                "setting {setting} at strike {how_hard} made the operator louder than its Level: \
                 {gain}"
            );
            let as_the_dx7 = sensitivity.dx7_gain_at(velocity) / raised;
            assert!(
                (gain / as_the_dx7 - 1.0).abs() < 1e-14,
                "setting {setting} at strike {how_hard} gives {gain} where the DX7's shape gives \
                 {as_the_dx7}"
            );
        }
        assert_eq!(
            sensitivity.gain_at(Velocity::MAX),
            1.0,
            "setting {setting} at the hardest strike is the operator's Level, exactly"
        );
    }
    println!(
        "gain never above one, one at the hardest strike; the DX7 raised the hardest strike by up \
         to {:.2} dB",
        20.0 * VelocitySensitivity::STRONGEST
            .dx7_gain_at(Velocity::MAX)
            .log10()
    );
}

/// The DX7's velocity rule, `dx7_gain_at`, gives Dexed's own figures, written out here rather than
/// computed from the table the code holds.
///
/// Every imported patch is raised by this rule's figure at the hardest velocity, and the tests
/// asserting that such a patch plays as on the DX7 at every velocity compare against this rule. A
/// change to one entry of the code's table would move both sides of those comparisons together and
/// pass every one of them.
///
/// The figures come from Dexed's `ScaleVelocity` and its table, in `Source/msfa/dx7note.cc` at
/// Dexed commit `2e182b3d`, compiled and run on 2026-11-14. Each is the level steps a velocity
/// adds, 256 steps to a doubling. Every row of the table is checked at Vel sens 7, where any change
/// to an entry the rule can show changes the figure, and every Vel sens at nine velocities, so the
/// scaling by the setting and its rounding are held too.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the code and the figures compute the same exponential of the same whole number"
)]
fn the_dx7s_velocity_rule_gives_its_own_figures() {
    // At Vel sens 7, for velocities 1, 2, 4, 6 and so on to 126. Dexed reads one table entry for
    // every two velocities, so each figure also holds at the velocity one above.
    const AT_VEL_SENS_7: [i32; 64] = [
        -3344, -2352, -2128, -1984, -1856, -1744, -1648, -1568, //
        -1488, -1408, -1344, -1264, -1216, -1152, -1104, -1056, //
        -1008, -960, -912, -896, -848, -800, -768, -736, //
        -688, -672, -624, -592, -560, -544, -512, -464, //
        -448, -416, -384, -336, -320, -288, -256, -224, //
        -208, -192, -160, -128, -112, -96, -80, -48, //
        -16, 0, 16, 32, 48, 64, 80, 112, //
        112, 128, 144, 160, 176, 192, 208, 224, //
    ];
    // At Vel sens 0 to 7, at nine velocities.
    const AT_EVERY_VEL_SENS: [(u8, [i32; 8]); 9] = [
        (1, [0, -464, -944, -1424, -1904, -2384, -2864, -3344]),
        (16, [0, -208, -416, -640, -848, -1056, -1280, -1488]),
        (40, [0, -112, -240, -352, -480, -608, -720, -848]),
        (64, [0, -64, -128, -192, -256, -320, -384, -448]),
        (80, [0, -16, -48, -80, -112, -144, -176, -208]),
        (99, [0, 0, 0, 0, 0, 0, 0, 0]),
        (100, [0, 16, 16, 16, 16, 16, 16, 16]),
        (112, [0, 16, 32, 48, 64, 80, 96, 112]),
        (127, [0, 32, 64, 96, 128, 160, 192, 224]),
    ];
    let gain = |steps: i32| (f64::from(steps) / 256.0).exp2();
    let velocity = |how_hard: u8| Velocity::new(how_hard).expect("a real strike");

    for how_hard in 1..=127u8 {
        let steps = AT_VEL_SENS_7[usize::from(how_hard / 2)];
        assert_eq!(
            VelocitySensitivity::STRONGEST.dx7_gain_at(velocity(how_hard)),
            gain(steps),
            "at Vel sens 7 and strike {how_hard} the DX7 adds {steps} level steps"
        );
    }
    for (how_hard, by_setting) in AT_EVERY_VEL_SENS {
        for (setting, steps) in (0..=7u8).zip(by_setting) {
            let sensitivity =
                VelocitySensitivity::new(setting).expect("nought to seven are the settings");
            assert_eq!(
                sensitivity.dx7_gain_at(velocity(how_hard)),
                gain(steps),
                "at Vel sens {setting} and strike {how_hard} the DX7 adds {steps} level steps"
            );
        }
    }
    println!(
        "the DX7's rule gives Dexed's own figures at all 127 strikes at Vel sens 7, and at every Vel \
         sens at {} strikes",
        AT_EVERY_VEL_SENS.len()
    );
}

/// At Vel sens 0 the gain is exactly 1 at every velocity, not nearly 1.
#[test]
#[expect(clippy::float_cmp, reason = "no sensitivity is a gain of exactly 1")]
fn no_velocity_sensitivity_leaves_an_operator_exactly_as_it_was() {
    for how_hard in 1..=127u8 {
        let velocity =
            Velocity::new(how_hard).expect("one to a hundred and twenty-seven are strikes");
        assert_eq!(
            VelocitySensitivity::NONE.gain_at(velocity),
            1.0,
            "a strike of {how_hard} changed an operator that says it does not follow the keyboard"
        );
    }
}

/// An operator's level follows velocity by the DX7's table: about 84 dB across the whole velocity
/// range at Vel sens 7 and about 12 dB at Vel sens 1; never quieter at a higher velocity; and a
/// higher Vel sens never follows velocity less.
///
/// The operator's Level is reached at the hardest velocity. The DX7's own rule reaches it at
/// velocity 99 and goes above it, and the import folds that rise into the operator's Level.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the hardest velocity gives exactly the written level"
)]
fn an_operator_follows_velocity() {
    let db = |gain: f64| 20.0 * gain.log10();
    let softest = Velocity::new(1).expect("one is a strike");
    let firm = Velocity::new(99).expect("ninety-nine is a strike");

    // The operator's Level is what the hardest velocity gives. On the DX7 it is what velocity 99
    // gives, and the hardest goes above it.
    for setting in 0..=7u8 {
        let sensitivity =
            VelocitySensitivity::new(setting).expect("nought to seven are the settings");
        assert_eq!(
            sensitivity.gain_at(Velocity::MAX),
            1.0,
            "setting {setting} did not give the written strength at the hardest strike"
        );
        assert!(
            (sensitivity.dx7_gain_at(firm) - 1.0).abs() < 1e-12,
            "setting {setting} did not give the DX7's written strength at a firm strike"
        );
    }
    let dx7_max_at_strongest = db(VelocitySensitivity::STRONGEST.dx7_gain_at(Velocity::MAX));
    assert!(
        dx7_max_at_strongest > 0.0,
        "the DX7's hardest strike should be louder than its written strength, and gave \
         {dx7_max_at_strongest} decibels"
    );

    // The whole range, at Vel sens 7 and at Vel sens 1.
    let strongest_range = db(VelocitySensitivity::STRONGEST.gain_at(Velocity::MAX)
        / VelocitySensitivity::STRONGEST.gain_at(softest));
    assert!(
        (strongest_range - 84.0).abs() < 1.0,
        "the strongest setting should span about eighty-four decibels, and spanned \
         {strongest_range}"
    );
    let gentle = VelocitySensitivity::new(1).expect("one is a setting");
    let gentle_range = db(gentle.gain_at(Velocity::MAX) / gentle.gain_at(softest));
    assert!(
        (gentle_range - 12.0).abs() < 1.0,
        "the weakest setting worth having should span about twelve decibels, and spanned \
         {gentle_range}"
    );
    println!("strongest spans {strongest_range:.1} dB, weakest worth having {gentle_range:.1} dB");

    // A higher velocity is never quieter, at any setting, and a higher setting never follows
    // velocity less.
    for setting in 1..=7u8 {
        let sensitivity =
            VelocitySensitivity::new(setting).expect("nought to seven are the settings");
        let mut last = 0.0;
        for how_hard in 1..=127u8 {
            let velocity = Velocity::new(how_hard).expect("a real strike");
            let gain = sensitivity.gain_at(velocity);
            assert!(
                gain >= last - 1e-12,
                "setting {setting} was quieter at strike {how_hard} than at the one below it"
            );
            last = gain;
        }
        let below =
            VelocitySensitivity::new(setting - 1).expect("nought to seven are the settings");
        assert!(
            sensitivity.gain_at(softest) <= below.gain_at(softest) + 1e-12,
            "setting {setting} followed the keyboard less than the setting below it"
        );
    }
}

/// Velocity accepts 1 to 127, as MIDI counts it, and refuses 0, which MIDI uses as a note-off, and
/// anything above 127.
#[test]
fn a_velocity_runs_from_1_to_127() {
    assert_eq!(Velocity::new(1).map(Velocity::get), Some(1));
    assert_eq!(Velocity::new(127).map(Velocity::get), Some(127));
    assert_eq!(Velocity::MAX.get(), 127);
    assert!(Velocity::new(0).is_none() && Velocity::new(128).is_none());
}
