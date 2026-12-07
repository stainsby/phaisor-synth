//! The settings that belong to the whole instrument rather than to one operator.
//!
//! Capability `CAP.UI.PERFORMANCE.INSTRUMENT`, and two functions of `CAP.UI.SETUP.CUTOFF`: the
//! note cutoff settings in the cog menu, which are whole-instrument settings of the same shape and
//! follow every rule below.
//!
//! This holds the values behind the whole-instrument controls and the rules for moving them: which
//! control moves which setting, and how far each may go. It knows nothing of a pointer or a window,
//! so all of it is tested without a display.
//!
//! The ranges live here and not on the page. Most are the DX7's own, 0 to 99 and 0 to 7, and a
//! second copy on the page could disagree with this one. The page is told each dial's maximum and
//! every reading; it never carries a number the instrument owns. These ranges are structural, not
//! tolerances: no measurement could change one.
//!
//! Two rules hold for every setter here:
//!
//! - A value from the screen is an `f64` and may be anything, NaN included: the page works in
//!   fractions of a control's travel and arrives here having multiplied by a range. It is rounded
//!   to the nearest setting and held inside the range, once, rather than refused; a dial dragged
//!   past its end gives the value at that end, which is ordinary control behaviour.
//! - An index naming a setting that does not exist changes nothing, rather than falling back to one
//!   that does: a screen asking for something that is not there is a fault in the screen, and
//!   silently changing the patch is a worse answer than changing nothing.

use crate::convert::count_to_f64;
use crate::envelope::{self, Part};
use crate::graph::{Ending, Frame};
use crate::steps::whole_step;
use phaisor_engine::lfo::pitch_envelope::{self, PitchEnvelope};
use phaisor_engine::lfo::{Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity};
use phaisor_engine::op::Key;
use phaisor_io::notes::{Glide, GlideMode, GlideTime};
use phaisor_io::perform::{BendRange, BendStep, ModRange, Performance, Tune};
use phaisor_io::sound::{Cutoff, ReleaseCurve};

#[cfg(test)]
mod tests;

/// Which of the LFO's five dial parameters a control is moving.
///
/// Five, in the order the pane shows them. The waveform and Key sync are the LFO's other two
/// parameters; they are buttons, chosen rather than turned, so they are not here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LfoPart {
    /// LFO rate (Rate on screen).
    Rate,
    /// LFO delay: the time from the first note of a phrase before the LFO comes in (Delay).
    Delay,
    /// Pitch modulation depth (Pitch).
    PitchDepth,
    /// Pitch modulation sensitivity (Pitch sens).
    ///
    /// A dial of its own, because the engine scales pitch modulation by the depth and the
    /// sensitivity together and a new patch opens with the sensitivity at 0: without it, the Pitch
    /// dial alone would do nothing.
    PitchSensitivity,
    /// Amplitude modulation depth (Level).
    AmpDepth,
}

impl LfoPart {
    /// The five, in the order the pane shows them.
    pub(crate) const ALL: [Self; 5] = [
        Self::Rate,
        Self::Delay,
        Self::PitchDepth,
        Self::PitchSensitivity,
        Self::AmpDepth,
    ];

    /// The parameter's maximum, read from the type that holds it.
    #[must_use]
    pub(crate) const fn top(self) -> u8 {
        match self {
            Self::Rate => LfoRate::FASTEST.get(),
            Self::Delay => LfoDelay::LONGEST.get(),
            Self::PitchDepth | Self::AmpDepth => LfoDepth::LARGEST.get(),
            Self::PitchSensitivity => PitchSensitivity::STRONGEST.get(),
        }
    }

    /// The parameter's current value.
    #[must_use]
    pub(crate) const fn at(self, lfo: Lfo) -> u8 {
        match self {
            Self::Rate => lfo.rate.get(),
            Self::Delay => lfo.delay.get(),
            Self::PitchDepth => lfo.pitch_depth.get(),
            Self::PitchSensitivity => lfo.pitch_sensitivity.get(),
            Self::AmpDepth => lfo.amp_depth.get(),
        }
    }
}

