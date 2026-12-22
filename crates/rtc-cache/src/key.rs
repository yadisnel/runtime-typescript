//! The keys of the cache (018 FR-002). They come from contents only: a timestamp changes between checkouts and clocks.

use std::fmt;

/// The key of an entry: a BLAKE3 hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key(pub [u8; 32]);

/// What the result of a stage for a module depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inputs<'a> {
    /// The version of the toolchain.
    pub toolchain: &'a str,
    /// The version of the ABI between compiled code and the runtime (010 FR-014).
    pub abi: u32,
    /// The bytes of the module.
    pub module: &'a [u8],
    /// The hash of the interface of each module it imports, with the specifier of the import, in the order of the file.
    pub interfaces: &'a [(&'a str, [u8; 32])],
    /// The options that affect the stage (mode, target, CPU level, features), by name, in a fixed order.
    pub options: &'a [(&'a str, &'a str)],
    /// The hash of what the whole program decides about the module (018 FR-003); empty for the stages before it.
    pub facts: &'a [u8],
}

impl Inputs<'_> {
    /// The key of the result of `stage`. The stage is part of it, so what one stage keeps is never read as another's.
    #[must_use]
    pub fn key(&self, stage: &str) -> Key {
        let mut text = Vec::with_capacity(self.module.len() + 256);
        // Each part has its length before it, so moving bytes from one part to the next gives another key.
        let mut part = |bytes: &[u8]| {
            text.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            text.extend_from_slice(bytes);
        };
        part(stage.as_bytes());
        part(self.toolchain.as_bytes());
        part(&self.abi.to_le_bytes());
        part(self.module);
        part(&(self.interfaces.len() as u64).to_le_bytes());
        for (specifier, interface) in self.interfaces {
            part(specifier.as_bytes());
            part(interface);
        }
        part(&(self.options.len() as u64).to_le_bytes());
        for (name, value) in self.options {
            part(name.as_bytes());
            part(value.as_bytes());
        }
        part(self.facts);
        Key(rt_blake3::hash(&text))
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}
