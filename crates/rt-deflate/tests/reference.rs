//! The reader against one that goes bit by bit, which is slow and plain: the same bytes, the same error and the same end,
//! with good streams, broken ones and any pieces.

mod support;

use rt_deflate::{InflateError, Inflater, Status, deflate};
use rt_types::Rng;
use support::plain::{Plain, read};

/// What a stream gives when it comes in pieces of the lengths that `next` says.
fn in_pieces(stream: &[u8], limit: u64, mut next: impl FnMut() -> usize) -> Plain {
    let (mut inflater, mut out, mut used) = (Inflater::with_limit(limit), Vec::new(), 0);
    while used < stream.len() {
        let end = (used + next()).min(stream.len());
        match inflater.feed(&stream[used..end], &mut out) {
            Ok((count, Status::Done)) => {
                let behind = inflater.take_trailing().len();
                return Plain { out, end: Ok(Some(used + count - behind)) };
            }
            Ok((count, Status::NeedInput)) => {
                assert_eq!(count, end - used, "a stream that goes on takes all of its piece");
                used = end;
            }
            Err(error) => return Plain { out, end: Err(error) },
        }
    }
    Plain { out, end: Ok(None) }
}

/// Compares the two readers with the stream whole, byte by byte and in pieces.
fn check(
    stream: &[u8],
    limit: u64,
    rng: &mut Rng,
    what: &str,
) -> Result<Option<usize>, InflateError> {
    let plain = read(stream, limit);
    let most = 1 + rng.below(5000);
    let ways = [
        ("whole", in_pieces(stream, limit, || usize::MAX >> 1)),
        ("byte by byte", in_pieces(stream, limit, || 1)),
        ("in pieces", in_pieces(stream, limit, || 1 + rng.below(most))),
    ];
    for (way, got) in ways {
        assert_eq!(got.end, plain.end, "{what}, {way}, limit {limit}");
        if got.end.is_ok() {
            assert!(got.out == plain.out, "{what}, {way}: other bytes");
        } else {
            // A stored block over the limit gives as much of it as the pieces say.
            let both = plain.out.len().min(got.out.len());
            assert!(
                plain.out[..both] == got.out[..both],
                "{what}, {way}: other bytes, then the error"
            );
        }
    }
    plain.end
}

/// Text, runs, noise and repetitions from any distance of the window.
fn texts(rng: &mut Rng) -> Vec<Vec<u8>> {
    let words: [&[u8]; 6] =
        [b"the ", b"window ", b"of a stream ", b"\n", b"has 32 KiB, ", b"aaaaaaaaaaaaaaaa"];
    let text = (0..6000).flat_map(|_| words[rng.below(words.len())].to_vec()).collect();
    let mut noise = vec![0; 3000];
    rng.fill(&mut noise);
    let mut far = noise.clone();
    while far.len() < 100_000 {
        let distance = 1 + rng.below(far.len().min(32_768));
        let from = far.len() - distance;
        (0..rng.below(300)).for_each(|at| far.push(far[from + at]));
        far.push(noise[rng.below(noise.len())]);
    }
    vec![Vec::new(), b"a".to_vec(), vec![7; 70_000], text, noise, far]
}

#[test]
fn good_streams_give_their_bytes() {
    let mut rng = Rng::new(1951);
    for text in texts(&mut rng) {
        for level in [0, 1, 6, 9] {
            let stream = [&deflate(&text, level)[..], b"what comes after"].concat();
            let end = check(&stream, u64::MAX, &mut rng, "a good stream");
            assert_eq!(end, Ok(Some(stream.len() - 16)));
        }
    }
}

#[test]
fn a_stream_may_end_anywhere() {
    let mut rng = Rng::new(1952);
    for text in texts(&mut rng) {
        for level in [0, 1, 9] {
            let stream = deflate(&text[..text.len().min(20_000)], level);
            for near in 0..stream.len().min(80) {
                assert_eq!(check(&stream[..near], u64::MAX, &mut rng, "a cut header"), Ok(None));
            }
            for _ in 0..12 {
                let cut = rng.below(stream.len());
                assert_eq!(check(&stream[..cut], u64::MAX, &mut rng, "a cut stream"), Ok(None));
            }
        }
    }
}

#[test]
fn no_stream_passes_its_limit() {
    let mut rng = Rng::new(1953);
    for text in texts(&mut rng) {
        let length = u64::try_from(text.len()).expect("a length");
        for level in [0, 1, 6] {
            let stream = deflate(&text, level);
            assert!(matches!(check(&stream, length, &mut rng, "the exact limit"), Ok(Some(_))));
            for under in [1, 2, 258, 259, 300, length / 2, length] {
                let Some(limit) = length.checked_sub(under.max(1)) else { continue };
                assert_eq!(
                    check(&stream, limit, &mut rng, "a low limit"),
                    Err(InflateError::TooLarge)
                );
            }
        }
    }
}

#[test]
fn broken_streams_give_the_same_error() {
    let mut rng = Rng::new(1954);
    let mut seen = Vec::new();
    for text in texts(&mut rng) {
        let text = &text[..text.len().min(3000)];
        // A length that changes may pass it.
        let limit = 300 + u64::try_from(text.len()).expect("a length");
        for level in [0, 1, 9] {
            let good = deflate(text, level);
            for _ in 0..100 {
                let mut bad = good.clone();
                // Half of them near the start, where the tables are.
                let reach = if rng.chance(0.5) { bad.len().min(100) } else { bad.len() };
                (0..rng.range(1, 4)).for_each(|_| bad[rng.below(reach)] ^= 1 << rng.below(8));
                seen.extend(check(&bad, limit, &mut rng, "a broken stream").err());
            }
        }
    }
    for _ in 0..4000 {
        let mut junk = vec![0; rng.below(200)];
        rng.fill(&mut junk);
        seen.extend(check(&junk, 50_000, &mut rng, "noise").err());
    }
    for error in [
        InflateError::BlockType,
        InflateError::StoredLength,
        InflateError::Header,
        InflateError::Code,
        InflateError::Symbol,
        InflateError::Distance,
        InflateError::TooLarge,
    ] {
        assert!(seen.contains(&error), "no broken stream gave {error:?}");
    }
}

#[test]
fn a_distance_reaches_the_first_byte_and_no_further() {
    let mut rng = Rng::new(1955);
    // A literal `a`, and a repetition of three bytes from a distance of 1 or 2, with the fixed codes.
    for (stream, end) in [
        ([0x4b, 0x04, 0x02, 0x00], Ok(Some(4))),
        ([0x4b, 0x04, 0x22, 0x00], Err(InflateError::Distance)),
    ] {
        assert_eq!(check(&stream, u64::MAX, &mut rng, "a distance"), end);
    }
}
