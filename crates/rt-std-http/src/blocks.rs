//! Blocks of addresses, as `10.0.0.0/8`, which the lists of `rt.toml` have.

use std::net::IpAddr;

/// The addresses that start with the same bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    start: IpAddr,
    bits: u32,
}

impl Block {
    /// `10.0.0.0/8`, or an address alone.
    fn read(text: &str) -> Option<Self> {
        let (start, bits) = text.split_once('/').map_or((text, None), |(start, bits)| (start, Some(bits)));
        let start: IpAddr = start.parse().ok()?;
        let most = if start.is_ipv4() { u32::BITS } else { u128::BITS };
        let bits = bits.map_or(Some(most), |bits| bits.parse().ok())?;
        (bits <= most).then_some(Self { start, bits })
    }

    fn has(&self, address: IpAddr) -> bool {
        // A shift of all the bits leaves nothing to compare.
        match (self.start, address) {
            (IpAddr::V4(start), IpAddr::V4(address)) => {
                (start.to_bits() ^ address.to_bits()).checked_shr(u32::BITS - self.bits).unwrap_or(0) == 0
            }
            (IpAddr::V6(start), IpAddr::V6(address)) => {
                (start.to_bits() ^ address.to_bits()).checked_shr(u128::BITS - self.bits).unwrap_or(0) == 0
            }
            _ => false,
        }
    }
}

/// A list of blocks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blocks(Vec<Block>);

impl Blocks {
    /// The blocks of `text`, between commas. The manifest has checked them.
    #[must_use]
    pub fn read(text: &str) -> Self {
        Self(text.split(',').filter_map(|block| Block::read(block.trim())).collect())
    }

    /// The blocks of `texts`.
    ///
    /// # Errors
    ///
    /// The text that is no block.
    pub fn of(texts: &[String]) -> Result<Self, &str> {
        texts.iter().map(|text| Block::read(text).ok_or(text.as_str())).collect::<Result<_, _>>().map(Self)
    }

    /// Whether `address` is of one of them.
    #[must_use]
    pub fn has(&self, address: IpAddr) -> bool {
        self.0.iter().any(|block| block.has(address))
    }
}
