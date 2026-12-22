//! crates: rt-std-net
//! The responses of a DNS server (032 FR-005): any bytes are read or refused without a panic, and what is read answers
//! the query. The first byte chooses the type and the rest is the message after its number.

use rt_std_net::dns::message::{Type, answers, query, response};
use rt_std_net::dns::name::Name;

const TYPES: [Type; 7] = [Type::A, Type::Cname, Type::Ptr, Type::Mx, Type::Txt, Type::Aaaa, Type::Srv];

/// Reads the input as the response to a query of `a.example`.
pub fn fuzz(data: &[u8]) {
    let Some((first, rest)) = data.split_first() else { return };
    let name = Name::parse("a.example").expect("a name");
    let asked = query(0x1234, &name, TYPES[usize::from(*first) % TYPES.len()]);
    let message = [&[0x12, 0x34], rest].concat();
    let found = response(&message, &asked);
    assert_eq!(found.is_some(), answers(&message, &asked));
    for record in found.iter().flat_map(|found| &found.answers) {
        assert!(record.ttl >> 31 == 0 && record.name.as_bytes().len() <= 255);
        assert!(!record.name.to_string().is_empty());
    }
}
