//! The running interface. `CMP.UI`'s `CAP.UI.RUN`.
//!
//! Audio production takes priority over the interface. Three consequences are visible here rather
//! than promised elsewhere:
//!
//! - No command touches the audio thread. Most do arithmetic over engine values; some also query
//!   the operating system for its devices or read and write files. None of that work is done on
//!   the audio thread, and none of it waits for it.
//! - The audio thread never takes the lock here. It guards what the player is editing. The audio
//!   thread is given a whole instrument setting through `CMP.IO`'s lock-free handover, and reads it
//!   without waiting.
//! - Nothing redraws on a timer. The window redraws when something changes, and at no other time.
//!   A timed redraw would spend processor time the audio thread needs.
//!
//! Every command returns the whole screen. A command that returned only what it changed would leave
//! the page to work out what else is now stale, and two accounts of the same state can disagree.
//! One account, redrawn whole, cannot disagree with itself.
//!
//! The state is one `Setting` behind one lock, `Held`, and every command goes through `change`.
//! A command is a thin function over a method of `Setting` that does its work, so that a test
//! calls the method and drives what the interface drives.
//!
//! Each area of the screen has a module of its own holding its commands, the work they do on the
//! setting, and the part of the screen it draws: `algorithm`, `operator`, `tuning` and
//! `level_scaling` for the operator panels; `modulation` and `performance` for the Instrument pane;
//! `setup` for the settings menu; `splits`, `lists`, `library`, `banks` and `importing` for the two
//! splits and the saved patches; and `layout` for the scaling factor and the screen tests' hooks.
//! `constants` gathers what never changes while the instrument runs, which the page asks for once.
//! `opening` holds the patch a new instrument opens with, `remembering` what is kept from one run
//! to the next, and `start` what happens as the window opens and closes.
//!
//! Many of `Setting`'s fields are settings of the instrument rather than of the patch: the volume,
//! the reverb, the chorus, the spread, oversampling, the controls' settings, polyphony, glide, the
//! split point and note cutoff. Loading another patch leaves each where the player set it, none is
//! written into a saved patch, and each is remembered from one run to the next
//! (`CAP.UI.REMEMBER`).

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::{OPERATORS, Operator};
use phaisor_engine::op::Key;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{Glide, Polyphony};
use phaisor_io::perform::Performance;
use phaisor_io::run::Instrument;
use phaisor_io::sound::{Cutoff, InstrumentSettings, Sound, Volume};
use phaisor_patch::Patch;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::scaling;

mod algorithm;
mod banks;
mod constants;
mod importing;
mod layout;
mod level_scaling;
mod library;
mod lists;
mod modulation;
mod opening;
mod operator;
#[cfg(test)]
mod page_types;
mod performance;
mod remembering;
mod said;
mod setup;
mod splits;
mod start;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
mod tuning;
#[cfg(test)]
mod typed_back;

use crate::side::{BySide, Side};
use algorithm::AlgorithmView;
use lists::ListsView;
pub use opening::opening_patch;
use operator::PanelsView;
use performance::InstrumentView;
use said::{Answer, Refusal};
use setup::SetupView;
use splits::Split;

/// The width of the algorithm drawing's coordinate space, in pixels. The window scales it to fit.
///
/// Like [`ALGORITHM_HEIGHT`], this is a coordinate space and not a size on screen; it decides only
/// how large an operator's box is relative to the rest of the drawing. The finished drawing is
/// scaled by its width to fit its tile, so an operator's box on screen is `BOX_WIDTH / this` of the
/// tile's width.
///
/// The floor is six boxes side by side, the widest algorithm: six carriers. They need
/// `6 * BOX_WIDTH + 2 * MARGIN`, which is 644; below that the layout would overlap them. This is
/// 661, which clears it; the size of a box on screen was judged by eye at this width.
pub(crate) const ALGORITHM_WIDTH: f64 = 661.0;

