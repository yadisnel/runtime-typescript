//! Damaged messages.

use rt_std_net::dns::message::{Type, query, response};
use rt_std_net::dns::name::Name;

use crate::server::{address, alias, reply};

/// A small generator, the same on every run.
struct Noise(u64);

impl Noise {
    /// A number under `limit`.
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 20) % u64::try_from(limit).expect("a small number")).expect("a small number")
    }
}

#[test]
fn a_damaged_message_never_panics() {
    let mut noise = Noise(7);
    let name = Name::parse("www.example.com").expect("a name");
    let asked = query(1, &name, Type::A);
    let good = reply(&asked, 0, &[alias("www.example.com", "a.example.com"), address("a.example.com", 5, "192.0.2.1")]);
    assert_eq!(response(&good, &asked).expect("a response").answers.len(), 2);
    let mut read = 0;
    for _ in 0..200_000 {
        let mut message = good.clone();
        for _ in 0..=noise.below(3) {
            let at = noise.below(message.len());
            message[at] = u8::try_from(noise.below(256)).expect("a byte");
        }
        message.truncate(message.len() - noise.below(2) * noise.below(message.len()));
        read += usize::from(response(&message, &asked).is_some());
    }
    assert!(read > 1000, "some changes leave a good message: {read}");
}
