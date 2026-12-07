//! MIDI input: reads MIDI messages as they arrive. `CMP.IO`'s `CAP.IO.MIDI.LISTEN`.
//!
//! Uses `midir` 0.11.0 (`X.MIDIR`).
//!
//! A port that will not open is not usually held by another program. On Linux `midir` uses ALSA's
//! *sequencer*, where several programs may subscribe to the same port at once, not the *raw* MIDI
//! device, which is exclusive. The error therefore reports what the MIDI system said and does not
//! assert a cause it cannot see.

use std::fmt;
use std::sync::Arc;

use midir::{MidiInput, MidiInputConnection};

use crate::events::Events;
use crate::notes::Message;

/// Which MIDI input to use.
#[derive(Debug, Clone, Default)]
pub enum Keyboard {
    /// The first port that is a real keyboard, chosen by [`first_keyboard`].
    ///
    /// Not simply the first port. ALSA lists a loopback port, "Midi Through", before any real
    /// device, and it never sends anything; opening it gives an instrument that starts, reports
    /// success and stays silent, with nothing to show why. Ports whose name begins "Midi Through"
    /// are skipped, and if they are all there is, the first of them is used rather than reporting
    /// no keyboard.
    #[default]
    First,
    /// A port whose name contains this text, case-insensitively. A whole name is not required
    /// because ALSA port names end in client and port numbers that change when a keyboard is
    /// replugged.
    Named(String),
    /// No MIDI input. Notes come only from the computer keyboard, through
    /// [`crate::run::Instrument::send`].
    Nothing,
}

/// The port name [`Keyboard::Nothing`] reports.
pub const NO_PORT: &str = "none";

/// Why a MIDI input could not be opened.
#[derive(Debug)]
pub enum Error {
    /// The MIDI system itself would not start.
    NoMidi {
        /// The name asked for, if one was, so that the message names it.
        wanted: Option<String>,
        /// The MIDI system's error.
        because: midir::InitError,
    },
    /// There are no MIDI inputs, and none was named.
    NoPorts,
    /// No port matches the name asked for.
    NoSuchPort {
        /// The name asked for.
        wanted: String,
        /// The ports present, so the player can choose one; empty where there are none.
        available: Vec<String>,
    },
    /// The port is present and would not open.
    WouldNotOpen {
        /// The port's name.
        port: String,
        /// What the MIDI system said.
        because: midir::ConnectErrorKind,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoMidi {
                wanted: None,
                because,
            } => write!(out, "MIDI could not start: {because}"),
            Self::NoMidi {
                wanted: Some(wanted),
                because,
            } => write!(
                out,
                "MIDI input {wanted} could not be opened, because the MIDI system is unavailable: \
                 {because}"
            ),
            Self::NoPorts => write!(
                out,
                "No MIDI input found. Check the keyboard is connected and switched on."
            ),
            Self::NoSuchPort { wanted, available } => {
                if available.is_empty() {
                    write!(
                        out,
                        "MIDI input {wanted} not found. No MIDI inputs are available."
                    )
                } else {
                    write!(
                        out,
                        "MIDI input {wanted} not found. Available: {}",
                        available.join(", ")
                    )
                }
            }
            Self::WouldNotOpen { port, because } => write!(
                out,
                "MIDI input {port} could not be opened: {because}. Check it is still connected."
            ),
        }
    }
}

/// The MIDI system's error is in the message and is not also given as the source, so that a
/// report walking the chain of causes prints it once; see the crate's documentation. `midir`
/// gives the kind of a connection failure as a value with no `Error` impl, so the message is the
/// one place every cause can go.
impl std::error::Error for Error {}

/// An open MIDI input.
///
/// Dropping this closes the connection and releases the port, so another program can use the
/// keyboard without this one being restarted.
pub struct Listening {
    /// Held so that the connection lives as long as this value. Dropping it releases the port.
    connection: Option<MidiInputConnection<Arc<Events>>>,
    port: String,
}

impl fmt::Debug for Listening {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Listening")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl Listening {
    /// The port's name, for telling the player which keyboard is being read.
    #[must_use]
    pub fn port(&self) -> &str {
        &self.port
    }

    /// Closes the connection and releases the port now. The same as dropping it, named for a
    /// caller that wants the release to be visible.
    ///
    /// implements: CAP.IO.MIDI.LISTEN
    pub fn close(self) {
        drop(self);
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.take() {
            connection.close();
        }
    }
}

/// Whether a port is ALSA's "Midi Through" loopback rather than a keyboard.
///
/// The loopback is useful for testing, since another program can send messages into it and this
/// one reads them, but it is never the player's keyboard.
#[must_use]
pub fn is_a_loopback(name: &str) -> bool {
    name.to_lowercase().starts_with("midi through")
}

/// Lists every MIDI input on this machine.
///
/// An empty list is an answer, not a failure, on the same terms as [`crate::audio::outputs`]: no
/// keyboard attached is ordinary, and a MIDI system that will not start is reported by whatever
/// tries to open a port, not by a function that only lists them.
///
/// Every port is listed, including the "Midi Through" loopback: it is a real port, and a player
/// choosing by name may want to see it. Skipping it when choosing on the player's behalf is
/// [`first_keyboard`]'s job, not this function's.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn keyboards() -> Vec<String> {
    let Ok(input) = MidiInput::new("phaisor-synth listing") else {
        return Vec::new();
    };
    input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok())
        .collect()
}