/// The LFO with one parameter set from a dial.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_lfo(lfo: Lfo, part: LfoPart, value: f64) -> Lfo {
    // Each type's range starts at nought and ends at the top `LfoPart::top` reads from it.
    const HELD: &str = "a value held inside the type's own range is a real setting";
    let setting = whole_step(value, 0..=part.top(), 0);
    let mut moved = lfo;
    match part {
        LfoPart::Rate => moved.rate = LfoRate::new(setting).expect(HELD),
        LfoPart::Delay => moved.delay = LfoDelay::new(setting).expect(HELD),
        LfoPart::PitchDepth => moved.pitch_depth = LfoDepth::new(setting).expect(HELD),
        LfoPart::PitchSensitivity => {
            moved.pitch_sensitivity = PitchSensitivity::new(setting).expect(HELD);
        }
        LfoPart::AmpDepth => moved.amp_depth = LfoDepth::new(setting).expect(HELD),
    }
    moved
}

/// What each of the LFO's six waveforms is called on the screen, in the engine's own order.
///
/// The DX7's and Dexed's names. Display only: a saved patch writes the engine's own word for the
/// waveform (`LfoWaveform::name`).
#[must_use]
pub(crate) fn lfo_shape_names() -> Vec<String> {
    LfoWaveform::ALL
        .iter()
        .map(|shape| {
            match shape {
                LfoWaveform::Triangle => "Triangle",
                LfoWaveform::SawtoothDown => "Saw down",
                LfoWaveform::SawtoothUp => "Saw up",
                LfoWaveform::Square => "Square",
                LfoWaveform::Sine => "Sine",
                LfoWaveform::Random => "S&H",
            }
            .to_owned()
        })
        .collect()
}

/// The LFO with one of its six waveforms, named by its index in the engine's own list. An index
/// beyond the six leaves the waveform where it was.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_shape(lfo: Lfo, which: usize) -> Lfo {
    let mut moved = lfo;
    if let Some(shape) = LfoWaveform::ALL.get(which) {
        moved.waveform = *shape;
    }
    moved
}

/// Key sync: on, the LFO restarts at the first note of a phrase; off, it runs freely.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) const fn set_sync(lfo: Lfo, restarts: bool) -> Lfo {
    let mut moved = lfo;
    moved.key_sync = restarts;
    moved
}

/// Where one of the pitch envelope's eight parameters stands: a stage's rate, or the level it moves
/// the pitch to.
///
/// The parameters are numbered as an operator's envelope's are ([`Part::ALL`]), the four rates and
/// then the four levels. The pane draws the levels above the rates; the numbering is the
/// instrument's and the drawing order is the screen's, and reading one as the other puts a loaded
/// patch's handles in the wrong place. A level here is a pitch, not an amplitude.
#[must_use]
pub(crate) fn pitch_envelope_at(envelope: PitchEnvelope, part: Part) -> u8 {
    match part {
        Part::Rate(stage) => envelope.rates()[stage.index()],
        Part::Level(stage) => envelope.levels()[stage.index()],
    }
}

/// The maximum of each of the pitch envelope's eight parameters.
pub(crate) const PITCH_ENVELOPE_TOP: u8 = pitch_envelope::LARGEST;

/// The pitch envelope level that applies no pitch shift.
///
/// 50, the middle of the travel rather than an end. A level below it shifts the pitch down and one
/// above shifts it up, which is why the pane fills these four rings from their middle, as it does
/// the detune ring.
pub(crate) const PITCH_ENVELOPE_RESTING: u8 = pitch_envelope::RESTING_LEVEL;

/// The pitch envelope with one parameter set from a dial.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_pitch_envelope_part(
    envelope: PitchEnvelope,
    part: Part,
    value: f64,
) -> PitchEnvelope {
    let setting = whole_step(value, 0..=PITCH_ENVELOPE_TOP, 0);
    let (mut rates, mut levels) = (envelope.rates(), envelope.levels());
    match part {
        Part::Rate(stage) => rates[stage.index()] = setting,
        Part::Level(stage) => levels[stage.index()] = setting,
    }
    PitchEnvelope::new(rates, levels)
        .expect("each value is the envelope's own or a setting held inside 0 to its largest")
}

/// The smallest range the pitch envelope graph spans, in octaves either side of the note's pitch.
///
/// A graph scaled to whatever the envelope reaches would make a shift of a twentieth of a semitone
/// look like a sweep across the keyboard. So the box never shows less than this either way, and an
/// envelope that moves further gets the room it needs. A quarter of an octave is three semitones,
/// about the smallest movement a player would call a pitch sweep.
pub(crate) const PITCH_ENVELOPE_LEAST_OCTAVES: f64 = 0.25;