/// The height of the algorithm drawing's coordinate space, in pixels.
///
/// This is a coordinate space, not a size on screen. The window scales the finished drawing into
/// the panel's space, so a taller window magnifies the drawing rather than giving it more room.
/// Anything the layout places outside it is not shown, which cuts off the top rows of a long chain
/// of operators. `the_drawing_is_made_tall_enough_for_the_worst_algorithm` holds it to what the
/// worst algorithm needs.
///
/// 380 stays within what the drawing's box allows at this width: the box measures 282 by 170
/// pixels on screen at a scaling factor of 1, which at 661 units across leaves room for 398 down
/// before the height rather than the width sets the scale and every box shrinks. Six operators in
/// one chain fill it; at 300, a chain of five is squeezed.
pub const ALGORITHM_HEIGHT: f64 = 380.0;

/// The width every graph on the Patch panel is drawn at, in pixels.
///
/// Exactly the box it is drawn into: three tiles across less the tile's padding. That keeps text
/// on a graph legible. The drawing is stretched into its box, so one drawn 800 wide and shown 276
/// wide has everything squashed to a third, which a line tolerates and text does not: the time
/// axis's labels would be about three pixels tall.
///
/// It scales with the factor without being told, because the box scales by the same factor in both
/// directions, and an equal stretch in both is not a distortion.
const GRAPH_WIDTH: f64 = 3.0 * scaling::TILE - 2.0 * scaling::PADDING;

/// The height every graph on the Patch panel is drawn at, in pixels: one tile, less the same
/// padding.
///
/// The keyboard level scaling graph is this height too. Its tile is the same size as the others',
/// and a drawing shorter than its box would be stretched to fill it.
const GRAPH_HEIGHT: f64 = scaling::TILE - 2.0 * scaling::PADDING;

/// What the player is editing, and what is playing it.
///
/// One lock, which the audio thread never takes; see the module documentation.
struct Held(Arc<Mutex<Setting>>);

impl Held {
    /// The setting, locked for one command's work on it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Internal`] where the setting cannot be reached, which the page shows where the
    /// action was taken. The lock is held only for the length of one command, so only a panic
    /// inside one can leave it so, and saying so is better than a silent wrong answer.
    fn setting(&self) -> Result<MutexGuard<'_, Setting>, Refusal> {
        self.0.lock().map_err(|_| Refusal::Internal)
    }
}

