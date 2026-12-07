//! Tests for the Algorithm group: which operators are present and selected, their routing, and
//! the 32 DX7 algorithms. `CAP.UI.ALGORITHM.OPERATORS` and `CAP.UI.ALGORITHM.WIRE`.

use crate::convert::count_to_f64;
use crate::run::test_support::told;
use phaisor_engine::graph::{OPERATORS, Operator, classic_detail};
use phaisor_engine::op::{FrequencyRatio, Tuning};
use phaisor_engine::render::Level;

use crate::run::opening::raw_controls;
use crate::run::test_support::{op, with_every_operator};
use crate::run::{Setting, View};
use crate::{envelope, wire};

/// Every operator with feedback shows its own feedback icon, and no other does.
///
/// Every operator has a feedback amount of its own, which modulates only itself, so any number of
/// operators can have feedback at once. Each of the 32 DX7 algorithms names one operator that
/// carries it, which is where the DX7's single feedback loop comes from, but nothing holds a patch
/// to that once the feedback dial is turned. So the icon follows each operator's own amount;
/// marking only the operator with the largest amount would show a second operator with feedback as
/// having none.
#[test]
fn every_operator_with_feedback_shows_its_own_icon() {
    let mut state = Setting::default();
    with_every_operator(&mut state);

    state.set_feedback_amount(op(1), 0.5);
    state.set_feedback_amount(op(2), 0.2);

    let drawn = wire::picture::operators_with_feedback(&state.view(None).algorithm.algorithm);
    let played = state.voice_in_hand();
    for (which, marked) in drawn.iter().enumerate() {
        let amount = played.operators[which].feedback.get();
        assert_eq!(
            *marked,
            amount > 0.0,
            "operator {} feeds itself by {amount} and its box says {}",
            which + 1,
            if *marked { "it does" } else { "it does not" }
        );
    }

    // Setting one back to zero removes its icon and leaves the other's.
    state.set_feedback_amount(op(1), 0.0);
    let drawn = wire::picture::operators_with_feedback(&state.view(None).algorithm.algorithm);
    assert!(
        !drawn[0],
        "an operator turned back to no feedback must lose its icon"
    );
    assert!(drawn[1], "and the other part must keep the one it has");
}

/// The operators' evaluation order, read back from a drawn screen.
fn order_drawn(view: &View) -> [Operator; OPERATORS] {
    wire::picture::read_back(&view.algorithm.algorithm).order()
}

/// A connection that would close a loop changes neither the drawing nor what the audio thread is
/// given, and the sentence the player is shown names both operators. A connection from an operator
/// to itself is refused the same way, and its sentence names the operator.
#[test]
fn a_refused_connection_changes_nothing() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(3), op(2))
        .expect("a chain closes no loop")
        .connect(op(2), op(1))
        .expect("a chain closes no loop");

    let before = state.view(None);
    // Operator 3 already reaches operator 1 through the chain, so connecting 1 to 3 closes a loop.
    let said = told(state.connect_operators(op(1), op(3))).expect("a refusal should say something");
    let after = state.view(Some(said.clone()));

    assert_eq!(
        before.algorithm.algorithm, after.algorithm.algorithm,
        "a refused connection changed the picture"
    );
    assert_eq!(
        state.voice_in_hand().algorithm.order(),
        order_drawn(&before),
        "a refused connection changed what the audio thread would be given"
    );
    assert!(
        said.contains("Op 1") && said.contains("Op 3"),
        "a refusal should name both operators so a person can see the loop: it said {said:?}"
    );

    let said = told(state.connect_operators(op(2), op(2))).expect("a refusal should say something");
    assert_eq!(
        state.view(None).algorithm.algorithm,
        before.algorithm.algorithm,
        "a refused connection to itself changed the picture"
    );
    assert!(
        said.contains("Op 2") && said.contains("itself"),
        "a refusal of a connection to itself should name the operator: it said {said:?}"
    );
}