/// The pitch envelope as a line: the pitch shift it applies, moment by moment.
///
/// Asked of the engine at every point rather than worked out here, the rule the amplitude
/// envelope's drawing follows: an approximation of the shape would look right and be wrong.
///
/// Zero shift is always the middle line, and the range is symmetric around it however lopsided the
/// envelope is. An asymmetric range would put "no shift" in a different place for every patch, and
/// the zero line is the one thing the player must be able to find at a glance.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
/// uses: CAP.ENGINE.LFO.SWOOP
#[must_use]
pub(crate) fn draw_pitch_envelope(envelope: PitchEnvelope, width: f64, height: f64) -> String {
    use phaisor_engine::lfo::pitch_envelope::PreparedPitchEnvelope;
    use phaisor_engine::op::Moment;

    let frame = Frame::inside(width, height);

    // Key up is placed where the three key-down segments finish, so the fourth segment is in the
    // picture rather than off its end, as in the amplitude envelope's drawing.
    let held = PreparedPitchEnvelope::of(&envelope, None);
    let release = held.settles_at();
    let released_moment =
        Moment::new(release).expect("a sum of segment lengths, none negative, is not negative");
    let prepared = PreparedPitchEnvelope::of(&envelope, Some(released_moment));

    // The fourth segment takes at most as long as the three before it, so the picture runs to twice
    // the key-down time, enough to show the release reaching its level.
    let length = if release > 0.0 { release * 2.0 } else { 1.0 };
    let at_of = |step: usize| length * (count_to_f64(step) / count_to_f64(envelope::POINTS - 1));
    let octaves_at = |at: f64| {
        prepared
            .octaves(Moment::new(at).expect("a moment within a positive length is not negative"))
    };

    let reach = (0..envelope::POINTS)
        .map(|step| octaves_at(at_of(step)).abs())
        .fold(PITCH_ENVELOPE_LEAST_OCTAVES, f64::max);
    // The amplitude envelope's logarithmic time axis, from the same function, so that a moment is
    // at the same position in both graphs, which are drawn one above the other.
    let across = |at: f64| frame.across(crate::envelope::along(at, length));

    let mut svg = frame.open("envelope");
    svg.push_str(&crate::envelope::time_axis(length, &frame));
    // Zero shift, so a line above it reads as sharp and below it as flat.
    frame.resting_line(&mut svg);
    // Key up, marked as the amplitude envelope marks it, unless there is nothing to mark. An
    // envelope that applies no shift settles the instant the note begins, so the mark would land on
    // the left-hand edge of the box and read as a stray line rather than as a moment.
    if release > 0.0 {
        svg.push_str(&crate::envelope::key_up_mark(across(release), &frame));
    }
    // The line runs on to the right-hand edge, flat at the level the shape settles to, where the
    // pitch stays until the note ends: the axis always shows at least ten seconds, so a shorter
    // shape would otherwise stop part-way across.
    frame.line(
        &mut svg,
        "pitch-envelope-line",
        (0..envelope::POINTS)
            .map(at_of)
            .map(|at| (across(at), frame.either_way(octaves_at(at) / reach))),
        Ending::HeldToEdge,
    );
    svg.push_str("</svg>");
    svg
}

/// A transposition of so many semitones, in a musician's words.
///
/// `ST.PATCH.03` criterion 4: the pane shows what the setting means, "1 octave down" beside the
/// dial's "-12". Octaves and semitones, because that is how a transposition is heard.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn shift_reads(semitones: i8) -> String {
    if semitones == 0 {
        return "no shift".to_owned();
    }
    let direction = if semitones > 0 { "up" } else { "down" };
    // Widened first, so that `abs` cannot overflow at `i8::MIN`.
    let size = i16::from(semitones).abs();
    let octaves = size / 12;
    let left = size % 12;
    let plural = |count: i16, one: &str| {
        if count == 1 {
            format!("1 {one}")
        } else {
            format!("{count} {one}s")
        }
    };
    match (octaves, left) {
        (0, _) => format!("{} {direction}", plural(left, "semitone")),
        (_, 0) => format!("{} {direction}", plural(octaves, "octave")),
        _ => format!(
            "{} and {} {direction}",
            plural(octaves, "octave"),
            plural(left, "semitone")
        ),
    }
}

