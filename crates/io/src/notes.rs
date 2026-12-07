//! Turning MIDI messages into sounding notes. `CMP.IO`'s `CAP.IO.NOTES`.
//!
//! This module knows nothing about audio devices, keyboards or threads. It takes the bytes a
//! keyboard sends and tracks which notes should be sounding, so almost every rule this component
//! obeys can be tested here without hardware.
//!
//! Polyphony is a player setting, [`Polyphony`], from 1 to 128 notes and opening at 16. Room for
//! 128 notes is reserved when the instrument starts; when more keys are held than the setting
//! allows, the oldest note is stolen.

use std::ops::{Index, IndexMut};

use phaisor_engine::op::{Frequency, Key, Velocity};
use phaisor_engine::render::{PitchGlide, SampleRate};

use crate::convert::count_to_f64;

pub use self::glide::{Glide, GlideMode, GlideTime};
pub use self::polyphony::Polyphony;

mod glide;
mod polyphony;

/// The pitch of A4, the A above middle C, in hertz. Every other note is derived from it in
/// twelve-tone equal temperament.
pub const REFERENCE_PITCH: f64 = Frequency::A4.get();

/// The MIDI note number of A4. Note numbers count semitones from the C five octaves below middle
/// C, so 69 is the A above middle C.
pub const REFERENCE_NOTE: u8 = 69;

/// Semitones per octave.
const SEMITONES_PER_OCTAVE: f64 = 12.0;

/// The pitch of a key, in twelve-tone equal temperament.
///
/// Every key gives a finite, positive pitch, so the fallback to A4 is never taken; it is there so
/// that a note-on, which is handled on the audio thread, has no step that can panic.
#[must_use]
pub fn frequency_of(key: Key) -> Frequency {
    let semitones = f64::from(key.get()) - f64::from(REFERENCE_NOTE);
    let cycles_per_second = REFERENCE_PITCH * (semitones / SEMITONES_PER_OCTAVE).exp2();
    Frequency::new(cycles_per_second).unwrap_or(Frequency::A4)
}

/// The velocity of a note-on, as the engine takes it.
///
/// Velocity acts only through each operator's velocity sensitivity, as on the DX7, where a
/// modulator responding to velocity is what makes a higher velocity brighter rather than only
/// louder. There is no velocity-to-level rule for the whole note, so a patch with velocity
/// sensitivity 0 on every operator does not respond to velocity.
///
/// Velocity runs from 1 to 127; a note-on with velocity 0 is a note-off, which [`Message::read`]
/// converts before this is reached.
#[must_use]
pub fn velocity_of(velocity: u8) -> Velocity {
    Velocity::new(velocity.clamp(1, 127)).unwrap_or(Velocity::MAX)
}

/// The control change number of the mod wheel, by the MIDI standard.
pub const MOD_WHEEL: u8 = 1;

/// The control change number of the sustain pedal, by the MIDI standard.
pub const SUSTAIN_PEDAL: u8 = 64;

/// The value at which a continuous sustain pedal reads as down.
///
/// Half-pedalling is not supported; consistent handling of a half-pressed pedal is, which is
/// `ST.PLAY.10`'s sixth criterion. 64 is where the MIDI standard puts the threshold for a switch
/// sent as a continuous value, and where the reference renderer puts it too.
pub const PEDAL_IS_DOWN_AT: u8 = 64;

/// A MIDI message, reduced to the cases this component distinguishes.
///
/// A note is a [`Key`], so no message names a key MIDI cannot send. [`Message::read`] keeps every
/// other value within MIDI's range as well; a message built directly is not checked for those.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// A note-on.
    NoteOn {
        /// The key.
        note: Key,
        /// The velocity, from 1 to 127.
        velocity: u8,
    },
    /// A note-off.
    NoteOff {
        /// The key.
        note: Key,
    },
    /// Pitch bend.
    Bend {
        /// The 14-bit pitch bend value. The centre is [`crate::perform::BEND_CENTRE`].
        position: u16,
    },
    /// The mod wheel.
    Modulation {
        /// The mod wheel value, from 0 to 127.
        position: u8,
    },
    /// The sustain pedal.
    Sustain {
        /// Whether it is now down.
        down: bool,
    },
    /// A message this component does not use: another controller, aftertouch, a clock tick, or
    /// bytes that are not a valid message. Named rather than dropped, so that ignoring a message is
    /// a decision this component makes and not an omission.
    ///
    /// Deliberately ignored, so that an absence can be told from an oversight: the breath and foot
    /// controllers, aftertouch, and every control change other than the mod wheel and the sustain
    /// pedal. `docs/reference/dx7-performance-controls.md` records what each of those would
    /// control if it were ever wanted.
    Ignored,
}

