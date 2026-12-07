//! Six keys held at velocity 127 stay within full scale on every HOME preset, with Volume at its
//! opening setting (`ST.PLAY.06` criterion 3).
//!
//! The mark on the Volume dial is to be a safe level. Each HOME preset is played through the
//! instrument's own player, with every instrument setting at its opening value, at nine six-note
//! chords across the keyboard, each held 1.5 s; the peak sample must stay below full scale without
//! the output peak limiter acting, and must exceed 0.5 so that the chords are known to have
//! sounded. The chords are open and close voiced, low and high, and in octaves and fifths, which
//! align their partials.
//!
//! The limiter holds anything louder at full scale, so a peak at or above the bound below means
//! the limiter acted: whenever it acts it brings the peak to its ceiling.

use phaisor_tooling::level::peak;

mod playing;
use playing::{key, perform};

/// The nine chords, six keys each, with middle C at 60.
const CHORDS: [(&str, [u8; 6]); 9] = [
    ("C major from C3", [48, 55, 60, 64, 67, 72]),
    ("a cluster from middle C", [60, 62, 64, 65, 67, 69]),
    ("a low spread from C2", [36, 43, 48, 52, 55, 60]),
    ("a high spread from middle C", [60, 64, 67, 72, 76, 79]),
    ("octaves from C1 to C6", [24, 36, 48, 60, 72, 84]),
    ("fifths and octaves", [36, 43, 48, 55, 60, 67]),
    ("a low cluster", [36, 37, 38, 39, 40, 41]),
    ("a high cluster", [84, 85, 86, 87, 88, 89]),
    ("a wide spread", [36, 48, 55, 64, 72, 79]),
];

#[test]
fn six_keys_at_the_opening_volume_stay_inside_the_range() {
    let sounds = phaisor_patch::home::built_in();
    assert!(!sounds.is_empty(), "HOME holds sounds");
    let worst: Vec<(f64, String)> = std::thread::scope(|scope| {
        let running: Vec<_> = sounds
            .iter()
            .map(|sound| {
                scope.spawn(move || {
                    // The preset's file, whose bytes HOME holds
                    // (`home_holds_its_presets_as_given`).
                    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../patch/home")
                        .join(sound.name);
                    let patch = phaisor_patch::load(&file).expect("a HOME sound loads");
                    let mut loudest = (0.0_f64, String::new());
                    for (chord, keys) in CHORDS {
                        let cues: Vec<_> =
                            keys.iter().flat_map(|k| key(*k, 127, 0.0, 1.5)).collect();
                        let reached = peak(&perform(&patch, 2.0, &cues));
                        if reached > loudest.0 {
                            loudest = (reached, format!("{}, {chord}", sound.name));
                        }
                    }
                    loudest
                })
            })
            .collect();
        running
            .into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|why| std::panic::resume_unwind(why))
            })
            .collect()
    });
    let (peak, at) = worst.into_iter().fold((0.0, String::new()), |most, here| {
        if here.0 > most.0 { here } else { most }
    });
    println!("the loudest six keys at the opening volume peak at {peak:.3} of full scale, on {at}");
    assert!(
        peak < phaisor_io::play::limiter::CEILING - 1e-9,
        "six keys at the opening volume peak at {peak:.3} of full scale on {at}, so the output peak \
         limiter had to act on them"
    );
    assert!(peak > 0.5, "the chords were heard: {peak:.3}");
}
