//! The file of AVIF around the pictures of AV1: the boxes of ISO/IEC 14496-12 and 23008-12 that a still picture needs, in
//! the order in which `avif-serialize` writes them.

/// The number of the picture with the colours.
const COLOR: u16 = 1;
/// The number of the picture with the alpha.
const ALPHA: u16 = 2;
/// The mark of a property that a reader must understand.
const ESSENTIAL: u8 = 0x80;
/// The first byte of the settings of a decoder: a marker and the version.
const AV1_SETTINGS: u8 = 0x81;
/// The level without limits.
const LEVEL: u8 = 31;
/// The colours of sRGB, its curve, the matrix of BT.601 and the whole range of a sample.
const SRGB: [u8; 7] = [0, 1, 0, 13, 0, 6, 0x80];
/// The fields that a place in the file and its length take: four bytes each one.
const PLACES: u8 = 0x44;

/// What the boxes say of a picture.
pub struct Picture<'a> {
    /// Its data of AV1.
    pub data: &'a [u8],
    /// The profile of AV1 that it uses.
    pub profile: u8,
}

/// The file of an image of `width` by `height` whose samples have ten bits: its colours without a smaller size for any of
/// them, and its alpha when it has one.
pub fn file(color: &Picture<'_>, alpha: Option<&Picture<'_>>, width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    framed(&mut out, *b"ftyp", |out| {
        out.extend_from_slice(b"avif\0\0\0\0mif1miaf");
    });
    let mut places = Vec::new();
    full(&mut out, *b"meta", 0, |out| {
        handler(out);
        full(out, *b"pitm", 0, |out| short(out, COLOR));
        places = locations(out, color, alpha);
        items(out, alpha.is_some());
        properties(out, color, alpha, width, height);
    });
    framed(&mut out, *b"mdat", |out| {
        // The alpha goes first: with it, the part of the colours that has arrived is already an image.
        let data = alpha.map(|picture| (ALPHA, picture)).into_iter().chain([(COLOR, color)]);
        for ((_, picture), place) in data.zip(&places) {
            let start = length(out.len());
            out[*place..*place + 4].copy_from_slice(&start.to_be_bytes());
            out.extend_from_slice(picture.data);
        }
    });
    out
}

/// Says that the file has a picture.
fn handler(out: &mut Vec<u8>) {
    full(out, *b"hdlr", 0, |out| {
        out.extend_from_slice(b"\0\0\0\0pict");
        out.extend_from_slice(&[0; 13]);
    });
}

/// Where the data of each picture is. It gives the places of `out` where the start of each one goes.
fn locations(out: &mut Vec<u8>, color: &Picture<'_>, alpha: Option<&Picture<'_>>) -> Vec<usize> {
    let mut places = Vec::new();
    full(out, *b"iloc", 0, |out| {
        out.extend_from_slice(&[PLACES, 0]);
        short(out, 1 + u16::from(alpha.is_some()));
        for (item, picture) in alpha.map(|picture| (ALPHA, picture)).into_iter().chain([(COLOR, color)]) {
            short(out, item);
            short(out, 0);
            short(out, 1);
            places.push(out.len());
            word(out, 0);
            word(out, length(picture.data.len()));
        }
    });
    places
}

/// The pictures of the file, and that one is the alpha of the other.
fn items(out: &mut Vec<u8>, alpha: bool) {
    let count = 1 + u16::from(alpha);
    full(out, *b"iinf", 0, |out| {
        short(out, count);
        for item in COLOR..=count {
            full(out, *b"infe", 2, |out| {
                short(out, item);
                short(out, 0);
                out.extend_from_slice(b"av01\0");
            });
        }
    });
    if alpha {
        full(out, *b"iref", 0, |out| {
            framed(out, *b"auxl", |out| {
                short(out, ALPHA);
                short(out, 1);
                short(out, COLOR);
            });
        });
    }
}

/// The properties of the pictures, and which ones each of them has.
fn properties(out: &mut Vec<u8>, color: &Picture<'_>, alpha: Option<&Picture<'_>>, width: u32, height: u32) {
    framed(out, *b"iprp", |out| {
        framed(out, *b"ipco", |out| {
            full(out, *b"ispe", 0, |out| {
                word(out, width);
                word(out, height);
            });
            settings(out, color.profile, 0);
            full(out, *b"pixi", 0, |out| out.extend_from_slice(&[3, 10, 10, 10]));
            framed(out, *b"colr", |out| {
                out.extend_from_slice(b"nclx");
                out.extend_from_slice(&SRGB);
            });
            if let Some(alpha) = alpha {
                // One plane, which AV1 counts as one with its colours at half the size.
                settings(out, alpha.profile, 0b1_1100);
                full(out, *b"pixi", 0, |out| out.extend_from_slice(&[1, 10]));
                full(out, *b"auxC", 0, |out| {
                    out.extend_from_slice(b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\0");
                });
            }
        });
        full(out, *b"ipma", 0, |out| {
            word(out, 1 + u32::from(alpha.is_some()));
            owned(out, COLOR, [1, 2 | ESSENTIAL, 3, 4]);
            if alpha.is_some() {
                owned(out, ALPHA, [1, 5 | ESSENTIAL, 6, 7]);
            }
        });
    });
}

/// The settings that the decoder of a picture needs, with the `planes` that it has.
fn settings(out: &mut Vec<u8>, profile: u8, planes: u8) {
    const TEN_BITS: u8 = 0x40;
    framed(out, *b"av1C", |out| {
        out.extend_from_slice(&[AV1_SETTINGS, profile << 5 | LEVEL, TEN_BITS | planes, 0]);
    });
}

/// The `properties` of a picture by their order in the file.
fn owned(out: &mut Vec<u8>, item: u16, properties: [u8; 4]) {
    short(out, item);
    out.push(4);
    out.extend_from_slice(&properties);
}

/// A box with a version and no flags.
fn full(out: &mut Vec<u8>, name: [u8; 4], version: u8, inside: impl FnOnce(&mut Vec<u8>)) {
    framed(out, name, |out| {
        out.extend_from_slice(&[version, 0, 0, 0]);
        inside(out);
    });
}

/// A box: its length, its name and what `inside` writes.
fn framed(out: &mut Vec<u8>, name: [u8; 4], inside: impl FnOnce(&mut Vec<u8>)) {
    let start = out.len();
    word(out, 0);
    out.extend_from_slice(&name);
    inside(out);
    let size = length(out.len() - start);
    out[start..start + 4].copy_from_slice(&size.to_be_bytes());
}

fn short(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_be_bytes());
}

fn word(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_be_bytes());
}

/// A length as the file has it. A picture of 65,535 by 65,535 pixels at the best quality is the only way to more.
fn length(bytes: usize) -> u32 {
    u32::try_from(bytes).expect("a file of AVIF of less than 4 GiB")
}