impl Message {
    /// Parses a MIDI message from the bytes a keyboard sent.
    ///
    /// A note-on with velocity 0 is a note-off. Many keyboards send that instead of a note-off,
    /// and treating it as a note-on at zero velocity would leave notes sounding silently forever.
    ///
    /// Five kinds of message are read: note-on, note-off, pitch bend, the mod wheel and the
    /// sustain pedal. Everything else is [`Self::Ignored`].
    ///
    /// implements: CAP.IO.NOTES
    #[must_use]
    pub fn read(bytes: &[u8]) -> Self {
        let [status, first, second, ..] = *bytes else {
            return Self::Ignored;
        };
        // A data byte has its top bit clear. The first is a key wherever it is within seven bits.
        let Some(key) = Key::new(first).filter(|_| second <= 127) else {
            return Self::Ignored;
        };
        match status & 0xF0 {
            0x90 if second > 0 => Self::NoteOn {
                note: key,
                velocity: second,
            },
            0x90 | 0x80 => Self::NoteOff { note: key },
            // Pitch bend is 14 bits, LSB first. Both data bytes are already known to be within
            // seven bits, so the value is within pitch bend's range.
            0xE0 => Self::Bend {
                position: u16::from(first) | (u16::from(second) << 7),
            },
            0xB0 if first == MOD_WHEEL => Self::Modulation { position: second },
            0xB0 if first == SUSTAIN_PEDAL => Self::Sustain {
                down: second >= PEDAL_IS_DOWN_AT,
            },
            _ => Self::Ignored,
        }
    }
}

/// Which side of the split point a note is on.
///
/// Every key below the split point is on the lower split and every key at or above it on the
/// upper; with no split, every note is on the lower split.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Split {
    /// Below the split point, or the whole keyboard where it is not split.
    #[default]
    Lower,
    /// At or above the split point.
    Upper,
}

impl Split {
    /// Both splits, lower first.
    pub(crate) const BOTH: [Self; 2] = [Self::Lower, Self::Upper];
}

/// One value for each split, read by the split it belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct BySplit<T> {
    lower: T,
    upper: T,
}

impl<T> BySplit<T> {
    /// The lower split's value and the upper split's.
    pub(crate) const fn new(lower: T, upper: T) -> Self {
        Self { lower, upper }
    }

    /// The same value for both splits.
    pub(crate) const fn both(value: T) -> Self
    where
        T: Copy,
    {
        Self::new(value, value)
    }

    /// Each split's value, made from the split.
    pub(crate) fn from_fn(mut make: impl FnMut(Split) -> T) -> Self {
        Self::new(make(Split::Lower), make(Split::Upper))
    }

    /// Each split's value, made from the one it has here.
    pub(crate) fn map<U>(self, mut make: impl FnMut(T) -> U) -> BySplit<U> {
        BySplit::new(make(self.lower), make(self.upper))
    }
}

impl<T> Index<Split> for BySplit<T> {
    type Output = T;

    fn index(&self, split: Split) -> &T {
        match split {
            Split::Lower => &self.lower,
            Split::Upper => &self.upper,
        }
    }
}

impl<T> IndexMut<Split> for BySplit<T> {
    fn index_mut(&mut self, split: Split) -> &mut T {
        match split {
            Split::Lower => &mut self.lower,
            Split::Upper => &mut self.upper,
        }
    }
}

/// A sounding note: one whose key is down or held by the sustain pedal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HeldNote {
    /// The key, so a note-off can be matched to it.
    pub(crate) note: Key,
    /// Its pitch.
    pub(crate) pitch: Frequency,
    /// Its velocity.
    pub(crate) velocity: Velocity,
    /// The stream position at which it began, in samples since the stream opened. Every moment
    /// this note is rendered at is an integer number of samples from here, which keeps a note
    /// starting at phase zero and consecutive blocks joining exactly.
    pub(crate) began_at: u64,
    /// This note's serial number, counted from the instrument's start: its identity for as long
    /// as it produces output.
    ///
    /// Not the note number and start position: a key pressed, released and pressed again within
    /// one block gives two notes with the same of both, because every message in a block is
    /// applied at the block's start.
    pub(crate) serial: u64,
    /// The remaining glide offset from this note's own pitch, in octaves.
    ///
    /// 0 means it is at its own pitch, as every note is when nothing is gliding, and multiplying by
    /// `exp2(0.0)` changes no bit.
    ///
    /// The glide is kept here rather than in the block filler, because a note that begins while
    /// another is gliding starts from the pitch that one has reached (`ST.PLAY.13`'s fourth
    /// criterion), and only the note keeper knows what is sounding.
    pub(crate) glide_by: f64,
    /// How much of that offset is removed per sample. 0 where nothing is gliding.
    pub(crate) glide_per_sample: f64,
    /// The stream position of the global LFO's last restart when this note began.
    ///
    /// Carried by the note rather than read from the instrument. The LFO restarts at the first
    /// note of a phrase, decided by whether any note is sounding. A released note is not sounding
    /// by that test but still produces output through its release, so if it read the instrument's
    /// restart, a new phrase would move the LFO phase under it and every operator would jump at
    /// once: an audible click on changing notes.
    ///
    /// Notes of the same phrase all carry the same value, so they read the same LFO phase at the
    /// same moment, which is what a global LFO means. Only a released note from an earlier phrase
    /// differs, and it should: it belongs to that phrase.
    pub(crate) lfo_from: u64,
    /// The phase offset the glide has already added to this note, in seconds.
    ///
    /// This is what makes a glide continuous across a block boundary rather than only smooth
    /// within a block. The glide reaches the engine as a phase offset rather than as a change of
    /// frequency (see `PitchGlide` in `CMP.ENGINE.RENDER`), and a phase offset accumulates. The
    /// engine is handed one block and keeps no state, so the running total is kept here beside the
    /// glide it belongs to.
    pub(crate) glide_owed: f64,
    /// The split this note belongs to.
    ///
    /// Decided at note-on and never afterwards. Moving the split point while notes are sounding
    /// must not interrupt them (`ST.PLAY.15`'s fifth criterion), so a note carries its split rather
    /// than being reassigned each block. With no split every note is on the lower split.
    pub(crate) split: Split,
}