/// The index of a remembered keyboard in a list from [`keyboards`], or `None` where it is absent.
///
/// The keyboard counterpart of [`crate::audio::place_in`], on the same terms: the whole name
/// first, then the name without its client and port numbers. On Linux a port is listed as
/// "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 28:0", and ALSA assigns the closing "28:0"
/// afresh when a keyboard is plugged in, so a keyboard saved at 32:0 can be listed at 28:0 after
/// replugging. Only those numbers are set aside: the rest of the name must be equal, so part of a
/// name, or another port on the same keyboard, is not found.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn place_in(listed: &[String], remembered: &str) -> Option<usize> {
    listed
        .iter()
        .position(|port| port == remembered)
        .or_else(|| {
            let wanted = without_port_numbers(remembered);
            listed
                .iter()
                .position(|port| without_port_numbers(port) == wanted)
        })
}

/// The keyboard to open where none is named: the first entry of a list from [`keyboards`] that is
/// not the loopback, otherwise the first entry, or `None` for an empty list.
///
/// The one rule for choosing on the player's behalf, used by [`Keyboard::First`] when opening a
/// port and by the interface when it sets the initial entry of its keyboard list, so the list never
/// starts on "Midi Through" while a keyboard is attached.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn first_keyboard(listed: &[String]) -> Option<usize> {
    listed
        .iter()
        .position(|name| !is_a_loopback(name))
        .or_else(|| (!listed.is_empty()).then_some(0))
}

/// A port's name without the client and port numbers ALSA ends it with, or the whole name where it
/// does not end that way, as on systems that do not number their ports.
fn without_port_numbers(port: &str) -> &str {
    let Some((name, numbers)) = port.rsplit_once(' ') else {
        return port;
    };
    let is_a_number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    match numbers.split_once(':') {
        Some((client, port_number)) if is_a_number(client) && is_a_number(port_number) => name,
        _ => port,
    }
}

/// Chooses the port [`listen`] opens and returns its index in `names`, the names of the ports
/// present: with a name asked for, the first port whose name contains it, ignoring case; with none,
/// the port [`first_keyboard`] picks.
///
/// Kept apart from opening the port so that every outcome can be tested without a MIDI system.
///
/// # Errors
///
/// [`Error::NoSuchPort`], naming `wanted` and listing `names`, where no name contains it, the list
/// empty or not; [`Error::NoPorts`] where nothing is named and the list is empty.
fn choose_port(wanted: Option<&str>, names: &[String]) -> Result<usize, Error> {
    let Some(wanted) = wanted else {
        return first_keyboard(names).ok_or(Error::NoPorts);
    };
    let lowered = wanted.to_lowercase();
    names
        .iter()
        .position(|name| name.to_lowercase().contains(&lowered))
        .ok_or_else(|| Error::NoSuchPort {
            wanted: wanted.to_owned(),
            available: names.to_vec(),
        })
}

/// Opens a MIDI input and queues every message it sends onto `events`.
///
/// Messages this instrument does not use are parsed and discarded rather than queued, so a stream
/// of unused control changes costs nothing on the audio thread.
///
/// # Errors
///
/// If the MIDI system will not start, if there is no input, if none matches the name asked for,
/// or if the port will not open. Where a name was asked for, every one of these errors names it.
///
/// implements: CAP.IO.MIDI.LISTEN
/// uses: CAP.IO.NOTES
pub fn listen(keyboard: &Keyboard, events: Arc<Events>) -> Result<Listening, Error> {
    let wanted = match keyboard {
        Keyboard::Nothing => {
            return Ok(Listening {
                connection: None,
                port: NO_PORT.to_owned(),
            });
        }
        Keyboard::First => None,
        Keyboard::Named(wanted) => Some(wanted.as_str()),
    };
    let input = MidiInput::new("phaisor-synth").map_err(|because| Error::NoMidi {
        wanted: wanted.map(str::to_owned),
        because,
    })?;

    let ports = input.ports();
    let mut names: Vec<String> = ports
        .iter()
        .map(|port| {
            input
                .port_name(port)
                .unwrap_or_else(|_| "unnamed".to_owned())
        })
        .collect();
    let chosen = choose_port(wanted, &names)?;
    // `chosen` is an index into `names`, which holds one name per port, so these two lines panic
    // only on a defect, and then on the thread calling `listen`, never the audio thread.
    let port = &ports[chosen];
    let name = names.swap_remove(chosen);

    let connection = input
        .connect(
            port,
            "phaisor-synth keyboard",
            |_when, bytes, events: &mut Arc<Events>| {
                // On the MIDI input's thread. Parsing is cheap, and a message this instrument
                // does not use never reaches the ring buffer.
                events.push(Message::read(bytes));
            },
            events,
        )
        .map_err(|because| Error::WouldNotOpen {
            port: name.clone(),
            because: because.kind(),
        })?;

    Ok(Listening {
        connection: Some(connection),
        port: name,
    })
}

#[cfg(test)]
mod tests;
