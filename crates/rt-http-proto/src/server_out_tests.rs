#![cfg_attr(coverage, coverage(off))]

use super::*;

/// The pieces of `output`, which is empty after.
fn pieces(output: &mut Output) -> Vec<Vec<u8>> {
    let pieces = std::iter::from_fn(|| Some(output.take()).filter(|piece| !piece.is_empty()));
    let pieces = pieces.collect();
    assert_eq!((output.is_empty(), output.len()), (true, 0));
    pieces
}

#[test]
fn small_pieces_go_together() {
    let mut output = Output::default();
    for bytes in [&b"a"[..], b"", b"bc"] {
        output.push(bytes.to_vec());
    }
    assert_eq!((output.len(), output.is_empty()), (3, false));
    assert_eq!(pieces(&mut output), [b"abc"]);
    output.push(Vec::new());
    assert!(output.is_empty());
    for _ in 0..3 {
        output.push(vec![7; JOINED / 2]);
    }
    let lengths: Vec<usize> = pieces(&mut output).iter().map(Vec::len).collect();
    assert_eq!(lengths, [JOINED, JOINED / 2]);
}

#[test]
fn a_large_piece_is_not_copied() {
    let large = vec![1; JOINED + 1];
    let at = large.as_ptr();
    let (mut output, mut other) = (Output::default(), Output::default());
    output.push(b"before".to_vec());
    other.push(b"head".to_vec());
    other.push(large);
    other.push(b"after".to_vec());
    output.append(&mut other);
    assert_eq!((other.is_empty(), other.len()), (true, 0));
    assert_eq!(output.len(), 6 + 4 + JOINED + 1 + 5);
    let all = pieces(&mut output);
    assert_eq!((&all[0][..], &all[2][..]), (&b"beforehead"[..], &b"after"[..]));
    assert_eq!((all.len(), all[1].as_ptr()), (3, at));
}