impl HeldNote {
    /// The current glide offset from this note's own pitch, in octaves.
    ///
    /// Clamped, because internally the glide may run past zero: see `travel`, which keeps it for
    /// one block after it arrives so that the decimation filter's look-back still reads where it
    /// was. Only the engine sees that overshoot, through [`Self::as_glide`], because the look-back
    /// needs it; every other reader gets the clamped value from here.
    #[must_use]
    pub(crate) fn offset_now(&self) -> f64 {
        if self.glide_per_sample == 0.0 {
            return self.glide_by;
        }
        if self.glide_by * self.glide_per_sample <= 0.0 {
            0.0
        } else {
            self.glide_by
        }
    }

    /// This note's glide, in the form the engine takes.
    ///
    /// The one place the two representations meet. The note keeper counts a glide in samples,
    /// because a block is counted in samples; the engine counts it in seconds, because a moment is
    /// counted in seconds. Converting in one place means the two cannot drift apart.
    #[must_use]
    pub(crate) fn as_glide(
        &self,
        rate: SampleRate,
        glissando: bool,
        whole: PitchOffset,
        over: f64,
    ) -> PitchGlide {
        PitchGlide {
            remaining: self.glide_by,
            per_second: self.glide_per_sample * rate.get(),
            phase_offset: self.glide_owed,
            offset_from: whole.from,
            offset_to: whole.to,
            ramp_duration: over,
            glissando,
        }
    }
}

/// The instrument-wide pitch offset at each end of a block, in octaves.
///
/// Pitch bend and master tuning, counted as the glide is counted. They reach the note keeper
/// because it carries each note's accumulated phase offset from block to block, and that offset
/// depends on everything that moves the note's pitch, not only its own glide.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct PitchOffset {
    /// The offset at the block's first sample.
    pub(crate) from: f64,
    /// The offset at its last.
    pub(crate) to: f64,
}

impl PitchOffset {
    /// This offset as one note sees it.
    ///
    /// A note that begins inside this block is not ramped. The ramp exists so that a note already
    /// sounding is not stepped, and a note that has just begun has nothing before it to step
    /// from. Ramping it as well would make pitch bend already held when a key goes down sound
    /// different from pitch bend moved as the key goes down, which
    /// `a_control_with_nothing_sounding_is_remembered` asserts must not happen.
    ///
    /// It is one function rather than a rule written twice because both the block filler and the
    /// code that carries a note's running total from block to block apply it, and the two
    /// disagreeing would reintroduce the step at the block boundary this arrangement removes.
    #[must_use]
    pub(crate) const fn as_one_note_sees_it(self, began_at: u64, at: u64) -> Self {
        if began_at < at {
            self
        } else {
            Self {
                from: self.to,
                to: self.to,
            }
        }
    }
}

/// A released note: still rendered while its envelopes run their release.
///
/// The envelopes own the shape of a note's ending, and nothing else scales it. Multiplying the
/// release by a second ramp would make every release shorter than its setting, and
/// `CAP.UI.OPERATOR.ENVELOPE`'s guarantee, that the envelope drawn is the envelope heard, would be
/// false by construction. The three-millisecond guard is therefore a floor on how short a release
/// may be, applied by the player, not a multiplier applied here.
///
/// Where the release is at or below that floor, this is exactly a three-millisecond ramp, so
/// measurements of that ramp still describe it. See the constraints in
/// `docs/specifications/CMP.IO.md`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ReleasedNote {
    /// The note as it was while sounding. Its moments continue from the same origin, so the
    /// waveform continues exactly where it was and only the envelopes change.
    pub(crate) note: HeldNote,
    /// The stream position of the note-off.
    pub(crate) from: u64,
    /// How many samples it is rendered for: long enough that its envelopes have reached exactly
    /// zero before this runs out.
    pub(crate) over: u32,
}