// ----------------------------------------------------------------------- performance controls

/// Which of the performance settings a control is moving.
///
/// Four dial settings, in the order the pane shows them. The mod wheel's destinations are three
/// switches rather than a dial, so they are not here; they are set by [`point_the_mod_wheel`]
/// below, as the LFO waveform is set by [`set_shape`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PerformPart {
    /// Master tuning: the whole instrument's offset from concert pitch, in cents.
    Tune,
    /// Pitch bend range, in semitones each way.
    BendRange,
    /// Pitch bend step: the size of each step the bend moves in. 0 is continuous.
    BendStep,
    /// Mod wheel range: how much of the mod wheel's travel reaches its destinations.
    ModRange,
}

impl PerformPart {
    /// The four, in the order the pane shows them.
    pub(crate) const ALL: [Self; 4] = [Self::Tune, Self::BendRange, Self::BendStep, Self::ModRange];

    /// Where this setting stands in `performance`.
    #[must_use]
    pub(crate) fn at(self, performance: &Performance) -> f64 {
        match self {
            Self::Tune => f64::from(performance.tune.get()),
            Self::BendRange => f64::from(performance.bend_range.get()),
            Self::BendStep => f64::from(performance.bend_step.get()),
            Self::ModRange => f64::from(performance.mod_range.get()),
        }
    }

    /// The least this setting can be. The tuning runs either side of concert pitch; the other three
    /// start at 0.
    #[must_use]
    pub(crate) fn lowest(self) -> f64 {
        match self {
            Self::Tune => f64::from(-Tune::FURTHEST),
            Self::BendRange | Self::BendStep | Self::ModRange => 0.0,
        }
    }

    /// The most this setting can be.
    #[must_use]
    pub(crate) fn highest(self) -> f64 {
        match self {
            Self::Tune => f64::from(Tune::FURTHEST),
            Self::BendRange => f64::from(BendRange::WIDEST.get()),
            Self::BendStep => f64::from(BendStep::LARGEST.get()),
            Self::ModRange => f64::from(ModRange::WHOLE.get()),
        }
    }
}

/// One of the mod wheel's three destinations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModDestination {
    /// The LFO's pitch modulation, which the wheel brings in.
    Pitch,
    /// The LFO's amplitude modulation, which the wheel brings in.
    Amp,
    /// The volume, which the wheel sets directly.
    Volume,
}

impl ModDestination {
    /// The three, in the order the pane shows them and the page numbers them.
    pub(crate) const ALL: [Self; 3] = [Self::Pitch, Self::Amp, Self::Volume];

    /// What the destination is called on the pane.
    ///
    /// For the first two the wheel adds no modulation of its own but brings in the LFO's pitch and
    /// amplitude modulation, so the names say what it brings in.
    #[must_use]
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Pitch => "LFO Pitch",
            Self::Amp => "LFO Level",
            Self::Volume => "Volume",
        }
    }

    /// Whether the mod wheel is assigned to this destination.
    #[must_use]
    pub(crate) const fn pointed_at(self, performance: &Performance) -> bool {
        match self {
            Self::Pitch => performance.mod_assign.pitch,
            Self::Amp => performance.mod_assign.amp,
            Self::Volume => performance.mod_assign.volume,
        }
    }
}

/// Move one performance setting, leaving the other three alone. NaN sets the opening value.
///
/// Each range is read from the type that owns it, never written again here.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_performance(
    performance: &Performance,
    part: PerformPart,
    value: f64,
) -> Performance {
    let whole = |most: u8, opens: u8| whole_step(value, 0..=most, opens);
    let mut moved = *performance;
    match part {
        PerformPart::Tune => {
            let furthest = Tune::FURTHEST;
            moved.tune = Tune::new(whole_step(value, -furthest..=furthest, Tune::CONCERT.get()))
                .expect("a value held inside the range is a real setting");
        }
        PerformPart::BendRange => {
            moved.bend_range =
                BendRange::new(whole(BendRange::WIDEST.get(), BendRange::OPENS_AT.get()))
                    .expect("a value held inside the range is a real setting");
        }
        PerformPart::BendStep => {
            moved.bend_step = BendStep::new(whole(BendStep::LARGEST.get(), BendStep::SMOOTH.get()))
                .expect("a value held inside the range is a real setting");
        }
        PerformPart::ModRange => {
            moved.mod_range = ModRange::new(whole(ModRange::WHOLE.get(), ModRange::WHOLE.get()))
                .expect("a value held inside the range is a real setting");
        }
    }
    moved
}

