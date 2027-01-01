//! How many times a file may go over its image.

use rt_jpeg::{Decoder, Error};

/// The most scans of a file.
const MOST_SCANS: usize = 100;

/// A grey image of 8 by 8 pixels with `scans`, whose data has nothing: the decoder takes zeros up to the next marker.
fn file(scans: usize) -> Vec<u8> {
    let mut out = vec![0xff, 0xd8];
    let mut segment = |marker: u8, data: &[u8]| {
        out.extend([0xff, marker]);
        out.extend(u16::try_from(data.len() + 2).unwrap().to_be_bytes());
        out.extend(data);
    };
    segment(0xdb, &[&[0][..], &[1; 64]].concat());
    segment(0xc0, &[8, 0, 8, 0, 8, 1, 1, 0x11, 0]);
    // One code of one bit in each table: a difference of zero, and the end of the block.
    for class in [0x00, 0x10] {
        segment(0xc4, &[&[class, 1][..], &[0; 15], &[0]].concat());
    }
    for _ in 0..scans {
        segment(0xda, &[1, 1, 0, 0, 63, 0]);
    }
    out.extend([0xff, 0xd9]);
    out
}

#[test]
fn a_file_has_a_most_number_of_scans() {
    for scans in [1, MOST_SCANS] {
        let bytes = file(scans);
        assert_eq!(Decoder::new(&*bytes).decode().unwrap(), [128; 64], "{scans} scans");
    }
    let bytes = file(MOST_SCANS + 1);
    let error = Decoder::new(&*bytes).decode().unwrap_err();
    assert!(matches!(&error, Error::Format(what) if what == "a file with too many scans"), "{error}");
}