impl ReleasedNote {
    /// The multiplier for the sample at this stream position: 1 while the note is still rendered,
    /// 0 once it has finished.
    ///
    /// There is deliberately no ramp here. What takes the note to silence is the envelope, which
    /// the engine guarantees reaches exactly zero. This only says when to stop rendering.
    #[must_use]
    pub(crate) fn gain_at(&self, position: u64) -> f64 {
        if position.saturating_sub(self.from) >= u64::from(self.over) {
            0.0
        } else {
            1.0
        }
    }

    /// Whether the release period has finished by this stream position.
    #[must_use]
    pub(crate) fn finished_by(&self, position: u64) -> bool {
        position.saturating_sub(self.from) >= u64::from(self.over)
    }
}

/// The number of voices this component reserves, whatever polyphony the player has chosen.
///
/// The reservation is made once, when the instrument starts, and never while audio is being
/// produced: allocating while a block is being filled causes a dropout. So the largest polyphony
/// a player can choose decides the reservation, and a smaller choice changes how many notes sound
/// rather than how much room exists.
///
/// It is 128. `how_much_room_the_instrument_reserves_for_notes` measures what that reserves and
/// prints it: 854 KB of feedback memory and note store, before each note's render buffer of one
/// block.
pub(crate) const ROOM_FOR_NOTES: usize = 128;

/// The note keeper: the sounding notes and the released notes.
///
/// Held by the block filler and updated only between blocks. Nothing here allocates: every store
/// is a fixed-size array, so a note-on on the audio thread allocates nothing. That is a hard
/// constraint of `CMP.IO`, not a preference.
#[derive(Debug, Clone)]
pub(crate) struct Notes {
    /// The sounding notes. A free slot is `None`; order carries no meaning, and the oldest is
    /// found by comparing `began_at` rather than by position.
    held: [Option<HeldNote>; ROOM_FOR_NOTES],
    /// The stream position of the global LFO's last restart.
    lfo_restarted_at: u64,
    /// The split point, or `None` where the keyboard is not split.
    ///
    /// Every key below it is on the lower split and every key at or above it on the upper, which
    /// is `ST.PLAY.15`'s second criterion.
    split_point: Option<Key>,
    /// The glide settings.
    glide: Glide,
    /// The sample rate, so that a glide time can be converted to samples. Held here because a
    /// glide is decided at note-on, and note-ons reach this store.
    rate: SampleRate,
    /// The pitch of the last key pressed, whatever became of that note.
    ///
    /// Kept because glide on every note needs a pitch to glide from even when nothing is sounding:
    /// a lead line played with gaps between the notes still glides, which is what
    /// [`GlideMode::Always`] means.
    last_played: Option<Frequency>,
    /// The polyphony the player has chosen, as distinct from the reservation.
    ///
    /// Between 1 and [`ROOM_FOR_NOTES`], never larger, because the slots above it do not exist.
    /// Held as a plain count rather than as a [`Polyphony`] so that this module needs no opinion
    /// about which counts a control offers.
    limit: usize,
    /// Whether the sustain pedal is down.
    ///
    /// It starts up, and an instrument started with the pedal already down behaves as though it
    /// were up until the pedal moves. A keyboard sends a sustain message when the pedal changes,
    /// not when a program starts listening, so nothing else is knowable. `ST.PLAY.10`'s seventh
    /// criterion requires exactly that.
    pedal_down: bool,
    /// Which slots hold a note whose key has come up and which the sustain pedal is holding.
    ///
    /// Indexed by slot, beside `held` rather than inside it, so that a note held by the pedal
    /// is the same value as a note held by its key: nothing about how it sounds or ends can
    /// differ, which `a_note_held_by_the_pedal_matches_a_note_held_by_the_key` asserts bit for bit.
    held_by_pedal: [bool; ROOM_FOR_NOTES],
    /// Released notes. There can be as many of these as there are voices, because releasing a
    /// full chord releases every note at once.
    released: [Option<ReleasedNote>; ROOM_FOR_NOTES],
    /// The guard ramp at the very end of a note, in samples.
    fade_samples: u32,
    /// How long a released note on each split is rendered, in samples: the longest release of any
    /// carrier, floored by the guard. Set by the block filler whenever the patch changes.
    release_samples: BySplit<u32>,
    /// The number of times a released note was cut short because every release slot was taken.
    /// Each is a small step in the output, and the tests count them rather than assume there are
    /// none. Kept in a test build only, because only the tests read it.
    #[cfg(test)]
    truncated_fades: u64,
    /// The number of notes stolen to make room for a new one, so that the tests can tell voice
    /// stealing from a retriggered key. Kept in a test build only, like `truncated_fades`.
    #[cfg(test)]
    stolen: u64,
    /// The serial number the next note is given.
    next_serial: u64,
}