/// The whole state of the interface.
struct Setting {
    /// The two splits, each with its own patch and everything held about it in one [`Split`].
    /// Which of the two the panels show is [`Setting::editing`].
    splits: BySide<Split>,
    /// Which split the panels show and change ([`Setting::in_hand`]). Everything that means one
    /// split in particular, such as what each split plays and what each list shows, names it.
    editing: Side,
    /// The oversampling setting.
    quality: Quality,
    /// The master volume.
    volume: Volume,
    /// The reverb on the whole instrument. Reverb belongs to where the player is playing, not to
    /// what is played.
    reverb: ReverbSettings,
    /// The settings of the player's controls other than the keys: the pitch bend and mod wheels,
    /// the sustain pedal, and the master tuning.
    performance: Performance,
    /// The polyphony. How many voices a machine can carry is a property of the machine.
    polyphony: Polyphony,
    /// The chorus.
    chorus: ChorusMode,
    /// The key-tracked stereo spread.
    spread: Spread,
    /// The glide (portamento) setting. Whether a line glides is how it is played, not what is
    /// played.
    glide: Glide,
    /// The split point, or `None` where the keyboard is not split.
    split_point: Option<Key>,
    /// Note cutoff: how a released note that has fallen inaudibly quiet is ended early
    /// (`CAP.IO.CUTOFF`). It is in the settings menu so that its thresholds can be found by ear.
    cutoff: Cutoff,
    /// The scaling factor the whole screen is drawn at.
    ///
    /// It comes from the command line at start-up and from the settings menu afterwards
    /// (`ST.SCREEN.02`), and is remembered like every other instrument setting.
    ///
    /// A factor given on the command line wins for that run. It is a deliberate instruction about
    /// that run; what is remembered is where the player left the instrument, and the two differ
    /// only when a factor has been given.
    scale: scaling::Scale,
    /// The audio output and the MIDI keyboard last started, by the names they were chosen under.
    ///
    /// Remembered so the instrument can open the same two when it opens again (`ST.PLAY.19`). They
    /// are not settings of anything and nothing reads them while playing; they are what the player
    /// last chose.
    output: Option<String>,
    /// The MIDI keyboard last started. See [`Setting::output`].
    keyboard: Option<String>,
    /// Whether the computer keyboard plays notes, for trying a patch with no MIDI controller
    /// connected (`ST.PLAY.24`). Remembered like every other instrument setting.
    computer_keys: bool,
    /// Which operator the Waveform and Envelope panels show.
    selected: Operator,
    /// Which other operators are selected alongside the one being edited.
    ///
    /// Selecting several is passive: it changes nothing in the patch, and decides only which other
    /// operators receive the next movement of a waveform or envelope control.
    ///
    /// The operator being edited is not recorded here; it is [`Self::selected`], so the two cannot
    /// disagree about whether it is selected. [`Self::picking`] combines them.
    also: [bool; OPERATORS],
    /// The instrument, if it is playing.
    playing: Option<Instrument>,
    /// Whether a setting the audio thread had no room for is being handed over again, by
    /// [`hand_over_what_was_held`].
    handing_over: bool,
    /// The sample rate the audio device granted, once one is open.
    granted: Option<f64>,
    /// Where saved patches are read from and written to.
    home: PathBuf,
    /// Where the last Import dialogue left off, for the next one: held while the program runs, and
    /// not remembered after. One place for the file and the folder dialogue alike.
    import_place: Option<PathBuf>,
    /// What each list keeps between commands, so that drawing the screen does not read its bank
    /// again.
    ///
    /// One for each list, because each list shows a bank of its own and a name cache forgets
    /// whatever is not in the directory it was last asked about: one cache shared by two banks
    /// would read both again on every command.
    list_caches: BySide<lists::ListCache>,
    /// Why the settings file found as the instrument opened could not be used, in the words the
    /// settings menu says it in, or `None` where it was used or there was none (`ST.PLAY.19`
    /// criterion 7).
    settings_not_used: Option<String>,
}

impl Setting {
    /// The instrument as it opens, reading and writing patches in the patch directory `home`, with
    /// nothing remembered taken up yet.
    fn opening_on(home: PathBuf) -> Self {
        Self {
            // Both splits open on the opening patch, their lists on HOME where nothing has been
            // remembered (`CMP.UI.LIBRARY`).
            splits: BySide::from_fn(|_| Split::opening()),
            // The instrument opens editing the upper split, the patch selector at the top of the
            // right-hand sidebar. The two defaults go together: the split point below puts every
            // key on the upper split, and the panels show the split that is playing.
            editing: Side::Upper,
            quality: Quality::DEFAULT,
            volume: Volume::OPENS_AT,
            // Off leaves the block untouched, so the reverb costs nothing until it is turned on.
            reverb: ReverbSettings::OFF,
            performance: Performance::OPENS_AT,
            polyphony: Polyphony::OPENS_AT,
            chorus: ChorusMode::Off,
            spread: Spread::OPENS_AT,
            glide: Glide::OFF,
            // Upper only: the split point is below the lowest key, so every key belongs to the
            // upper split and the lower plays nothing.
            split_point: crate::instrument::UPPER_ONLY,
            scale: scaling::Scale::RESTING,
            // On, at 25 dB with masking at 20 dB, so a released note that has fallen inaudibly
            // quiet ends before its envelope does.
            cutoff: Cutoff::OPENS_AT,
            output: None,
            keyboard: None,
            computer_keys: false,
            selected: Operator::ALL[0],
            also: [false; OPERATORS],
            playing: None,
            handing_over: false,
            granted: None,
            home,
            import_place: None,
            list_caches: BySide::default(),
            settings_not_used: None,
        }
    }
}