/// Selecting a DX7 algorithm sets the routing and the feedback placement, and nothing else.
///
/// Drives `pick_classic_algorithm`, the method the `pick_classic` command calls. Routing and
/// feedback placement come from the algorithm, and every waveform, envelope, frequency and level
/// is left exactly as the player had it.
///
/// Long because each of the 32 algorithms is checked against its own table, and every setting the
/// pick must leave alone is compared after it.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an operator given no feedback must carry exactly none"
)]
fn picking_a_classic_sets_routing_and_feedback_and_nothing_else() {
    // Each of the 32 gives its own table's routing, with all six operators present.
    for which in 1..=32u8 {
        let mut state = Setting::default();
        state.pick_classic_algorithm(which);
        let detail = classic_detail(which).expect("thirty-two exist");
        assert!(
            state.patch().present.iter().all(|here| *here),
            "algorithm {which} should bring all six operators in"
        );
        for &(from, to) in detail.connections() {
            assert!(
                state.patch().algorithm.modulates(from, to),
                "algorithm {which} lost the connection {from} to {to}"
            );
        }
        for &carrier in detail.carriers() {
            assert!(
                state.patch().algorithm.is_carrier(carrier),
                "algorithm {which} does not hear operator {carrier}"
            );
        }
        assert_eq!(
            state.selected,
            op(detail.feedback().get()),
            "the operator carrying feedback should be the one in hand after picking"
        );
    }

    // The feedback placement moves the amount already set; it invents none.
    let mut state = Setting::default();
    state.set_feedback_amount(op(1), 0.3);
    state.pick_classic_algorithm(1); // algorithm 1 carries feedback on operator 6
    for which in 1..=6u8 {
        let held = state.voice_in_hand().operators[usize::from(which - 1)]
            .feedback
            .get();
        if which == 6 {
            assert!(
                (held - 0.3).abs() < 1e-15,
                "the amount in play should move to operator 6, which holds {held}"
            );
        } else {
            assert_eq!(held, 0.0, "operator {which} should carry no feedback");
        }
    }
    // Where no operator has feedback, the named operator starts at a modest default, because the
    // ten algorithms that differ only in feedback placement sound identical with feedback at zero.
    let mut fresh = Setting::default();
    fresh.pick_classic_algorithm(1);
    for which in 1..=6u8 {
        let held = fresh.voice_in_hand().operators[usize::from(which - 1)]
            .feedback
            .get();
        if which == 6 {
            assert!(
                (held - 0.12).abs() < 1e-15,
                "with nothing set, the named operator should start at the default, and holds \
                 {held}"
            );
        } else {
            assert_eq!(held, 0.0, "operator {which} should carry no feedback");
        }
    }

    // Waveforms, envelopes, frequencies and levels stay exactly as the player had them. All six
    // are brought in first, because an absent operator legitimately joins at its opening
    // settings: only what the player already had is guaranteed unchanged.
    let mut state = Setting::default();
    state.pick_classic_algorithm(1);
    state.set_feedback_amount(op(1), 0.2);
    let before = state.patch().operators;
    state.pick_classic_algorithm(32); // no connections, everything heard, feedback on 6
    for (which, (was, now)) in before
        .iter()
        .zip(state.patch().operators.iter())
        .enumerate()
    {
        assert_eq!(
            was.controls,
            now.controls,
            "operator {} changed shape",
            which + 1
        );
        assert_eq!(
            was.envelope,
            now.envelope,
            "operator {} changed envelope",
            which + 1
        );
        assert!(
            was.tuning == now.tuning && (was.level.get() - now.level.get()).abs() < 1e-15,
            "operator {} changed pitch or level",
            which + 1
        );
    }

    // An algorithm that does not exist is ignored and changes nothing.
    let before = state.patch().algorithm;
    state.pick_classic_algorithm(33);
    assert_eq!(
        before,
        state.patch().algorithm,
        "asking for algorithm 33 should change nothing"
    );
}

/// The instrument opens on one audible carrier, operator 1, with no connections and no other
/// carrier, so nothing sounds that the screen does not show.
#[test]
fn it_opens_on_one_operator_and_nothing_hidden() {
    let state = Setting::default();
    let sound = state.voice_in_hand();

    for from in Operator::ALL.map(Operator::get) {
        for to in Operator::ALL.map(Operator::get) {
            assert!(
                !sound.algorithm.modulates(op(from), op(to)),
                "operator {from} disturbs operator {to} before anyone has wired anything: a \
                 hidden operator"
            );
        }
    }
    assert!(
        sound.algorithm.is_carrier(op(1)) && sound.operators[0].level.get() > 0.0,
        "the instrument should open on something audible"
    );
    for which in Operator::ALL.map(Operator::get).into_iter().skip(1) {
        assert!(
            !sound.algorithm.is_carrier(op(which)),
            "operator {which} is heard before anyone asked for it"
        );
    }
}

