//! Tests for `CAP.TOOLING.DEMO.INSPECT`.
//!
//! Every case is built here rather than read from a file, so the tests need no fixtures and no
//! image tool. An image with a known fault is easier to build than to find.

use super::{Region, flat_regions};
use phaisor_test_support::Scratch;

/// A rectangle at `x` across and `y` down, `width` by `height`, in pixels.
fn region(x: f64, y: f64, width: f64, height: f64) -> Region {
    Region {
        x,
        y,
        width,
        height,
    }
}

/// Writes a colour image as binary PPM (P6), three bytes per pixel, whose pixels a closure sets.
fn write_colour(
    path: &std::path::Path,
    (width, height): (usize, usize),
    pixel: impl Fn(usize, usize) -> [u8; 3],
) {
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    for y in 0..height {
        for x in 0..width {
            bytes.extend_from_slice(&pixel(x, y));
        }
    }
    std::fs::write(path, bytes).expect("the image is written");
}

/// A flat rectangle is found and a marked one is not, a border around an empty box does not count
/// as content, and a rectangle outside the image is reported as flat.
#[test]
fn a_flat_region_is_found_and_a_drawn_one_is_not() {
    // 20 × 20, grey 50 everywhere; a 10 × 10 box at (2, 2) with a border of 200 and an empty
    // inside; and a mark of 200 at (15, 15) inside a second, 8 × 8 box at (12, 12).
    let (w, h) = (20usize, 20usize);
    let mut values = vec![50u8; w * h];
    for i in 2..12 {
        for j in [2usize, 11] {
            values[j * w + i] = 200;
            values[i * w + j] = 200;
        }
    }
    values[15 * w + 15] = 200;
    let mut bytes = format!("P5\n{w} {h}\n255\n").into_bytes();
    bytes.extend_from_slice(&values);
    let directory = phaisor_test_support::Scratch::new("flat-regions");
    let path = directory.join("flat-regions.pgm");
    std::fs::write(&path, bytes).expect("writable");

    let regions = [
        region(2.0, 2.0, 10.0, 10.0),
        region(12.0, 12.0, 8.0, 8.0),
        region(30.0, 30.0, 5.0, 5.0),
    ];
    let flat = flat_regions(&path, &regions, 2).expect("readable");
    assert_eq!(
        flat,
        vec![0, 2],
        "the bordered empty box and the box outside the picture are flat; the marked one is not"
    );
}

/// A colour image is searched as a greyscale one is: a rectangle of one colour is flat, and one
/// holding two colours is not, though the two have the same sum over their three channels.
///
/// A screenshot of the running instrument is three-channel, and the case above is greyscale, so
/// without this one the test suite would never put a colour image through `flat_regions`.
#[test]
fn a_flat_region_is_found_in_a_colour_image_too() {
    let directory = Scratch::new("flat-regions-colour");
    let path = directory.join("panels.ppm");
    // 16 × 8: the left half one blue throughout; the right half a checkerboard of two colours
    // whose channels differ, so only a comparison of every channel tells them apart.
    write_colour(&path, (16, 8), |x, y| {
        if x < 8 {
            [30, 60, 200]
        } else if (x + y) % 2 == 0 {
            [200, 40, 50]
        } else {
            [50, 200, 40]
        }
    });

    let flat = flat_regions(
        &path,
        &[region(0.0, 0.0, 8.0, 8.0), region(8.0, 0.0, 8.0, 8.0)],
        1,
    )
    .expect("a colour image is read");
    assert_eq!(
        flat,
        vec![0],
        "the one-colour half is flat and the two-colour half is not"
    );
}

/// An image that cannot be searched gives an error naming the file, whether the file is missing or
/// is not an image.
#[test]
fn an_image_that_cannot_be_searched_is_an_error_naming_the_file() {
    let directory = Scratch::new("inspect-named");
    let missing = directory.join("not there.ppm");
    let text = directory.join("not an image.txt");
    std::fs::write(&text, b"this is not a picture").expect("the file is written");
    let anywhere = [region(0.0, 0.0, 1.0, 1.0)];
    for (what, file) in [("missing", &missing), ("not an image", &text)] {
        let said = flat_regions(file, &anywhere, 0)
            .err()
            .map(|fault| fault.to_string())
            .unwrap_or_default();
        assert!(
            said.contains(&file.display().to_string()),
            "{what}: the error must name {}, and said {said:?}",
            file.display()
        );
    }
}