/// The whole screen.
///
/// One part for each area of the screen, built beside that area's commands, and flattened into
/// one object for the page, which reads every field by name and knows nothing of the parts.
#[derive(Serialize)]
struct View {
    #[serde(flatten)]
    algorithm: AlgorithmView,
    #[serde(flatten)]
    panels: PanelsView,
    #[serde(flatten)]
    instrument: InstrumentView,
    #[serde(flatten)]
    setup: SetupView,
    #[serde(flatten)]
    lists: ListsView,
    /// Text for the page to show where the action was taken, such as a refusal, or `None`.
    message: Option<String>,
}

impl Setting {
    /// The split the panels show and change.
    fn in_hand(&self) -> &Split {
        &self.splits[self.editing]
    }

    /// The same, to change.
    fn in_hand_mut(&mut self) -> &mut Split {
        &mut self.splits[self.editing]
    }

    /// The patch the panels show and change: the patch of the split being edited.
    fn patch(&self) -> &Patch {
        &self.in_hand().patch
    }

    /// The same, to change.
    fn patch_mut(&mut self) -> &mut Patch {
        &mut self.in_hand_mut().patch
    }

    /// What one split plays, for the audio thread: that split's patch, with the instrument's
    /// settings.
    ///
    /// That split's own patch, not whichever split is being edited; the two are the same only while
    /// the panels show it. Reading the patch in hand here would make a dial turned on one split
    /// change what the other plays. Every instrument setting comes from the same place for both
    /// (volume, reverb, tuning, wheels, polyphony, glide), because those are settings of the
    /// instrument and not of a split.
    ///
    /// Both splits are built here and nowhere else. Built separately, with each patch setting
    /// copied across by hand, a setting added to a patch would reach one split and reach the other
    /// only if someone remembered.
    ///
    /// This is the one path from a setting to the output, through the one conversion the
    /// measuring tools also use, [`Sound::of`]. Each instrument setting is named here, so one added
    /// to [`InstrumentSettings`] does not compile until it is passed on.
    /// `each_split_plays_its_own_patch_with_every_instrument_setting` checks that each split is
    /// given its own whole patch, with every instrument setting; the audio crate's own test of
    /// [`Sound::of`] checks that every setting of a patch reaches the player.
    fn sound_of(&self, side: Side) -> Sound {
        Sound::of(
            &self.splits[side].patch,
            &InstrumentSettings {
                reverb: self.reverb,
                volume: self.volume,
                quality: self.quality,
                performance: self.performance,
                polyphony: self.polyphony,
                chorus: self.chorus,
                spread: self.spread,
                glide: self.glide,
                split_point: self.split_point,
                cutoff: self.cutoff,
            },
        )
    }

    /// Hand the audio thread the current settings, if the instrument is playing. Returns whether
    /// the setting reached it; where it did not, the instrument holds it until [`Self::flush`].
    ///
    /// This is the only route from the interface to the audio, and it takes no lock the audio
    /// thread could be holding.
    fn publish(&mut self) -> bool {
        if self.playing.is_none() {
            return true;
        }
        let (lower, upper) = (self.sound_of(Side::Lower), self.sound_of(Side::Upper));
        let Some(instrument) = self.playing.as_mut() else {
            return true;
        };
        // Both splits in one value, every time: the audio thread takes them together, so no block
        // plays one split's new setting beside the other's old one, and turning the split off
        // leaves the upper split's notes with their own patch.
        instrument.set_sounds(&lower, &upper)
    }

    /// Hands over whatever setting the audio thread had no room for, where it now has. Returns
    /// whether nothing is still held.
    fn flush(&mut self) -> bool {
        self.playing.as_mut().is_none_or(Instrument::flush)
    }