/// The instrument opens with one operator, present and already a carrier, and only that operator is
/// drawn.
#[test]
fn the_instrument_opens_with_one_operator_present_and_a_carrier() {
    let mut state = Setting::default();

    assert_eq!(
        state.patch().present,
        [true, false, false, false, false, false],
        "the instrument must open with exactly one operator present"
    );
    assert!(
        state.patch().algorithm.is_carrier(op(1)),
        "the operator it opens with must be a carrier, or the first key press makes no sound"
    );

    // Only that one is drawn.
    let picture = state.view(None).algorithm.algorithm;
    assert!(
        picture.contains(r#"data-op="1""#),
        "operator 1 must be drawn"
    );
    for absent in Operator::ALL.map(Operator::get).into_iter().skip(1) {
        assert!(
            !picture.contains(&format!(r#"data-op="{absent}""#)),
            "operator {absent} is not present and must not be drawn"
        );
    }
}

/// The four operator actions behave as `CMP.UI.ALGORITHM` specifies.
///
/// The plus adds an operator as a carrier; Remove takes an operator and its connections with it;
/// the last one cannot be removed; Reset resets settings and not connections; Clone copies the
/// settings into a free operator as a pure carrier.
///
/// Driven through the methods the commands call, not through the state beside them, since a test
/// of a method the command does not call can pass while the command is broken.
///
/// Long because the four actions are driven one after another on one instrument, each from the
/// state the one before left, as a player meets them.
#[test]
fn the_four_operator_actions_do_what_they_say() {
    let mut state = Setting::default();

    // The last operator cannot be removed, and the refusal says so.
    let refusal = told(state.remove_operator(op(1)));
    assert!(
        refusal.is_some_and(|said| said.contains("last operator")),
        "removing the only operator must be refused, in words"
    );
    assert!(state.patch().present[0], "and must change nothing");

    // The plus adds the lowest free operator, as a carrier, and selects it.
    state.add_operator();
    assert!(state.patch().present[1], "the plus must add operator 2");
    assert!(
        state.patch().algorithm.is_carrier(op(2)),
        "a newly added operator must be a carrier"
    );
    assert_eq!(
        state.selected,
        op(2),
        "the new operator must be the one in hand"
    );
    assert!(
        state
            .view(None)
            .algorithm
            .algorithm
            .contains(r#"data-op="2""#),
        "an added operator must be drawn"
    );

    // Connect it, then check that Reset leaves the connection alone.
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(2), op(1))
        .expect("a single connection closes no loop");
    state.patch_mut().operators[1].tuning =
        Tuning::from_ratio(FrequencyRatio::new(3.5).expect("a positive ratio"));
    state.reset_operator(op(2));
    assert!(
        (state.patch().operators[1]
            .tuning
            .ratio()
            .expect("it follows the note")
            .get()
            - 1.0)
            .abs()
            < 1e-12,
        "Reset must put the operator's own settings back"
    );
    assert!(
        state.patch().algorithm.modulates(op(2), op(1)),
        "Reset must leave the wires alone"
    );

    // Clone copies the settings into a free operator, as a pure carrier.
    state.patch_mut().operators[1].tuning =
        Tuning::from_ratio(FrequencyRatio::new(2.5).expect("a positive ratio"));
    assert_eq!(
        told(state.clone_operator(op(2))),
        None,
        "cloning must not be refused"
    );
    let copy = state.selected;
    assert_eq!(copy, op(3), "the copy must go to the lowest free operator");
    assert!(
        (state.patch().operators[2]
            .tuning
            .ratio()
            .expect("it follows the note")
            .get()
            - 2.5)
            .abs()
            < 1e-12,
        "the copy must carry the settings it was copied from"
    );
    assert!(
        state.patch().algorithm.is_carrier(op(3)),
        "the copy must be heard"
    );
    for other in Operator::ALL.map(Operator::get) {
        assert!(
            !state.patch().algorithm.modulates(op(3), op(other))
                && !state.patch().algorithm.modulates(op(other), op(3)),
            "the copy must be a pure carrier: wired to nothing in either direction"
        );
    }

    // Remove takes the operator and every connection with it.
    assert_eq!(
        told(state.remove_operator(op(2))),
        None,
        "removing must not be refused"
    );
    assert!(!state.patch().present[1], "operator 2 must be gone");
    assert!(
        !state.patch().algorithm.modulates(op(2), op(1)),
        "removing an operator must take every wire out of it"
    );
    let picture = state.view(None).algorithm.algorithm;
    assert!(
        !picture.contains(r#"data-op="2""#) && !picture.contains(r#"data-modulates="2-1""#),
        "a removed operator, and its wires, must leave the picture"
    );
    assert!(
        state.patch().present[state.selected.index()],
        "whatever is left in hand after a removal must be an operator that is still there"
    );
}

/// An operator that is not present cannot be connected to one that is.
///
/// Not reachable from the screen, because an absent operator has no box to drag from or onto. It is
/// reachable from the command, and a connection to an operator not drawn is the one state the
/// drawing could not explain, so it is refused with a message rather than assumed not to happen.
#[test]
fn an_operator_that_is_not_present_cannot_be_wired() {
    let mut state = Setting::default();
    assert!(!state.patch().present[1], "operator 2 must start absent");
    let before = state.patch().algorithm;

    let said = told(state.connect_operators(op(2), op(1)));
    assert!(
        said.is_some_and(|words| words.contains("not in this patch")),
        "wiring an absent operator must be refused, in words"
    );
    assert_eq!(
        state.patch().algorithm,
        before,
        "a refused wiring must change nothing"
    );

    // Once it is present, the same call works.
    state.add_operator();
    assert_eq!(
        told(state.connect_operators(op(2), op(1))),
        None,
        "it must work once added"
    );
    assert!(state.patch().algorithm.modulates(op(2), op(1)));
}

/// Removing an operator from the middle of a chain joins the chain back up, so no operator is left
/// present, silent and modulating nothing.
///
/// Two rules, the second applying only where the first cannot. What modulated the removed operator
/// is connected to what it modulated; where it modulated nothing, being a carrier, what modulated
/// it becomes a carrier instead, so the patch does not fall silent with an unexplained box on
/// screen.
#[test]
fn removing_an_operator_from_a_chain_leaves_no_orphan() {
    /// The present operators that neither modulate anything nor are carriers: empty when every
    /// present operator does one or the other.
    fn nothing_is_orphaned(state: &Setting) -> Vec<u8> {
        Operator::ALL
            .map(Operator::get)
            .into_iter()
            .filter(|which| state.patch().present[usize::from(which - 1)])
            .filter(|which| {
                let me = op(*which);
                let modulates_something = Operator::ALL
                    .map(Operator::get)
                    .into_iter()
                    .any(|other| state.patch().algorithm.modulates(me, op(other)));
                !modulates_something && !state.patch().algorithm.is_carrier(me)
            })
            .collect()
    }

    // Three in a chain: 3 modulates 2, which modulates 1, the carrier.
    let mut state = Setting::default();
    state.add_operator();
    state.add_operator();
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(2), op(1))
        .expect("a chain closes no loop")
        .connect(op(3), op(2))
        .expect("a chain closes no loop")
        .set_carrier(op(2), false)
        .set_carrier(op(3), false);
    assert!(
        nothing_is_orphaned(&state).is_empty(),
        "the fixture starts sound"
    );

    // Remove the middle one: the chain must join back up as 3 modulating 1.
    assert_eq!(
        told(state.remove_operator(op(2))),
        None,
        "removing must not be refused"
    );
    assert!(
        state.patch().algorithm.modulates(op(3), op(1)),
        "removing the middle of a chain must join what fed it to what it fed"
    );
    assert_eq!(
        nothing_is_orphaned(&state),
        Vec::<u8>::new(),
        "removing the middle of a chain left an operator present, silent and feeding nothing"
    );

    // Then remove the carrier. There is nothing to connect operator 3 to, so it must become a
    // carrier rather than be left silent.
    assert_eq!(
        told(state.remove_operator(op(1))),
        None,
        "removing must not be refused"
    );
    assert!(
        state.patch().algorithm.is_carrier(op(3)),
        "removing the operator at the foot of a chain must leave what fed it heard, or the \
         instrument plays nothing at all"
    );
    assert_eq!(
        nothing_is_orphaned(&state),
        Vec::<u8>::new(),
        "removing the foot of a chain left an orphan"
    );

    // Two modulators on one carrier: removing the carrier must make both carriers.
    let mut state = Setting::default();
    state.add_operator();
    state.add_operator();
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(2), op(1))
        .expect("closes no loop")
        .connect(op(3), op(1))
        .expect("closes no loop")
        .set_carrier(op(2), false)
        .set_carrier(op(3), false);
    assert_eq!(told(state.remove_operator(op(1))), None);
    assert!(
        state.patch().algorithm.is_carrier(op(2)) && state.patch().algorithm.is_carrier(op(3)),
        "both modulators must be heard once what they modulated is gone"
    );
    assert_eq!(nothing_is_orphaned(&state), Vec::<u8>::new());
}

/// Selecting several operators changes nothing about the patch, asserted bit for bit.
///
/// Selecting several operators changes only the selection shown until a control is moved.
/// Compared by bits rather than within a tolerance, because "nothing changed" is the claim and a
/// tolerance would weaken it.
#[test]
fn picking_several_parts_leaves_the_patch_alone() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    // Give the six operators clearly different waveforms and envelopes, so that a stray copy would
    // show rather than be hidden by everything already matching.
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].controls = raw_controls([
            0.1 * count_to_f64(place),
            0.9 - 0.1 * count_to_f64(place),
            0.3,
            0.5,
        ]);
        state.patch_mut().operators[place].envelope = envelope::set(
            &state.patch().operators[place].envelope,
            envelope::Part::ALL[0],
            0.2 + 0.1 * count_to_f64(place),
        );
    }
    let before = state.voice_in_hand();

    state.also[1] = true;
    state.also[2] = true;
    state.also[4] = true;
    let after = state.voice_in_hand();

    for place in 0..OPERATORS {
        assert_eq!(
            before.operators[place].controls,
            after.operators[place].controls,
            "picking changed operator {}'s waveform",
            place + 1
        );
        assert_eq!(
            before.operators[place].envelope,
            after.operators[place].envelope,
            "picking changed operator {}'s envelope",
            place + 1
        );
    }
    // The screen shows which operators are selected, the only thing that did change.
    let view = state.view(None);
    assert_eq!(
        view.algorithm.picked,
        vec![true, true, true, false, true, false]
    );
    assert!(
        !view.algorithm.can_clone,
        "copying is not offered while several are picked"
    );
    // And a copy asked for anyway is refused, with the reason, and changes nothing.
    let before = *state.patch();
    assert_eq!(
        told(state.clone_operator(op(1))).as_deref(),
        Some("Clone op works on one operator at a time. Select a single operator first."),
        "a copy asked for while several are picked must be refused"
    );
    assert_eq!(*state.patch(), before, "a refused copy changes nothing");
}

