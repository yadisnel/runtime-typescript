//! The functions of `CompressionStream` and `DecompressionStream`, which `rt-std-web` computes. What a
//! stream keeps between two chunks is in the core, under a number.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use rt_std_web::compress::{Decoder, Encoder, Format, Malformed};

use crate::bytes::bytes_of;
use crate::entry::{EntryPoint, named, object};

enum Work {
    Encode(Encoder),
    Decode(Decoder),
}

struct Codec {
    work: Work,
    /// What the last chunk gave, until the program takes it.
    out: Vec<u8>,
}

impl Codec {
    /// The size of what `result` left in `out`; less than zero, and one less, when the input is malformed.
    fn told(&self, result: Result<(), Malformed>) -> i64 {
        let size = i64::try_from(self.out.len()).unwrap_or(i64::MAX);
        if result.is_ok() { size } else { -size - 1 }
    }
}

thread_local! {
    /// The streams of the core that have not ended, by their number.
    static OPEN: RefCell<HashMap<i64, Codec>> = RefCell::default();
    /// The number of the last one. None is used twice.
    static LAST: Cell<i64> = const { Cell::new(0) };
}

/// What `run` gives of the stream `id`, or 0 when it is over.
fn with(id: i64, run: impl FnOnce(&mut Codec) -> i64) -> i64 {
    OPEN.with_borrow_mut(|open| open.get_mut(&id).map_or(0, run))
}

/// A place that compiled code checked.
fn place(value: i64) -> usize {
    usize::try_from(value).expect("rt: compiled code passed a negative place")
}

/// A new stream of the format with the number `format`, which decompresses when `decodes` is not 0. Gives its number.
#[unsafe(no_mangle)]
pub extern "C" fn rt_compression_open(format: i64, decodes: u8) -> i64 {
    let format = Format::ALL[place(format)];
    let work = if decodes == 0 { Work::Encode(Encoder::new(format)) } else { Work::Decode(Decoder::new(format)) };
    let id = LAST.get() + 1;
    LAST.set(id);
    OPEN.with_borrow_mut(|open| open.insert(id, Codec { work, out: Vec::new() }));
    id
}

/// Gives the stream `id` the bytes of `input` from `start` to `end`. Gives how many bytes `rt_compression_take` has
/// then, or that number changed of sign less 1 when the input is malformed. A stream that decompresses stops at 1 MiB,
/// or less than another one after it: when it gives that much, a call with no bytes goes on with the input that is
/// left.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_compression_feed(id: i64, input: *mut u8, start: i64, end: i64) -> i64 {
    // SAFETY: the contract of this function: an array of bytes, which nothing writes during the call.
    let input = unsafe { &bytes_of(object(input))[place(start)..place(end)] };
    with(id, |codec| {
        codec.out.clear();
        let result = match &mut codec.work {
            Work::Encode(encoder) => {
                encoder.feed(input, &mut codec.out);
                Ok(())
            }
            Work::Decode(decoder) => {
                decoder.give(input);
                decoder.step(&mut codec.out).map(|_| ())
            }
        };
        codec.told(result)
    })
}

/// Ends the input of the stream `id`. Gives the same as `rt_compression_feed`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_compression_finish(id: i64) -> i64 {
    with(id, |codec| {
        codec.out.clear();
        let result = match &mut codec.work {
            Work::Encode(encoder) => {
                encoder.finish(&mut codec.out);
                Ok(())
            }
            Work::Decode(decoder) => decoder.finish(),
        };
        codec.told(result)
    })
}

/// Copies to `to`, an array of their size, the bytes that the last call left in the stream `id`.
///
/// # Safety
///
/// See the module.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_compression_take(id: i64, to: *mut u8) {
    // SAFETY: the contract of this function.
    let to = unsafe { bytes_of(object(to)) };
    with(id, |codec| {
        to.copy_from_slice(&codec.out);
        codec.out = Vec::new();
        0
    });
}

/// Leaves the stream `id`, which may be over.
#[unsafe(no_mangle)]
pub extern "C" fn rt_compression_close(id: i64) {
    OPEN.with_borrow_mut(|open| open.remove(&id));
}

pub(crate) fn compression_entry_points() -> [EntryPoint; 5] {
    named![rt_compression_close, rt_compression_feed, rt_compression_finish, rt_compression_open, rt_compression_take]
}