impl Notes {
    /// A note keeper whose guard ramp lasts this many samples, at this sample rate.
    #[must_use]
    pub(crate) const fn new(fade_samples: u32, rate: SampleRate) -> Self {
        Self {
            held: [None; ROOM_FOR_NOTES],
            split_point: None,
            glide: Glide::OFF,
            rate,
            last_played: None,
            limit: Polyphony::OPENS_AT.get(),
            lfo_restarted_at: 0,
            pedal_down: false,
            held_by_pedal: [false; ROOM_FOR_NOTES],
            released: [None; ROOM_FOR_NOTES],
            fade_samples,
            // Until a patch sets it, a released note lasts exactly the guard.
            release_samples: BySplit::both(fade_samples),
            #[cfg(test)]
            truncated_fades: 0,
            #[cfg(test)]
            stolen: 0,
            next_serial: 0,
        }
    }

    /// Every sounding note, in no particular order.
    pub(crate) fn held(&self) -> impl Iterator<Item = HeldNote> + '_ {
        self.held.iter().filter_map(|place| *place)
    }

    /// Every released note still rendering, in no particular order.
    pub(crate) fn released(&self) -> impl Iterator<Item = ReleasedNote> + '_ {
        self.released.iter().filter_map(|place| *place)
    }

    /// The number of sounding notes.
    #[must_use]
    pub(crate) fn how_many_held(&self) -> usize {
        self.held.iter().filter(|place| place.is_some()).count()
    }

    /// Applies one message at this stream position.
    ///
    /// Every message is either understood or ignored, so this cannot fail. It allocates nothing:
    /// the state is fixed-size arrays.
    ///
    /// implements: CAP.IO.NOTES
    pub(crate) fn apply(&mut self, message: Message, at: u64) {
        match message {
            Message::NoteOn { note, velocity } => {
                let split = if self.split_point.is_some_and(|point| note >= point) {
                    Split::Upper
                } else {
                    Split::Lower
                };
                self.start_note(note, velocity, split, at);
            }
            Message::NoteOff { note } => {
                // A note-off for a key that is not sounding is ignored rather than an error: it
                // happens whenever a note was stolen and the player then releases that key.
                let Some(place) = self.place_of(note) else {
                    return;
                };
                // The sustain pedal defers the release and changes nothing else. The note stays
                // in the same slot with the same start position, so its output cannot differ by a
                // bit from a note whose key is still down.
                if self.pedal_down {
                    self.held_by_pedal[place] = true;
                    return;
                }
                if let Some(going) = self.held[place].take() {
                    self.start_fading(going, at);
                }
            }
            Message::Sustain { down } => {
                self.pedal_down = down;
                if down {
                    return;
                }
                // Lifting the pedal releases the notes the pedal is holding and nothing else. A key
                // still down was never marked, so it goes on sounding: `ST.PLAY.10`'s fourth
                // criterion, the case a careless implementation gets wrong.
                for place in 0..ROOM_FOR_NOTES {
                    if !self.held_by_pedal[place] {
                        continue;
                    }
                    self.held_by_pedal[place] = false;
                    if let Some(going) = self.held[place].take() {
                        self.start_fading(going, at);
                    }
                }
            }
            // Pitch bend and the mod wheel change nothing about which notes exist. The block
            // filler holds their positions, because they are read once a block rather than acted
            // on as they arrive.
            Message::Bend { .. } | Message::Modulation { .. } | Message::Ignored => {}
        }
    }

    /// The glide settings.
    #[must_use]
    pub(crate) const fn glide(&self) -> Glide {
        self.glide
    }

    /// Sets the glide settings.
    ///
    /// A note already sounding is not affected. Glide decides where a note begins, and a note that
    /// has begun has already had that decided.
    pub(crate) const fn glide_like(&mut self, glide: Glide) {
        self.glide = glide;
    }

    /// The pitch offset, in octaves, a new note at this pitch glides from, or `None` where it
    /// begins at its own pitch.
    ///
    /// The rule, stated because `ST.PLAY.13` asks for a stated rule rather than an unpredictable
    /// one: a note glides from the most recently started note that is still sounding and, with
    /// glide on every note, from the last key pressed if nothing is sounding. With more than one
    /// note sounding, that is the newest: `ST.PLAY.13`'s seventh criterion, asserted by
    /// `a_new_note_glides_from_the_newest_of_several_held`.
    ///
    /// A glide from a pitch to itself is no glide, so it is returned as `None` rather than as a
    /// glide of zero distance.
    fn glides_from(&self, to: Frequency) -> Option<f64> {
        if self.glide.changes_nothing() {
            return None;
        }
        // The pitch the newest note has actually reached, not its key's pitch. A note begun while
        // another is still gliding starts from the pitch that one is sounding at, so a third key
        // turns the glide from wherever it had reached rather than sending it back.
        let sounding_at_now = |note: &HeldNote| note.pitch.get() * note.offset_now().exp2();
        // A note whose key is still down, or held by the pedal. This is what legato means here,
        // and it is the only thing that counts for it.
        let held = self
            .held
            .iter()
            .filter_map(|place| *place)
            .max_by_key(|note| note.began_at)
            .map(|note| sounding_at_now(&note));
        // And a released note still in its release, for glide on every note. It is still
        // audible, and a player who releases one key as they press the next expects the glide to
        // continue from what they hear rather than from the key they released.
        let audible = self
            .held
            .iter()
            .filter_map(|place| *place)
            .chain(
                self.released
                    .iter()
                    .filter_map(|place| place.map(|f| f.note)),
            )
            .max_by_key(|note| note.began_at)
            .map(|note| sounding_at_now(&note));
        let from = match self.glide.mode {
            GlideMode::Never => None,
            GlideMode::WhenOverlapping => held,
            GlideMode::Always => audible.or_else(|| self.last_played.map(Frequency::get)),
        }?;
        let offset = (from / to.get()).log2();
        (offset.is_finite() && offset != 0.0).then_some(offset)
    }

    /// Advances every gliding note by one block.
    ///
    /// Called once a block by the block filler, because a glide is measured in samples and this
    /// store has no clock of its own. A glide stops at the note's pitch rather than overshooting
    /// it, so it arrives exactly at the key's pitch.
    ///
    /// implements: CAP.IO.NOTES
    pub(crate) fn travel(&mut self, samples: usize, whole: BySplit<PitchOffset>, at: u64) {
        let rate = self.rate;
        let stepping = self.glide.glissando;
        let over = count_to_f64(samples) / rate.get();
        let travelling = move |note: &mut HeldNote| {
            let moving = whole[note.split].as_one_note_sees_it(note.began_at, at);
            if note.glide_per_sample == 0.0
                && note.glide_by == 0.0
                && note.glide_owed == 0.0
                && moving.from == 0.0
                && moving.to == 0.0
            {
                return;
            }
            // The phase offset owed at the end of this block, computed by the engine's own
            // function. The engine's renderer walks the glide's linear pieces once a block and
            // adds them in the order this function does, so every value it renders inside the
            // block is this function's, to the bit; advancing the total any other way would make
            // the two disagree at the block boundary, which is the step this arrangement removes.
            note.glide_owed = note
                .as_glide(rate, stepping, moving, over)
                .phase_offset_at(over);
            // The glide is kept for one block after it arrives. The decimation filter looks back
            // a few samples before each block's first, and those values are recomputed every
            // block. A note that discarded its glide the instant it arrived would report those
            // samples as not gliding when they were, and the error differs from block to block,
            // which is a step: an audible click, heard on a glide lasting 0.2 s.
            //
            // So the offset may run past zero rather than being clamped to it, and it is discarded
            // only once it began this block already past zero, by which point the look-back no
            // longer reaches the glide. A caller asking for the current offset gets it clamped,
            // from `HeldNote::offset_now`; only the engine, through `HeldNote::as_glide`, sees the
            // overshoot, for the look-back.
            if note.glide_per_sample != 0.0 && note.glide_by * note.glide_per_sample <= 0.0 {
                note.glide_by = 0.0;
                note.glide_per_sample = 0.0;
            } else {
                note.glide_by -= note.glide_per_sample * count_to_f64(samples);
            }
        };
        for place in self.held.iter_mut().flatten() {
            travelling(place);
        }
        for place in self.released.iter_mut().flatten() {
            travelling(&mut place.note);
        }
    }

    /// Drops every released note whose release period has finished, so that a long session does
    /// not carry a release that ended hours ago.
    pub(crate) fn retire_finished_fades(&mut self, at: u64) {
        for place in &mut self.released {
            if place.is_some_and(|fade| fade.finished_by(at)) {
                *place = None;
            }
        }
    }

    /// Drops every released note the caller reports has already reached silence.
    ///
    /// This store cannot tell, and the length it holds is an upper bound. `ReleasedNote::over`
    /// comes from the patch alone: the longest release of any carrier, at the patch's written rates
    /// and from the highest level that operator can reach. A real note is played at a key, where
    /// rate scaling shortens the release, and is released at a moment, often before the operator
    /// has risen to the level that bound assumes. Both make the true release shorter: across the
    /// collection of 41 DX7 banks (1,312 patches), by a median of about a second and a mean of over
    /// three, for a note of 20 ms. The caller, which knows the patch, the key and the moment of
    /// release, prunes the bound to the true value.
    ///
    /// Allocates nothing and takes no lock, like everything else on this path.
    pub(crate) fn retire_fades(&mut self, ended: impl Fn(&ReleasedNote) -> bool) {
        for place in &mut self.released {
            if place.is_some_and(|fade| ended(&fade)) {
                *place = None;
            }
        }
    }

    /// The slot of the sounding note for this key, if there is one.
    fn place_of(&self, note: Key) -> Option<usize> {
        self.held
            .iter()
            .position(|place| place.is_some_and(|sounding| sounding.note == note))
    }

    /// An empty slot within the polyphony the player has chosen.
    ///
    /// Only the slots the polyphony allows, which is what makes the setting take effect: the array
    /// holds room for the largest choice, and a smaller one uses the first part of it.
    fn free_place(&self) -> Option<usize> {
        self.held[..self.limit].iter().position(Option::is_none)
    }

    /// The polyphony in force.
    #[must_use]
    pub(crate) const fn limit(&self) -> usize {
        self.limit
    }

    /// Sets the polyphony.
    ///
    /// Raising it takes effect at the next note-on and disturbs nothing. Lowering it below the
    /// number sounding brings the instrument down to the new polyphony the same way it makes room
    /// for a new key: the oldest note is stolen, through its own release, so nothing clicks.
    /// `ST.PLAY.12`'s fifth criterion, which decides whether the control is usable while playing
    /// rather than only between pieces.
    ///
    /// A note in a slot the new polyphony no longer reaches is moved down rather than stopped. A
    /// note's slot is bookkeeping only: everything outside knows a note by its serial number
    /// ([`HeldNote::serial`]), so moving it is inaudible.
    ///
    /// implements: CAP.IO.NOTES
    pub(crate) fn choose_how_many(&mut self, how_many: usize, at: u64) {
        let wanted = how_many.clamp(1, ROOM_FOR_NOTES);
        if wanted == self.limit {
            return;
        }
        self.limit = wanted;
        while self.how_many_held() > self.limit {
            let oldest = self.oldest_place();
            self.held_by_pedal[oldest] = false;
            if let Some(going) = self.held[oldest].take() {
                #[cfg(test)]
                {
                    self.stolen += 1;
                }
                self.start_fading(going, at);
            }
        }
        // Any note left above the new polyphony is moved into a slot below it, which the loop
        // above has freed.
        for place in self.limit..ROOM_FOR_NOTES {
            if self.held[place].is_none() {
                continue;
            }
            let Some(free) = self.held[..self.limit].iter().position(Option::is_none) else {
                break;
            };
            self.held[free] = self.held[place].take();
            self.held_by_pedal[free] = self.held_by_pedal[place];
            self.held_by_pedal[place] = false;
        }
    }

    /// The slot holding the note that began earliest: the voice stolen.
    ///
    /// Oldest-note stealing, chosen over the two alternatives. The oldest note has usually
    /// decayed furthest, so it is the one a player is least likely to notice. Stealing the
    /// quietest would need the engine to report level per note, which it does not; ignoring the
    /// new key makes the instrument feel broken under the fingers.
    ///
    /// At least one slot holds a note whenever this is called, so the fallback of slot zero is
    /// unreachable; it is there because the compiler cannot know that.
    fn oldest_place(&self) -> usize {
        self.held
            .iter()
            .enumerate()
            .filter_map(|(place, held)| held.map(|note| (place, note.began_at)))
            .min_by_key(|(_, began_at)| *began_at)
            .map_or(0, |(place, _)| place)
    }

    /// Moves a note into its release, so that it ends without a step.
    fn start_fading(&mut self, note: HeldNote, at: u64) {
        let fade = ReleasedNote {
            note,
            from: at,
            over: self.release_samples[note.split],
        };
        if let Some(free) = self
            .released
            .iter()
            .position(|place| place.is_none_or(|held| held.finished_by(at)))
        {
            self.released[free] = Some(fade);
            return;
        }
        // The one place a step can still occur. Every release slot holds a note whose release
        // has not finished, so the oldest of them is cut short. Reaching this needs more than
        // ROOM_FOR_NOTES released notes still within their release at once. It is counted rather
        // than claimed impossible.
        #[cfg(test)]
        {
            self.truncated_fades += 1;
        }
        let oldest = self
            .released
            .iter()
            .enumerate()
            .filter_map(|(place, held)| held.map(|fading| (place, fading.from)))
            .min_by_key(|(_, from)| *from)
            .map_or(0, |(place, _)| place);
        self.released[oldest] = Some(fade);
    }
}

