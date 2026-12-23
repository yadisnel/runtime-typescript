//! The images of constants are objects the runtime reads (012 FR-004).

use std::ptr::NonNull;

use rt_abi::image::{self, BigIntImage};
use rt_abi::string::JsString;
use rt_abi::string_object::{self, Literal, StringObject};
use rt_abi::{bigint, header::Region, object::header};

/// An image at an address a constant can have.
struct Placed(Vec<u128>);

impl Placed {
    fn new(image: &[u8]) -> Self {
        let words = image.chunks(16).map(|chunk| {
            let mut bytes = [0; 16];
            bytes[..chunk.len()].copy_from_slice(chunk);
            u128::from_ne_bytes(bytes)
        });
        Self(words.collect())
    }

    fn object(&self) -> NonNull<u8> {
        NonNull::from(self.0.as_slice()).cast()
    }
}

#[test]
fn a_string_is_read_as_the_runtime_makes_it() {
    // "é", an emoji of two UTF-16 units and a lone surrogate in WTF-8.
    let mixed = ["é😀".as_bytes(), &[0xED, 0xA0, 0x80]].concat();
    for text in [&b""[..], b"total", &mixed] {
        let placed = Placed::new(&image::string(text).expect("an image"));
        // SAFETY: the image is a whole string, alive during the test.
        let (bytes, fields, header) = unsafe {
            let object = placed.object();
            (string_object::bytes(object), object.cast::<StringObject>().as_ref(), header(object))
        };
        assert_eq!(bytes, text);
        assert_eq!((header.region(), fields.index.is_null()), (Region::ReadOnly, true));
        if let Ok(made) = JsString::from_utf8(text) {
            assert_eq!((fields.utf16_length, fields.flags, fields.hash), (made.len(), made.flags(), made.hash()));
        }
    }
    let lone = image::string(&mixed).expect("an image");
    assert_eq!(&lone[12..20], [4, 0, 0, 0, 2, 0, 0, 0], "four units, and the flag of the lone surrogate");
}

#[test]
fn a_string_is_the_literal_of_the_runtime() {
    static TOTAL: Literal<5> = Literal::ascii(b"total");
    let image = image::string(b"total").expect("an image");
    // SAFETY: a literal of 32 bytes of fields and 5 of text.
    assert_eq!(image, unsafe { std::slice::from_raw_parts(TOTAL.object(), 37) });
}

#[test]
fn a_bigint_is_inline_or_an_object_with_its_limbs() {
    assert_eq!(image::bigint("-12"), bigint::inline(-12).map(BigIntImage::Inline));
    assert_eq!(image::bigint("2305843009213693951"), bigint::inline(bigint::INLINE_MAX).map(BigIntImage::Inline));
    for digits in ["2305843009213693952", "-36893488147419103232", "340282366920938463463374607431768211456"] {
        let Some(BigIntImage::Limbs(image)) = image::bigint(digits) else { panic!("{digits} has limbs") };
        let placed = Placed::new(&image);
        let word = placed.object().expose_provenance().get() as u64;
        // SAFETY: the image is a whole object, alive during the test.
        assert_eq!(unsafe { bigint::to_string(word, 10) }.as_deref(), Ok(digits));
    }
    assert_eq!(image::bigint("12n"), None);
}

#[test]
fn the_bytes_of_the_runtime_follow_their_length() {
    for bytes in [&b""[..], b"tables", &[0, 255, 7]] {
        let placed = Placed::new(&image::bytes(bytes));
        let object = placed.object();
        // SAFETY: an image that outlives the reads.
        assert_eq!(unsafe { image::constant_bytes(object) }, bytes);
        // SAFETY: as above.
        assert_eq!(unsafe { header(object) }.region(), Region::ReadOnly);
    }
}