    /// The whole screen, drawn from this setting.
    ///
    /// Its parts write the words the page shows for Polyphony and Oversampling, "1 voice" and
    /// "16 voices", "Oversampling off" and "2× oversampling", which are `CAP.UI.WORDS`'s.
    ///
    /// It takes the setting mutably because drawing the lists brings each list's cache up to date
    /// and remembers what the page has been sent: a list sent once is not sent again unchanged.
    ///
    /// implements: CAP.UI.WORDS
    fn view(&mut self, message: Option<String>) -> View {
        View {
            algorithm: self.algorithm_view(),
            panels: self.panels_view(),
            instrument: self.instrument_view(),
            setup: self.setup_view(),
            lists: self.lists_view(),
            message,
        }
    }
}

/// Apply a change to the setting and return the whole screen.
///
/// Every command goes through here or through [`change_giving_back`], so that neither publishing
/// to the audio thread nor redrawing can be forgotten in one of them; forgetting either plays a
/// patch the screen does not show.
///
/// What the work says, a refusal or a note, is turned into the page's words here and nowhere else.
///
/// Where the setting cannot be reached, the command fails as [`Held::setting`] says, and the screen
/// stays as it was.
fn change<A: Answer>(
    held: State<'_, Held>,
    act: impl FnOnce(&mut Setting) -> A,
) -> Result<View, Refusal> {
    change_giving_back(held, |state| (act(state), ())).map(|(view, ())| view)
}

/// [`change`], for work that hands back a value beside what it says, such as the name a bank was
/// stored as; the value is given back beside the screen.
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives each command its `State` by value, and each command hands it on here"
)]
fn change_giving_back<A: Answer, T>(
    held: State<'_, Held>,
    act: impl FnOnce(&mut Setting) -> (A, T),
) -> Result<(View, T), Refusal> {
    let mut state = held.setting()?;
    let (answer, given) = act(&mut state);
    let message = answer.words();
    if !state.publish() && !state.handing_over {
        state.handing_over = hand_over_what_was_held(Arc::clone(&held.0));
    }
    Ok((state.view(message), given))
}

/// How often a setting the audio thread had no room for is offered again: about two blocks at the
/// sizes devices commonly ask for, so a device that resumes plays the last setting within a few
/// blocks of resuming.
const HAND_OVER_AGAIN_EVERY: Duration = Duration::from_millis(20);

/// Offers a setting the audio thread had no room for again, on a thread of its own, every
/// [`HAND_OVER_AGAIN_EVERY`], until it has reached the audio thread or the instrument has stopped.
/// Returns whether the thread started.
///
/// The audio thread has room for many settings, and runs out only when the device has stopped
/// asking for blocks. The instrument then holds the newest setting rather than dropping it, and
/// this delivers it once the device resumes, so that the last movement of a control before the
/// controls went still is not lost. It runs only while a setting is held, and redraws nothing.
fn hand_over_what_was_held(shared: Arc<Mutex<Setting>>) -> bool {
    let offering = move || {
        loop {
            thread::sleep(HAND_OVER_AGAIN_EVERY);
            let Ok(mut state) = shared.lock() else {
                return;
            };
            if state.flush() {
                state.handing_over = false;
                return;
            }
        }
    };
    thread::Builder::new()
        .name("settings handover".into())
        .spawn(offering)
        .is_ok()
}

/// Run work that waits on the disk or on the system's devices off the window's thread.
///
/// A synchronous command runs on the window's own thread, and the window neither redraws nor
/// takes input until it returns. Only a query is run here: work that changes nothing and answers
/// with something other than the whole screen. A command that changes the setting stays on the
/// window's thread, where commands run in the order they were sent, because the page shows
/// whichever whole screen arrives last.
async fn off_the_window<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Refusal> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| Refusal::Internal)
}

/// The whole screen, as it stands.
///
/// implements: CAP.UI.RUN
#[tauri::command]
fn view(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |_| ())
}

/// An operator as the page names it: by its number, from one.
///
/// A command takes one of these rather than a bare number, so that a number naming no operator is
/// refused before the command runs, with the reason, and the work it does is given an [`Operator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u8")]
struct OperatorNumber(Operator);