/// Reset and Remove act on the whole selection, and Remove never leaves the patch silent.
///
/// `ST.VOICE.03` criteria 5, 6 and 7. By criterion 7, a removal that would leave no operators keeps
/// one, at its opening settings, and says so.
#[test]
fn reset_and_remove_act_on_the_whole_picking() {
    // Reset: three of six selected; the other three keep what they had.
    let mut state = Setting::default();
    with_every_operator(&mut state);
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].level =
            Level::new(0.11 * (count_to_f64(place) + 1.0)).expect("a level from 0.11 to 0.66");
    }
    let opening = super::super::opening::opening_operator().level.get();
    state.also[1] = true;
    state.also[3] = true;
    state.reset_picking();
    for place in [0usize, 1, 3] {
        assert!(
            (state.patch().operators[place].level.get() - opening).abs() < f64::EPSILON,
            "operator {} was picked and was not put back",
            place + 1
        );
    }
    for place in [2usize, 4, 5] {
        assert!(
            (state.patch().operators[place].level.get() - 0.11 * (count_to_f64(place) + 1.0)).abs()
                < 1e-12,
            "operator {} was not picked and was put back anyway",
            place + 1
        );
    }

    // Remove some: only the selected ones go.
    let mut state = Setting::default();
    with_every_operator(&mut state);
    state.also[2] = true;
    state.also[5] = true;
    let _ = state.remove_picking();
    assert_eq!(
        state.patch().present,
        [false, true, false, true, true, false],
        "Remove took out the wrong parts"
    );
    assert!(
        state.patch().present[state.selected.index()],
        "the operator left in hand must be one that is still there"
    );
    assert!(
        state.also.iter().all(|picked| !*picked),
        "the picking must be empty once its parts are gone"
    );

    // Remove all: one operator remains, at its opening settings, and it is a carrier.
    let mut state = Setting::default();
    with_every_operator(&mut state);
    for place in 0..OPERATORS {
        state.also[place] = true;
        state.patch_mut().operators[place].level = Level::new(0.5).expect("half is a level");
    }
    let said = told(state.remove_picking());
    assert_eq!(
        state.patch().present.iter().filter(|here| **here).count(),
        1,
        "removing every operator must leave exactly one"
    );
    let left = state
        .patch()
        .present
        .iter()
        .position(|here| *here)
        .expect("one is left");
    assert_eq!(
        state.patch().operators[left],
        super::super::opening::opening_operator(),
        "the operator left behind must be at its opening settings"
    );
    assert!(
        state
            .voice_in_hand()
            .algorithm
            .is_carrier(Operator::ALL[left]),
        "the operator left behind must be heard, or pressing a key makes no sound"
    );
    assert!(
        said.is_some_and(|words| words.contains("opening settings")),
        "the person must be told why an operator is still there"
    );
}