/// Route the mod wheel to one of its three destinations, or remove it from that one.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) const fn point_the_mod_wheel(
    performance: &Performance,
    destination: ModDestination,
    on: bool,
) -> Performance {
    let mut moved = *performance;
    match destination {
        ModDestination::Pitch => moved.mod_assign.pitch = on,
        ModDestination::Amp => moved.mod_assign.amp = on,
        ModDestination::Volume => moved.mod_assign.volume = on,
    }
    moved
}

/// A tuning of so many cents, in a player's words.
///
/// `ST.PLAY.11` requires the control to read in cents, with the middle of its travel at concert
/// pitch.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn tuning_reads(tune: Tune) -> String {
    match tune.get() {
        0 => "concert pitch".to_owned(),
        cents if cents > 0 => format!("{cents} cents sharp"),
        cents => format!("{} cents flat", -cents),
    }
}

/// The frequency of A the instrument is tuned to, in Hz, as a reading: Concert tuning in the cog
/// menu. The setting itself is in cents either side of concert pitch, so the frequency is
/// 440 × 2^(cents / 1200).
#[must_use]
pub(crate) fn tuning_in_hertz(tune: Tune) -> String {
    let hertz = CONCERT_A * 2.0_f64.powf(f64::from(tune.get()) / CENTS_IN_AN_OCTAVE);
    format!("{hertz:.1} Hz")
}

/// The frequency of A at concert pitch, in Hz.
const CONCERT_A: f64 = 440.0;

/// How many cents make an octave.
const CENTS_IN_AN_OCTAVE: f64 = 1_200.0;

/// The tuning nearest a frequency of A typed in Hz: the reverse of [`tuning_in_hertz`], so that a
/// reading typed back is the setting it was read from, `ST.SCREEN.04` criterion 2.
///
/// The frequency becomes cents from concert pitch, 1,200 × log2(hertz / 440), which are then
/// rounded and held inside the range as [`set_performance`] does for the dial. A frequency below
/// the range, zero and negative included, gives the bottom of the range; NaN gives concert pitch.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn tune_to_hertz(performance: &Performance, hertz: f64) -> Performance {
    let hertz = if hertz < 0.0 { 0.0 } else { hertz };
    let cents = CENTS_IN_AN_OCTAVE * (hertz / CONCERT_A).log2();
    set_performance(performance, PerformPart::Tune, cents)
}

/// The portamento control's five choices, each a glide mode and whether it steps through the notes
/// between, in the order the control offers them.
///
/// One list rather than a switch and two settings, because each combination is something a player
/// chooses outright: whether to glide at all, whether on every note or only where notes overlap,
/// and whether the glide is continuous through the pitches between or steps through the notes
/// between. Five entries cover all of them with one control instead of three.
///
/// The names are the standard musical terms. Portamento is a continuous glide through the pitches
/// between; glissando steps through the notes between; legato qualifies the two that happen only
/// where one key goes down before the last comes up.
const GLIDE_CHOICES: [(GlideMode, bool, &str); 5] = [
    (GlideMode::Never, false, "Off"),
    (GlideMode::Always, false, "Portamento"),
    (GlideMode::WhenOverlapping, false, "Legato portamento"),
    (GlideMode::Always, true, "Glissando"),
    (GlideMode::WhenOverlapping, true, "Legato glissando"),
];

/// What each glide mode is called on the screen.
#[must_use]
pub(crate) fn glide_names() -> Vec<String> {
    GLIDE_CHOICES
        .iter()
        .map(|(_, _, name)| (*name).to_owned())
        .collect()
}

/// Which glide mode a glide setting is, as an index into the list the control shows.
///
/// Off is one place whatever the glissando switch says, because with glide off it changes nothing,
/// and the settings file can hold glide off with glissando on.
#[must_use]
pub(crate) fn glide_place(glide: Glide) -> usize {
    let glissando = glide.glissando && glide.mode != GlideMode::Never;
    GLIDE_CHOICES
        .iter()
        .position(|(when, stepping, _)| *when == glide.mode && *stepping == glissando)
        .expect("the list holds Off once and every other glide mode with and without glissando")
}

