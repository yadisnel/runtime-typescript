//! What `compress` of `rt:http` asks to encode the body of an answer a piece at a time. The encoders that have
//! not ended are in their core, under a number.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use rt_compress::zstd;
use rt_std_web::compress::{Encoder, Format};

/// An encoder of one of the codings of HTTP.
#[derive(Debug)]
enum Coding {
    /// Brotli and gzip.
    Web(Encoder),
    Zstd(Box<zstd::Encoder>),
}

impl Coding {
    fn feed(&mut self, piece: &[u8], after: After, out: &mut Vec<u8>) {
        match self {
            Self::Web(encoder) => {
                encoder.feed(piece, out);
                match after {
                    After::Wait => {}
                    After::Flush => encoder.flush(out),
                    After::End => encoder.finish(out),
                }
            }
            Self::Zstd(encoder) => {
                encoder.feed(piece, out);
                match after {
                    After::Wait => {}
                    After::Flush => encoder.flush(out),
                    After::End => encoder.finish(out),
                }
            }
        }
    }
}

/// What to do after a piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Wait for the next one.
    Wait,
    /// Give all that the client needs to read it: the next one may take long.
    Flush,
    /// End the body.
    End,
}

impl After {
    /// The one with the number `number` in `std/web/coding.ts`.
    #[must_use]
    pub fn of(number: i64) -> Self {
        match number {
            0 => Self::Wait,
            1 => Self::Flush,
            _ => Self::End,
        }
    }
}

thread_local! {
    static OPEN: RefCell<HashMap<i64, Coding>> = RefCell::default();
    /// The number of the last one. None is used twice.
    static LAST: Cell<i64> = const { Cell::new(0) };
}

/// A new encoder of the coding `name` with a level from 1 to 9, which zstd does not have. Gives its number; nothing for a
/// name that is of no coding.
#[must_use]
pub fn begin(name: &str, level: u8) -> Option<i64> {
    let coding = match name {
        "br" => Coding::Web(Encoder::with_level(Format::Brotli, level)),
        "gzip" => Coding::Web(Encoder::with_level(Format::Gzip, level)),
        "zstd" => Coding::Zstd(Box::default()),
        _ => return None,
    };
    Some(opened(coding))
}

/// An encoder that goes on with an answer in `format` whose first part is `before`. Gives its number.
#[must_use]
pub fn follow(format: Format, before: &[u8]) -> Option<i64> {
    Encoder::following(format, before).map(|encoder| opened(Coding::Web(encoder)))
}

/// Keeps `coding` under a new number.
fn opened(coding: Coding) -> i64 {
    let id = LAST.get() + 1;
    LAST.set(id);
    OPEN.with_borrow_mut(|open| open.insert(id, coding));
    id
}

/// Gives the encoder `id` the bytes `piece`. Gives what is ready; nothing for an encoder that has ended.
#[must_use]
pub fn feed(id: i64, piece: &[u8], after: After) -> Vec<u8> {
    let mut out = Vec::new();
    OPEN.with_borrow_mut(|open| {
        if let Some(coding) = open.get_mut(&id) {
            coding.feed(piece, after, &mut out);
        }
        if after == After::End {
            open.remove(&id);
        }
    });
    out
}

/// Leaves the encoder `id`, which may have ended.
pub fn leave(id: i64) {
    OPEN.with_borrow_mut(|open| open.remove(&id));
}

#[cfg(test)]
mod tests {
    use rt_std_web::compress::Decoder;

    use super::*;

    #[test]
    fn a_client_reads_each_piece_when_it_comes() {
        for (name, format) in [("br", Format::Brotli), ("gzip", Format::Gzip)] {
            let id = begin(name, 6).expect("a coding");
            let (mut decoder, mut plain) = (Decoder::new(format), Vec::new());
            for whole in ["data: one\n\n", "data: one\n\ndata: two\n\n"] {
                let piece = &whole.as_bytes()[plain.len()..];
                decoder.feed(&feed(id, piece, After::Flush), &mut plain).expect("valid bytes");
                assert_eq!(plain, whole.as_bytes(), "{name}");
            }
            decoder.feed(&feed(id, b"", After::End), &mut plain).expect("valid bytes");
            decoder.finish().expect("the end");
        }
    }

    #[test]
    fn a_long_text_gets_shorter() {
        let text = "a line of the text\n".repeat(20_000);
        for name in ["br", "gzip", "zstd"] {
            let id = begin(name, 1).expect("a coding");
            let mut out = feed(id, text.as_bytes(), After::Wait);
            out.extend(feed(id, b"", After::Flush));
            out.extend(feed(id, b"", After::End));
            assert!(out.len() < text.len() / 50, "{name}: {}", out.len());
            if name == "zstd" {
                assert_eq!(zstd::decompress(&out, text.len()).expect("a frame"), text.as_bytes());
            }
        }
    }

    #[test]
    fn an_encoder_that_is_left_gives_nothing() {
        let id = begin("zstd", 1).expect("a coding");
        leave(id);
        assert_eq!(feed(id, b"a", After::End), b"");
        assert_eq!(begin("deflate", 1), None);
        assert_eq!([0, 1, 2].map(After::of), [After::Wait, After::Flush, After::End]);
    }
}