impl OperatorNumber {
    /// The operator named.
    const fn operator(self) -> Operator {
        self.0
    }
}

impl TryFrom<u8> for OperatorNumber {
    type Error = String;

    fn try_from(number: u8) -> Result<Self, String> {
        Operator::new(number).map(Self).ok_or_else(|| {
            format!("There is no operator {number}: they are numbered 1 to {OPERATORS}.")
        })
    }
}

/// A number held inside a range, with anything not finite treated as the bottom of it.
fn clamped(value: f64, least: f64, most: f64) -> f64 {
    if value.is_finite() {
        value.clamp(least, most)
    } else {
        least
    }
}

/// A value held on the nearest step its reading can show, `steps` per unit.
///
/// A reading shows a number to so many decimal places, and `ST.SCREEN.04` criterion 2 asks that
/// the number typed back gives exactly the setting it was read from. A setting between two steps
/// would read as the nearer one and come back as that one; held on a step, the reading is the
/// setting.
fn on_the_reading(value: f64, steps: f64) -> f64 {
    (value * steps).round() / steps
}

/// Open the window and run until the player closes it.
///
/// Given `--help` or `-h`, it prints the usage and returns before anything else is done: no window
/// is opened, no audio or MIDI device is touched, and no file is read or written. Given a command
/// line it cannot make sense of, it says what is wrong and prints the usage on standard error, and
/// returns status 2, equally before anything is done.
///
/// Every device is released on the way out. Dropping the instrument releases both, on the same
/// terms `CAP.IO.RUN` guarantees, and the state holding it is dropped when the process ends.
///
/// It registers every command the page can call, so it uses every capability of the five areas of
/// the screen, which are sub-components of `CMP.UI`.
///
/// implements: CAP.UI.RUN
/// uses: CAP.UI.OPERATOR.SHOW
/// uses: CAP.UI.OPERATOR.CONTROLS
/// uses: CAP.UI.OPERATOR.PITCH
/// uses: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.UI.OPERATOR.KEYBOARD
/// uses: CAP.UI.ALGORITHM.OPERATORS
/// uses: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.UI.PERFORMANCE.INSTRUMENT
/// uses: CAP.UI.PERFORMANCE.SETTINGS
/// uses: CAP.UI.SETUP.DEVICES.CHOOSE
/// uses: CAP.UI.SETUP.RATES
/// uses: CAP.UI.SETUP.CUTOFF
/// uses: CAP.UI.SETUP.COMPUTER.KEYS
/// uses: CAP.UI.SETUP.DEFAULTS
///
/// # Panics
///
/// If the window cannot be created at all: there is no useful way to carry on without one, and
/// failing loudly is better than a process that runs with nothing on screen.
#[must_use]
pub fn run() -> ExitCode {
    let line = match start::CommandLine::read(std::env::args_os()) {
        Ok(start::Asked::Play(line)) => line,
        Ok(start::Asked::Help) => {
            print!("{}", start::usage());
            return ExitCode::SUCCESS;
        }
        Err(wrong) => {
            eprint!("{wrong}\n{}", start::usage());
            return ExitCode::from(2);
        }
    };
    tauri::Builder::default()
        // The system file dialog, for choosing what to import (`CAP.UI.LIBRARY.BANKS`). It is
        // opened from this side, by `importing::choose_import_source`, so the page is given no
        // permission to reach the file system itself.
        .plugin(tauri_plugin_dialog::init())
        .manage(Held(Arc::new(Mutex::new(Setting::opening_on(
            phaisor_patch::default_patch_directory(),
        )))))
        .manage(line)
        .invoke_handler(commands())
        .setup(|app| {
            start::open(app);
            Ok(())
        })
        .on_window_event(start::remember_on_closing)
        .run(tauri::generate_context!())
        .expect("the interface could not start");
    // The event loop ends the process itself, with its own status, once the window has closed, so
    // this is reached only if a runtime ever returns from its loop instead.
    ExitCode::SUCCESS
}

