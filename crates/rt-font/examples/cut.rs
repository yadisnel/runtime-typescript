//! Cuts a font to the characters of a text: `cut <font> <text> <out.woff2> <out.ttf>`.

use std::collections::BTreeSet;
use std::error::Error;
use std::{env, fs};

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [font, text, packed, plain] = arguments.as_slice() else {
        return Err("usage: cut <font> <text> <out.woff2> <out.ttf>".into());
    };
    let characters: BTreeSet<char> = text.chars().collect();
    let font = rt_font::Font::read(&fs::read(font)?)?.subset(&characters)?;
    fs::write(packed, font.woff2())?;
    fs::write(plain, font.sfnt())?;
    Ok(())
}
