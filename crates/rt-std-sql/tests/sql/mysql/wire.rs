//! Packets that are longer than a part.

use rt_std_sql::mysql::wire::{Decoder, Malformed};

const PART: usize = 0xFF_FFFF;

#[test]
fn a_long_packet_goes_in_parts() {
    for (length, parts) in [(0, 1), (PART - 1, 1), (PART, 2), (PART + 5, 2)] {
        let mut out = Vec::new();
        let mut writer = Decoder::default();
        writer.sequence = 255;
        writer.write(&vec![7; length], &mut out);
        assert_eq!(
            (out.len(), out[3], writer.sequence),
            (length + parts * 4, 255, u8::try_from(parts - 1).expect("a number"))
        );
        let mut reader = Decoder::default();
        reader.sequence = 255;
        let (first, last) = out.split_at(out.len() - 1);
        reader.feed(first);
        assert_eq!(reader.next_packet(), Ok(None));
        reader.feed(last);
        assert_eq!(reader.next_packet().map(|packet| packet.map(|packet| packet.len())), Ok(Some(length)));
        assert!(reader.is_empty());
    }
    assert_eq!(Malformed.to_string(), "the server sent bytes that are not of the protocol of MySQL");
}

#[test]
fn a_packet_has_a_limit() {
    let mut out = Vec::new();
    Decoder::default().write(&vec![0; PART], &mut out);
    let part = &mut out[..PART + 4];
    let mut reader = Decoder::default();
    for number in 0..64 {
        part[3] = number;
        reader.feed(part);
        assert_eq!(reader.next_packet(), Ok(None));
    }
    part[3] = 64;
    reader.feed(part);
    assert_eq!(reader.next_packet(), Err(Malformed), "more than 1 GiB");
}