/// Declares the commands the page can call, from one list of each command's path from this module:
/// `commands`, the handler Tauri dispatches the page's calls through, and [`COMMANDS`], their names.
/// Made from one list, the two cannot disagree.
macro_rules! the_commands {
    ($($module:ident::$command:ident),+ $(,)?) => {
        /// The name of every command the page can call, in the order they are registered.
        ///
        /// Each is its function's name, which is the name the page calls it by because no command
        /// is renamed in its `#[tauri::command]` attribute. A renamed command would be listed here
        /// under its function's name: the handler matches on a name the attribute's macro gives
        /// under an identifier built from the function's, which a declarative macro cannot build.
        /// For what must know everything the interface accepts, such as the test that holds the
        /// DX7 parameter catalogue to it.
        pub const COMMANDS: &[&str] = &[$(stringify!($command)),+];

        /// Every command the page can call.
        fn commands() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
            tauri::generate_handler![$($module::$command),+]
        }
    };
}

the_commands![
    self::view,
    constants::constants,
    splits::discard_changes,
    layout::scaling,
    layout::set_scaling,
    layout::measured,
    layout::drawn,
    algorithm::select,
    operator::set_control,
    operator::set_switch,
    operator::set_level,
    operator::set_level_decibels,
    tuning::set_pitch_bands,
    algorithm::pick_also,
    tuning::set_fixed_cycles,
    tuning::set_ratio_mode,
    operator::set_rate_scaling,
    level_scaling::set_velocity,
    performance::set_transpose,
    tuning::set_detune,
    level_scaling::set_keyboard_break,
    level_scaling::set_keyboard_depth,
    level_scaling::set_keyboard_shape,
    operator::set_amount,
    operator::set_feedback,
    operator::set_amp_mod_sensitivity,
    algorithm::pick_classic,
    algorithm::classic_pictures,
    algorithm::add_operator,
    algorithm::remove_operator,
    algorithm::reset_operator,
    algorithm::clone_operator,
    operator::set_envelope,
    operator::set_envelope_level_decibels,
    operator::step_envelope_level,
    algorithm::connect,
    algorithm::disconnect,
    algorithm::toggle_carrier,
    splits::show_side,
    setup::set_quality,
    performance::set_polyphony,
    setup::set_cutoff_on,
    setup::set_computer_keys,
    setup::settings_to_defaults,
    setup::computer_key,
    setup::set_cutoff,
    performance::set_glide,
    performance::set_glide_time,
    splits::set_split_point,
    performance::set_chorus,
    performance::set_spread,
    performance::set_spread_percent,
    splits::start_a_new_patch,
    performance::set_volume,
    performance::set_volume_decibels,
    performance::set_reverb,
    performance::set_reverb_decibels,
    performance::set_reverb_width,
    performance::set_reverb_width_percent,
    performance::set_performance,
    performance::set_tuning_in_hertz,
    performance::point_the_mod_wheel,
    performance::switch_the_pitch_wheel,
    modulation::set_lfo,
    modulation::set_lfo_shape,
    modulation::set_lfo_sync,
    performance::set_osc_key_sync,
    modulation::set_pitch_envelope,
    modulation::set_pitch_envelope_all_ops,
    operator::set_envelopes_linked,
    level_scaling::set_keyboard_scaling_linked,
    splits::save_patch,
    splits::load_patch,
    banks::banks_listed,
    banks::bank_patches,
    lists::show_bank,
    library::patch_in_the_way,
    library::rename_patch_in_hand,
    library::delete_patch_in_hand,
    banks::create_bank,
    banks::rename_bank,
    banks::delete_bank,
    banks::arrange_patches,
    importing::choose_import_source,
    importing::import_banks,
    setup::devices_available,
    setup::start_playing,
    setup::stop_playing,
    remembering::settings_not_used,
];
