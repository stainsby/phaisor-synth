//! Which parts of an image are one flat colour.
//!
//! Capability `CAP.TOOLING.DEMO.INSPECT`.
//!
//! A screenshot has to be checkable without anybody looking at it, and checking that a file exists
//! and has the right size is not enough: a valid image file of exactly the right size can contain
//! nothing at all. A control that has drawn is never one flat colour: a dial has its rings, a button
//! its label or icon, a graph its line. A part of the screen that failed to draw is exactly one. So
//! the check here is which of the rectangles where controls should be are one flat colour.
//!
//! It takes milliseconds, which is why it runs in the test suite, while producing an image takes
//! seconds.
//!
//! Images are read as binary PGM or PPM, the simplest image formats, which `ImageMagick` produces
//! from any image with `convert image.png image.ppm`. No image library is used: the format is a
//! short text header followed by raw bytes, and comparing pixels is comparing bytes.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::convert::to_count;

#[cfg(test)]
mod tests;

/// A rectangle of an image, in pixels from its top-left corner.
///
/// Fractional, because a screen that has been scaled reports where it drew in fractions of a
/// pixel; each edge is rounded to the nearest pixel when it is read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// The left edge.
    pub x: f64,
    /// The top edge.
    pub y: f64,
    /// The width.
    pub width: f64,
    /// The height.
    pub height: f64,
}

/// Why an image could not be read, naming the file.
#[derive(Debug)]
pub enum Error {
    /// The file could not be read.
    Unreadable {
        /// The image file.
        image: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// The file was read and is not a binary PGM or PPM with one byte per value.
    NotAnImage {
        /// The image file.
        image: PathBuf,
        /// What is wrong with it.
        why: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable { image, source } => write!(out, "{}: {source}", image.display()),
            Self::NotAnImage { image, why } => write!(out, "{}: {why}", image.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable { source, .. } => Some(source),
            Self::NotAnImage { .. } => None,
        }
    }
}

/// The indices of the given rectangles that hold a single flat colour.
///
/// Each rectangle is read `inset` pixels in from every edge, so a border drawn round an empty box
/// does not count as content. A control that has drawn is never one flat colour: a dial has its
/// rings, a button its label or icon, a graph its line. A region of the screen that failed to draw
/// is exactly one flat colour. A rectangle too small to read after the inset, or lying outside the
/// image, is reported rather than passed.
///
/// implements: CAP.TOOLING.DEMO.INSPECT
///
/// # Errors
///
/// If the file cannot be read, or is not a binary PGM or PPM, naming the file.
pub fn flat_regions(image: &Path, regions: &[Region], inset: usize) -> Result<Vec<usize>, Error> {
    let picture = picture_in(image)?;
    let mut flat = Vec::new();
    for (index, region) in regions.iter().enumerate() {
        let left = pixel_edge(region.x) + inset;
        let top = pixel_edge(region.y) + inset;
        let right = pixel_edge(region.x + region.width);
        let bottom = pixel_edge(region.y + region.height);
        if right <= left + inset
            || bottom <= top + inset
            || right > picture.width
            || bottom > picture.height
        {
            flat.push(index);
            continue;
        }
        let first = picture.pixel(left, top);
        let varied = (top..bottom - inset)
            .any(|row| (left..right - inset).any(|column| picture.pixel(column, row) != first));
        if !varied {
            flat.push(index);
        }
    }
    Ok(flat)
}

/// An edge given in fractional pixels, as the nearest whole pixel, and 0 for anything left of or
/// above the image.
fn pixel_edge(at: f64) -> usize {
    to_count(at.round())
}

/// The image a file holds, or an error naming the file and the reason.
fn picture_in(image: &Path) -> Result<Picture, Error> {
    let bytes = std::fs::read(image).map_err(|source| Error::Unreadable {
        image: image.to_owned(),
        source,
    })?;
    parse_netpbm(&bytes).map_err(|why| Error::NotAnImage {
        image: image.to_owned(),
        why,
    })
}

/// A decoded image: one value per pixel per channel, with its dimensions.
struct Picture {
    width: usize,
    height: usize,
    /// Values per pixel: 1 for greyscale, 3 for RGB.
    channels: usize,
    values: Vec<u8>,
}

impl Picture {
    /// The values of the pixel at `x` across and `y` down: one for greyscale, three for RGB.
    ///
    /// Empty outside the image, which no caller here asks for.
    fn pixel(&self, x: usize, y: usize) -> &[u8] {
        let start = (y * self.width + x) * self.channels;
        self.values.get(start..start + self.channels).unwrap_or(&[])
    }
}

/// Reads a binary PGM (P5) or PPM (P6), or says what is wrong with it.
fn parse_netpbm(bytes: &[u8]) -> Result<Picture, &'static str> {
    let channels = match bytes.get(..2) {
        Some(b"P5") => 1,
        Some(b"P6") => 3,
        _ => {
            return Err(
                "not a binary PGM or PPM; convert the image with `convert image.png image.ppm`",
            );
        }
    };

    // Three numbers follow the magic number: width, height and maximum value. Comment lines begin
    // with '#' and are skipped, as the format allows.
    let mut numbers = [0_usize; 3];
    let mut read = 0;
    let mut at = 2_usize;
    while read < numbers.len() {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        if bytes.get(at) == Some(&b'#') {
            while bytes.get(at).is_some_and(|&byte| byte != b'\n') {
                at += 1;
            }
            continue;
        }
        let from = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if from == at {
            return Err("the image header ended before its three numbers");
        }
        numbers[read] = std::str::from_utf8(&bytes[from..at])
            .ok()
            .and_then(|text| text.parse().ok())
            .ok_or("a header number would not parse")?;
        read += 1;
    }
    // Exactly one whitespace byte separates the header from the pixels.
    at += 1;

    let [width, height, largest] = numbers;
    if largest > 255 {
        return Err("only images with one byte per value are read here");
    }
    let values = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(channels))
        .and_then(|needed| bytes.get(at..at.checked_add(needed)?))
        .ok_or("the image holds fewer pixels than its header claims")?
        .to_vec();

    Ok(Picture {
        width,
        height,
        channels,
        values,
    })
}
