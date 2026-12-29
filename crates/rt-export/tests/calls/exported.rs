//! A crate as its author writes it.

use std::fmt;

/// The size of an image.
#[rt::export]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    /// In pixels.
    pub width: u32,
    pub height: u32,
}

#[rt::export]
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Empty,
    Circle { radius: f64, tags: Vec<String> },
    Box(Size),
}

#[rt::export]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Red,
    Green,
}

/// A size without pixels.
#[derive(Debug)]
pub struct WrongSize(Size);

impl fmt::Display for WrongSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} × {} is no size", self.0.width, self.0.height)
    }
}

impl rt::ErrorCode for WrongSize {
    fn code(&self) -> &'static str {
        "ERR_IMAGE_SIZE"
    }
}

#[rt::export]
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[rt::export(nocapture)]
pub fn every_number(signed: i64, byte: u8, word: u32, long: u64, short: f32, real: f64) -> f64 {
    let whole = signed + i64::from(byte) + i64::from(word) + i64::try_from(long).expect("small");
    f64::from(i32::try_from(whole).expect("small")) + f64::from(short) + real
}

#[rt::export]
pub fn not(value: bool) -> bool {
    !value
}

#[rt::export]
pub fn nothing() {}

#[rt::export]
pub fn shout(text: &str) -> String {
    text.to_uppercase() + "!"
}

#[rt::export]
pub fn length_of(text: String) -> u32 {
    u32::try_from(text.into_bytes().len()).expect("short")
}

/// The first `width` bytes of an image.
#[rt::export]
pub fn thumbnail(png: &[u8], width: u32) -> Vec<u8> {
    png.iter().copied().take(usize::try_from(width).expect("small")).collect()
}

#[rt::export]
pub fn reversed(bytes: rt::Bytes) -> rt::Bytes {
    Vec::from(bytes).into_iter().rev().collect::<Vec<u8>>().into()
}

#[rt::export]
pub fn fill(bytes: &mut [u8], with: u8) {
    bytes.fill(with);
}

#[rt::export]
pub fn divided(a: i32, b: i32) -> Result<i32, String> {
    a.checked_div(b).ok_or_else(|| "cannot divide by zero".to_owned())
}

#[rt::export]
pub fn checked(size: Size) -> Result<Size, WrongSize> {
    if size.width * size.height == 0 { Err(WrongSize(size)) } else { Ok(size) }
}

#[rt::export]
pub fn scaled(size: Size, by: u32) -> Size {
    Size { width: size.width * by, height: size.height * by }
}

#[rt::export]
pub fn described(shape: Shape) -> String {
    match shape {
        Shape::Empty => "nothing".to_owned(),
        Shape::Circle { radius, tags } => format!("circle {radius} {}", tags.join(",")),
        Shape::Box(size) => format!("box {} × {}", size.width, size.height),
    }
}

#[rt::export]
pub fn next(colour: Colour) -> Colour {
    match colour {
        Colour::Red => Colour::Green,
        Colour::Green => Colour::Red,
    }
}

#[rt::export]
pub fn found(texts: Vec<String>, wanted: &str) -> Option<u32> {
    texts.into_iter().position(|text| text == wanted).and_then(|at| u32::try_from(at).ok())
}

#[rt::export]
pub fn broken(at: u32) -> u32 {
    assert!(at <= 5, "no number {at}");
    at + 1
}

/// The bytes of an image, made smaller on a thread of the pool.
#[rt::export(blocking)]
pub fn thumbnail_later(png: &[u8], name: &str, width: u32) -> Result<Vec<u8>, WrongSize> {
    assert_ne!(name, "broken", "the image is broken");
    if width == 0 {
        return Err(WrongSize(Size { width, height: 1 }));
    }
    Ok(thumbnail(png, width))
}

/// Gives its turn `times` times, and then the text.
#[rt::export]
pub async fn echoed(text: &str, times: u32) -> String {
    for _ in 0..times {
        super::jobs::turn().await;
    }
    text.to_owned()
}

#[rt::export]
pub async fn size_of(text: String) -> Result<Size, String> {
    super::jobs::turn().await;
    if text.is_empty() { Err("no text".to_owned()) } else { Ok(Size { width: 1, height: 2 }) }
}