impl Notes {
    /// The guard ramp's length, in samples.
    ///
    /// Read by the block filler, so that a change of setting is crossfaded over exactly the length
    /// that guards a note's ending. Two ramps of different lengths for the same purpose would be
    /// two numbers to keep in step.
    #[must_use]
    pub(crate) const fn guard_length(&self) -> u32 {
        self.fade_samples
    }

    /// Sets how long a released note on one split is rendered.
    ///
    /// Set by the block filler whenever the patch changes, because the length is the longest
    /// release of the patch's carriers, a property of the patch rather than of the note keeper.
    /// Notes already in their release keep the length they started with, so a change of patch does
    /// not cut a sounding note short.
    pub(crate) fn set_release(&mut self, split: Split, samples: u32) {
        self.release_samples[split] = samples;
    }

    /// The split point, or `None` where the keyboard is not split.
    #[must_use]
    pub(crate) const fn split_point(&self) -> Option<Key> {
        self.split_point
    }

    /// A note-on, on the split already decided.
    fn start_note(&mut self, note: Key, velocity: u8, split: Split, at: u64) {
        // The first note of a phrase restarts the global LFO, and no later note does. That is the
        // DX7 reference engine's rule, read from its plugin layer: it restarts only when no voice
        // already has a key down. So a note added to a chord already sounding joins the LFO
        // where it is, and legato playing does not keep restarting the LFO delay.
        if self.held.iter().all(Option::is_none) {
            self.lfo_restarted_at = at;
        }
        // A key already sounding is retriggered rather than doubled, so its slot is reused.
        // Otherwise a free slot, and failing that the oldest note is stolen.
        let place = self
            .place_of(note)
            .or_else(|| self.free_place())
            .unwrap_or_else(|| self.oldest_place());
        if let Some(displaced) = self.held[place] {
            // Retriggering the same key is not voice stealing; making room for a different one is.
            #[cfg(test)]
            if displaced.note != note {
                self.stolen += 1;
            }
            self.start_fading(displaced, at);
        }
        // A key the sustain pedal was holding is retriggered from its start, as on a piano and
        // as a player expects on repeating a note in a sustained chord. The slot is reused
        // above, so all that remains is to clear the pedal hold: the note is held by its key
        // again.
        self.held_by_pedal[place] = false;
        let pitch = frequency_of(note);
        let from = self.glides_from(pitch).unwrap_or(0.0);
        // A fixed rate, so a wider interval takes longer, as on the DX7. The glide offset is in
        // octaves and the setting is a time per octave.
        let samples = self.glide.time.seconds() * from.abs() * self.rate.get();
        // A glide too short to take one sample is no glide: the note starts on its own pitch. An
        // offset kept without a rate to remove it would never arrive.
        let (glide_by, glide_per_sample) = if samples < 1.0 {
            (0.0, 0.0)
        } else {
            (from, from / samples)
        };
        self.last_played = Some(pitch);
        let serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1);
        self.held[place] = Some(HeldNote {
            note,
            serial,
            pitch,
            velocity: velocity_of(velocity),
            began_at: at,
            glide_by,
            glide_per_sample,
            // The LFO restart for this phrase, taken after the restart above so that the first
            // note of a phrase carries its own restart.
            lfo_from: self.lfo_restarted_at,
            // A note owes no phase offset before it has glided.
            glide_owed: 0.0,
            split,
        });
    }

    /// Sets the split point, or removes the split.
    ///
    /// Notes already sounding keep the split they began on, which is `ST.PLAY.15`'s fifth
    /// criterion: moving the split point while playing must not interrupt anything, and the next
    /// key pressed follows the new split.
    ///
    /// implements: CAP.IO.NOTES
    pub(crate) const fn split_keyboard_at(&mut self, key: Option<Key>) {
        self.split_point = key;
    }
}

/// What the tests read of the note keeper and nothing else does.
#[cfg(test)]
impl Notes {
    /// The number of released notes cut short because every release slot was taken.
    pub(crate) const fn truncated_fades(&self) -> u64 {
        self.truncated_fades
    }

    /// The number of notes stolen to make room for a new one.
    pub(crate) const fn stolen(&self) -> u64 {
        self.stolen
    }

    /// Whether the sustain pedal is down.
    pub(crate) const fn pedal_down(&self) -> bool {
        self.pedal_down
    }

    /// The number of notes sounding only because the sustain pedal is holding them: the
    /// difference between the keys a player is holding down and the notes they can hear.
    pub(crate) fn how_many_held_by_pedal(&self) -> usize {
        self.held_by_pedal
            .iter()
            .zip(self.held.iter())
            .filter(|(held, place)| **held && place.is_some())
            .count()
    }
}

#[cfg(test)]
mod tests;
