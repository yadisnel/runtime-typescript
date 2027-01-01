//! Which addresses a request may reach. The address that a connection uses is the one that is checked, so a name
//! that gives another address after a check reaches nothing. The rules are those of `common-safeurl`, with the blocks that the
//! registries of IANA for special addresses have today.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

/// The blocks of IPv4 that are not of the public Internet.
const RESERVED_V4: [([u8; 4], u8); 15] = [
    ([0, 0, 0, 0], 8),
    ([10, 0, 0, 0], 8),
    ([100, 64, 0, 0], 10),
    ([127, 0, 0, 0], 8),
    ([169, 254, 0, 0], 16),
    ([172, 16, 0, 0], 12),
    ([192, 0, 0, 0], 24),
    ([192, 0, 2, 0], 24),
    ([192, 88, 99, 0], 24),
    ([192, 168, 0, 0], 16),
    ([198, 18, 0, 0], 15),
    ([198, 51, 100, 0], 24),
    ([203, 0, 113, 0], 24),
    ([224, 0, 0, 0], 4),
    ([240, 0, 0, 0], 4),
];

/// The blocks of IPv6 that are not of the public Internet, and the ones whose relays take the packets to an IPv4 address
/// (Teredo, 6to4 and the local translators).
const RESERVED_V6: [([u16; 3], u8); 12] = [
    // The address of no host, the one of this machine and the old forms with an IPv4 address.
    ([0, 0, 0], 96),
    ([0x64, 0xff9b, 1], 48),
    ([0x100, 0, 0], 32),
    // The protocols of the IETF, with Teredo.
    ([0x2001, 0, 0], 23),
    ([0x2001, 0xdb8, 0], 32),
    ([0x2002, 0, 0], 16),
    ([0x3fff, 0, 0], 20),
    ([0x5f00, 0, 0], 16),
    ([0xfc00, 0, 0], 7),
    ([0xfe80, 0, 0], 10),
    ([0xfec0, 0, 0], 10),
    ([0xff00, 0, 0], 8),
];

/// The first bits of an address that a translator takes to the IPv4 address of its last 32 bits (RFC 6052).
const TRANSLATED: [u8; 12] = [0, 0x64, 0xff, 0x9b, 0, 0, 0, 0, 0, 0, 0, 0];

/// The bits of an IPv6 address before the IPv4 one that it may have inside.
const BEFORE_V4: u8 = 96;

/// A block of addresses, as `10.0.0.0/8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    first: IpAddr,
    bits: u8,
}

/// A text that is no block of addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotABlock(String);