/// The glide time a glide mode is given where the player has not chosen one, as an index into the
/// list of glide times.
///
/// Index 14 of `GlideTime::CHOICES`, 0.1 s: an ordinary portamento, plainly heard, and short enough
/// not to slur a line played at speed. Chosen, not measured.
const TIME_A_GLIDE_IS_GIVEN: usize = 14;

/// Choose the glide mode, by its index in that list. A glide time the player has chosen is left
/// alone, so that turning glide off and on again returns to it.
///
/// Turning glide on while the glide time is still at instant gives it a time, because at instant no
/// glide mode changes a single sample (`ST.PLAY.13`'s eighth criterion), and the control would do
/// nothing when used the obvious way. Only on the change from off to on: filling the time in
/// whenever a mode is chosen would undo a player's own choice of instant the moment they changed
/// from portamento to glissando.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_glide(glide: Glide, which: usize) -> Glide {
    let Some((when, stepping, _)) = GLIDE_CHOICES.get(which) else {
        return glide;
    };
    let switching_on = glide.mode == GlideMode::Never && *when != GlideMode::Never;
    let time = if switching_on && glide.time == GlideTime::INSTANT {
        GlideTime::at(TIME_A_GLIDE_IS_GIVEN)
    } else {
        glide.time
    };
    Glide {
        mode: *when,
        glissando: *stepping,
        time,
    }
}

/// Choose the glide time, by its index in the list of glide times.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_glide_time(glide: Glide, which: usize) -> Glide {
    if which >= GlideTime::CHOICES.len() {
        return glide;
    }
    Glide {
        time: GlideTime::at(which),
        ..glide
    }
}

/// What a glide time on offer, in seconds per octave, is called on the screen.
#[must_use]
pub(crate) fn glide_time_name(seconds: f64) -> String {
    match seconds {
        0.0 => "instant".to_owned(),
        ..1.0 => format!("{} ms/oct", (seconds * 1000.0).round()),
        _ => format!("{seconds} s/oct"),
    }
}

/// The split points the Split slider offers, in order.
///
/// A list of named keys rather than all 128, so that the control cannot be set to something it
/// cannot show: the C and the F of each octave, where a hand falls naturally either side of a
/// split. The player accepts any key; the control, and the settings file that remembers it, are
/// restricted to these ([`split_point_offered`]).
///
/// In key order, because the control is a slider, with a position at each end that switches one
/// split off. Far left is [`UPPER_ONLY`]. Far right is no split point at all, and the lower patch
/// plays the whole keyboard.
const SPLIT_POINTS: [(Option<Key>, &str); 14] = [
    (UPPER_ONLY, "Upper only"),
    (Some(key(24)), "C1"),
    (Some(key(36)), "C2"),
    (Some(key(41)), "F2"),
    (Some(key(48)), "C3"),
    (Some(key(53)), "F3"),
    (Some(key(60)), "C4"),
    (Some(key(65)), "F4"),
    (Some(key(72)), "C5"),
    (Some(key(77)), "F5"),
    (Some(key(84)), "C6"),
    (Some(key(89)), "F6"),
    (Some(key(96)), "C7"),
    (None, "Lower only"),
];

/// The split point at the far left of the Split slider, where a new instrument opens: key 0, below
/// every key a keyboard has, so every key plays the upper patch.
pub(crate) const UPPER_ONLY: Option<Key> = Some(key(0));

/// The key with this number, for the split points above. Evaluated as the program is compiled, so
/// a number outside 0 to 127 stops the build rather than becoming a split point nobody chose.
const fn key(number: u8) -> Key {
    Key::new(number).expect("a key number is 0 to 127")
}

/// What each split point is called on the screen.
#[must_use]
pub(crate) fn split_point_names() -> Vec<String> {
    SPLIT_POINTS
        .iter()
        .map(|(_, name)| (*name).to_owned())
        .collect()
}

/// Whether the Split slider offers this split point.
#[must_use]
pub(crate) fn split_point_offered(split_point: Option<Key>) -> bool {
    SPLIT_POINTS.iter().any(|(key, _)| *key == split_point)
}

