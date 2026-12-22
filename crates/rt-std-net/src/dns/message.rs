//! The messages of the DNS (RFC 1035, section 4).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::dns::name::Name;

const HEADER: usize = 12;
const CLASS_IN: u16 = 1;
const RESPONSE: u16 = 0x8000;
const TRUNCATED: u16 = 0x0200;
const RECURSION: u16 = 0x0100;
/// The bits of the operation, which is zero in a query.
const OPERATION: u16 = 0x7800;
const START_OF_AUTHORITY: u16 = 6;

/// The type of the records to ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Type {
    /// An IPv4 address.
    A = 1,
    /// Another name of the same host.
    Cname = 5,
    /// The name of an address.
    Ptr = 12,
    /// A mail server.
    Mx = 15,
    /// Texts.
    Txt = 16,
    /// An IPv6 address.
    Aaaa = 28,
    /// The host and port of a service.
    Srv = 33,
}

const TYPES: [Type; 7] = [Type::A, Type::Cname, Type::Ptr, Type::Mx, Type::Txt, Type::Aaaa, Type::Srv];

/// The data of a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data {
    /// Of `A` and `AAAA`.
    Address(IpAddr),
    /// Of `CNAME` and `PTR`.
    Name(Name),
    /// Of `MX`.
    Mail {
        /// The lowest goes first.
        priority: u16,
        /// The server.
        exchange: Name,
    },
    /// Of `TXT`. The parts may not be UTF-8.
    Text(Vec<Vec<u8>>),
    /// Of `SRV`.
    Service {
        /// The lowest goes first.
        priority: u16,
        /// The share among those of the same priority.
        weight: u16,
        /// The port.
        port: u16,
        /// The host.
        target: Name,
    },
}

/// A record of an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// Whose it is.
    pub name: Name,
    /// The type.
    pub kind: Type,
    /// The seconds it may be kept.
    pub ttl: u32,
    /// The data.
    pub data: Data,
}

/// The result of a query, as the server says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The name is there, with or without records of the type.
    Good,
    /// The name is not there.
    NoName,
    /// The server failed or refused, with its code.
    Failed(u8),
}

/// The response to a query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Response {
    /// The result.
    pub status: Status,
    /// Whether the message did not have room for everything.
    pub truncated: bool,
    /// The records of the answer whose type is a [`Type`].
    pub answers: Vec<Record>,
    /// The seconds that the absence of records may be kept (RFC 2308).
    pub absent_ttl: Option<u32>,
}

/// The query with the number `id` for the records `kind` of `name`.
#[must_use]
pub fn query(id: u16, name: &Name, kind: Type) -> Vec<u8> {
    let counts = [1, 0, 0, 0];
    let header = [id, RECURSION].into_iter().chain(counts);
    let end = [kind as u16, CLASS_IN];
    let bytes = |numbers: &[u16]| numbers.iter().flat_map(|number| number.to_be_bytes()).collect::<Vec<u8>>();
    [&bytes(&header.collect::<Vec<_>>()), name.as_bytes(), &bytes(&end)].concat()
}

/// Whether `message` is a response to `query`, one that [`query()`] made.
#[must_use]
pub fn answers(message: &[u8], query: &[u8]) -> bool {
    response(message, query).is_some()
}

/// The response in `message` to `query`, one that [`query()`] made. Nothing when it is not a response to it or is damaged.
#[must_use]
pub fn response(message: &[u8], query: &[u8]) -> Option<Response> {
    let mut reader = Reader { message, at: 0 };
    let id = reader.number()?;
    let flags = reader.number()?;
    let counts = [reader.number()?, reader.number()?, reader.number()?, reader.number()?];
    if id.to_be_bytes() != query[..2] || flags & RESPONSE == 0 || flags & OPERATION != 0 {
        return None;
    }
    let status = match flags & 0xf {
        0 => Status::Good,
        3 => Status::NoName,
        code => Status::Failed(u8::try_from(code).ok()?),
    };
    // A server that failed may leave the question out.
    if !(counts[0] == 0 && matches!(status, Status::Failed(_))) {
        if counts[0] != 1 {
            return None;
        }
        let asked = Name::read(query, HEADER)?;
        let question = (reader.name()?, reader.take(4)?);
        if question != (asked.0, &query[asked.1..]) {
            return None;
        }
    }
    let truncated = flags & TRUNCATED != 0;
    let mut response = Response { status, truncated, answers: Vec::new(), absent_ttl: None };
    // What a truncated message has is not used, and its last record may be cut.
    if !truncated && !matches!(status, Status::Failed(_)) {
        for _ in 0..counts[1] {
            response.answers.extend(reader.record()?.0);
        }
        for _ in 0..counts[2] {
            response.absent_ttl = response.absent_ttl.or(reader.record()?.1);
        }
    }
    Some(response)
}

struct Reader<'a> {
    message: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let bytes = self.message.get(self.at..self.at.checked_add(count)?)?;
        self.at += count;
        Some(bytes)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn number(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    fn long(&mut self) -> Option<u32> {
        self.array().map(u32::from_be_bytes)
    }

    fn name(&mut self) -> Option<Name> {
        let (name, after) = Name::read(self.message, self.at)?;
        self.at = after;
        Some(name)
    }

    /// The next record when its type is one of [`Type`], and for how long nothing may be kept when it is the one that
    /// says it.
    fn record(&mut self) -> Option<(Option<Record>, Option<u32>)> {
        let name = self.name()?;
        let (number, class) = (self.number()?, self.number()?);
        // One with the highest bit counts as zero (RFC 2181, section 8).
        let ttl = Some(self.long()?).filter(|ttl| ttl >> 31 == 0).unwrap_or(0);
        let length = usize::from(self.number()?);
        let end = self.at.checked_add(length).filter(|end| *end <= self.message.len())?;
        let kind = TYPES.into_iter().find(|kind| *kind as u16 == number && class == CLASS_IN);
        let found = if let Some(kind) = kind {
            (Some(Record { name, kind, ttl, data: self.data(kind, end)? }), None)
        } else if number == START_OF_AUTHORITY && class == CLASS_IN {
            self.name()?;
            self.name()?;
            self.take(16)?;
            (None, Some(self.long()?.min(ttl)))
        } else {
            self.at = end;
            (None, None)
        };
        (self.at == end).then_some(found)
    }

    fn data(&mut self, kind: Type, end: usize) -> Option<Data> {
        Some(match kind {
            Type::A => Data::Address(Ipv4Addr::from(self.array::<4>()?).into()),
            Type::Aaaa => Data::Address(Ipv6Addr::from(self.array::<16>()?).into()),
            Type::Cname | Type::Ptr => Data::Name(self.name()?),
            Type::Mx => Data::Mail { priority: self.number()?, exchange: self.name()? },
            Type::Srv => Data::Service {
                priority: self.number()?,
                weight: self.number()?,
                port: self.number()?,
                target: self.name()?,
            },
            Type::Txt => {
                let mut parts = Vec::new();
                while self.at < end {
                    let [length] = self.array()?;
                    parts.push(self.take(length.into())?.to_vec());
                }
                Data::Text(parts)
            }
        })
    }
}