impl fmt::Display for NotABlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}` is no block of addresses", self.0)
    }
}

impl std::error::Error for NotABlock {}

/// The address that a connection reaches: the IPv4 one inside an IPv6 one, also behind the translator.
fn reached(address: IpAddr) -> IpAddr {
    let IpAddr::V6(v6) = address else { return address };
    match v6.octets().strip_prefix(&TRANSLATED) {
        Some([a, b, c, d]) => Ipv4Addr::new(*a, *b, *c, *d).into(),
        _ => address.to_canonical(),
    }
}

fn first_bits(address: u128, width: u8, bits: u8) -> u128 {
    address.checked_shr((width - bits).into()).unwrap_or_default()
}

impl Block {
    /// Whether `address` is in the block. An IPv4 address inside an IPv6 one counts as itself, and as the IPv6 one only for a
    /// block of those: `::/0` does not open the private addresses of IPv4.
    #[must_use]
    pub fn has(&self, address: IpAddr) -> bool {
        self.covers(reached(address)) || (self.first.is_ipv6() && self.bits >= BEFORE_V4 && self.covers(address))
    }

    fn covers(&self, address: IpAddr) -> bool {
        match (self.first, address) {
            (IpAddr::V4(first), IpAddr::V4(address)) => {
                let bits = |ip: Ipv4Addr| first_bits(u32::from(ip).into(), 32, self.bits);
                bits(first) == bits(address)
            }
            (IpAddr::V6(first), IpAddr::V6(address)) => {
                let bits = |ip: Ipv6Addr| first_bits(ip.into(), 128, self.bits);
                bits(first) == bits(address)
            }
            _ => false,
        }
    }
}

impl FromStr for Block {
    type Err = NotABlock;

    /// Reads `10.0.0.0/8`, or an address alone, which is a block of one.
    fn from_str(text: &str) -> Result<Self, NotABlock> {
        let wrong = || NotABlock(text.to_owned());
        let (address, bits) = text.split_once('/').map_or((text, None), |(address, bits)| (address, Some(bits)));
        let first: IpAddr = address.parse().map_err(|_| wrong())?;
        let width = if first.is_ipv4() { 32 } else { 128 };
        let bits = bits.map_or(Ok(width), |bits| bits.parse().map_err(|_| wrong()))?;
        if bits > width { Err(wrong()) } else { Ok(Self { first, bits }) }
    }
}

/// Whether `address` is of the public Internet: not of this machine, of a private network, of a link (as the metadata of the
/// clouds at 169.254.169.254), of a group or reserved. The IPv4 address inside an IPv6 one is what counts.
#[must_use]
pub fn is_public(address: IpAddr) -> bool {
    let address = reached(address);
    if address.is_ipv4() {
        return !RESERVED_V4.iter().any(|(first, bits)| Block { first: (*first).into(), bits: *bits }.covers(address));
    }
    !RESERVED_V6.iter().any(|([a, b, c], bits)| {
        Block { first: Ipv6Addr::new(*a, *b, *c, 0, 0, 0, 0, 0).into(), bits: *bits }.covers(address)
    })
}

/// Where the requests of a client may go.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    /// Whether addresses that are not public are right too.
    pub allow_private: bool,
    /// The blocks that are right though they are not public.
    pub allow: Vec<Block>,
    /// The blocks that are never right.
    pub deny: Vec<Block>,
    /// Whether only HTTPS is right, and a redirect to another host is not.
    pub is_strict: bool,
}

/// Why a request does not go: the program sees it as `ERR_DESTINATION_BLOCKED`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Blocked {
    /// An address that the policy refuses.
    Address(IpAddr),
    /// The strict policy, with a URL that is not of HTTPS.
    Scheme,
    /// The strict policy, with a redirect to another host.
    Redirect,
}

impl fmt::Display for Blocked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => write!(f, "the policy of the client refuses the address {address}"),
            Self::Scheme => f.write_str("the policy of the client accepts only HTTPS"),
            Self::Redirect => f.write_str("the policy of the client refuses a redirect to another host"),
        }
    }
}

impl std::error::Error for Blocked {}

impl Policy {
    /// The policy for URLs that somebody else gives: HTTPS, public addresses and no redirect to another host.
    #[must_use]
    pub fn strict() -> Self {
        Self { is_strict: true, ..Self::default() }
    }

    /// Checks the address of a connection before it is made.
    ///
    /// # Errors
    ///
    /// [`Blocked::Address`].
    pub fn check_address(&self, address: IpAddr) -> Result<(), Blocked> {
        let is_in = |blocks: &[Block]| blocks.iter().any(|block| block.has(address));
        let is_right = self.allow_private || is_in(&self.allow) || is_public(address);
        if is_right && !is_in(&self.deny) { Ok(()) } else { Err(Blocked::Address(address)) }
    }

    /// Checks the scheme and the host of a request, and the host whose redirect asks for it, if any. A host that is an
    /// address is checked at once, as a proxy would connect to it.
    ///
    /// # Errors
    ///
    /// A [`Blocked`].
    pub fn check_target(&self, is_tls: bool, host: &str, from: Option<&str>) -> Result<(), Blocked> {
        if self.is_strict && !is_tls {
            return Err(Blocked::Scheme);
        }
        if self.is_strict && from.is_some_and(|from| !from.eq_ignore_ascii_case(host)) {
            return Err(Blocked::Redirect);
        }
        let bare = host.strip_prefix('[').and_then(|host| host.strip_suffix(']')).unwrap_or(host);
        bare.parse().map_or(Ok(()), |address| self.check_address(address))
    }
}