/// The keys the Split slider offers between its two ends, in order.
pub(crate) fn split_keys_between_the_ends() -> impl Iterator<Item = Key> {
    SPLIT_POINTS[1..SPLIT_POINTS.len() - 1]
        .iter()
        .filter_map(|(key, _)| *key)
}

/// Which split point a setting is, as an index into the list the slider shows.
///
/// The instrument holds no split point the slider does not offer: it opens at [`UPPER_ONLY`], the
/// slider sets one from the list, and the settings file reads no other ([`split_point_offered`]).
#[must_use]
pub(crate) fn split_point_place(split_point: Option<Key>) -> usize {
    SPLIT_POINTS
        .iter()
        .position(|(key, _)| *key == split_point)
        .expect("the instrument holds only a split point the slider offers")
}

/// Set the split point by its index in that list, or remove the split.
///
/// implements: CAP.UI.PERFORMANCE.INSTRUMENT
#[must_use]
pub(crate) fn set_split_point(split_point: Option<Key>, which: usize) -> Option<Key> {
    SPLIT_POINTS.get(which).map_or(split_point, |(key, _)| *key)
}

/// One of the note cutoff's two switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutoffSwitch {
    /// Note cutoff itself: a released note is ended once it falls far enough below its own peak.
    Cutoff,
    /// Masking: a released note is also ended once it falls far enough below the other notes
    /// sounding.
    Masking,
}

impl CutoffSwitch {
    /// Both, in the order the cog menu lists them and the page numbers them.
    pub(crate) const ALL: [Self; 2] = [Self::Cutoff, Self::Masking];
}

/// Turn one of the note cutoff's two switches on or off.
///
/// implements: CAP.UI.SETUP.CUTOFF
#[must_use]
pub(crate) const fn set_cutoff_on(cutoff: Cutoff, switch: CutoffSwitch, on: bool) -> Cutoff {
    match switch {
        CutoffSwitch::Cutoff => Cutoff { on, ..cutoff },
        CutoffSwitch::Masking => Cutoff { mask: on, ..cutoff },
    }
}

/// One of the note cutoff's five settings that are not switches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CutoffPart {
    /// How far below the note's own peak a released note is ended, in dB.
    Threshold,
    /// How far below the level of everything sounding a released note is ended, in dB.
    MaskingThreshold,
    /// How long the ramp to silence takes, in milliseconds.
    Release,
    /// Which curve the ramp follows, as its place in [`ReleaseCurve::ALL`].
    Curve,
    /// How long a note must stay below the threshold before it is ended, in milliseconds.
    Hold,
}

impl CutoffPart {
    /// The five, in the order the page numbers them.
    pub(crate) const ALL: [Self; 5] = [
        Self::Threshold,
        Self::MaskingThreshold,
        Self::Release,
        Self::Curve,
        Self::Hold,
    ];
}

/// Set one of the note cutoff's five settings that are not switches. Each is held inside its range
/// by `Cutoff::held_in_range`, and a curve placed past the end of [`ReleaseCurve::ALL`] names none,
/// so it changes nothing.
///
/// implements: CAP.UI.SETUP.CUTOFF
#[must_use]
pub(crate) fn set_cutoff(cutoff: Cutoff, part: CutoffPart, value: f64) -> Cutoff {
    let changed = match part {
        CutoffPart::Threshold => Cutoff {
            threshold: value,
            ..cutoff
        },
        CutoffPart::MaskingThreshold => Cutoff {
            masking_threshold: value,
            ..cutoff
        },
        CutoffPart::Release => Cutoff {
            release: value,
            ..cutoff
        },
        CutoffPart::Curve => match ReleaseCurve::ALL.get(place_of(value)) {
            Some(curve) => Cutoff {
                curve: *curve,
                ..cutoff
            },
            None => cutoff,
        },
        CutoffPart::Hold => Cutoff {
            hold: value,
            ..cutoff
        },
    };
    changed.held_in_range()
}

/// A number read as an index into a short list: rounded, and held between 0 and 255, past the end
/// of any short list. NaN gives 0. An index past the end names nothing, and the list's own lookup
/// says what that gives.
fn place_of(value: f64) -> usize {
    usize::from(whole_step(value, 0..=u8::MAX, 0))
}
