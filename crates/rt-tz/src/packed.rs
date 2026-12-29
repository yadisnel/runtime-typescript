//! The database of a program that names its zones: only those zones, as bytes that the compiler puts in the executable in
//! place of the whole table (028 FR-003).
//!
//! Every number is little endian. The bytes have, in this order: [`MAGIC`]; the length of the version in a byte, and the
//! version; the count of names in two bytes; for each name, in order, its length in a byte, the name and the place of its
//! zone in four bytes. A zone has the count of its transitions in two bytes; the count of its local types in one; the
//! length of its rule in one, and the rule; each local type with its offset in four bytes, its daylight saving in one, the
//! length of its abbreviation in one, and the abbreviation; the transitions in eight bytes each; and the local type of
//! each transition in one. Names with the same data share it.

use crate::{LocalType, Zone, ZoneData, tzdata};

/// The start of the bytes, with the version of the format.
const MAGIC: &[u8; 6] = b"rt-tz\x01";

/// The zones of `names` as bytes for [`Database::open`], which may come in any order and repeated.
///
/// # Errors
///
/// The first name that is not in the database.
pub fn pack<'a>(names: &[&'a str]) -> Result<Vec<u8>, &'a str> {
    let mut names = names.to_vec();
    names.sort_unstable();
    names.dedup();
    let mut zones: Vec<(u16, usize)> = Vec::new();
    let mut data = Vec::new();
    let mut entries = Vec::new();
    for name in names {
        let at =
            tzdata::NAMES.binary_search_by(|(known, _)| (*known).cmp(name)).map_err(|_| name)?;
        let index = tzdata::NAMES[at].1;
        let known = zones.iter().find(|(zone, _)| *zone == index);
        let place = known.map_or(data.len(), |(_, place)| *place);
        if known.is_none() {
            zones.push((index, place));
            write_zone(&mut data, &tzdata::ZONES[usize::from(index)]);
        }
        entries.push((name, place));
    }
    let mut out = MAGIC.to_vec();
    write_text(&mut out, tzdata::VERSION);
    out.extend(number::<u16>(entries.len()).to_le_bytes());
    let table: usize = entries.iter().map(|(name, _)| 1 + name.len() + 4).sum();
    let start = out.len() + table;
    for (name, place) in entries {
        write_text(&mut out, name);
        out.extend(number::<u32>(start + place).to_le_bytes());
    }
    out.extend(data);
    Ok(out)
}

/// A length of the embedded database in the size the format has for it.
fn number<T: TryFrom<usize>>(n: usize) -> T {
    T::try_from(n).ok().expect("the embedded database fits in the format")
}

fn write_text(out: &mut Vec<u8>, text: &str) {
    out.push(number(text.len()));
    out.extend(text.as_bytes());
}

fn write_zone(out: &mut Vec<u8>, zone: &ZoneData) {
    out.extend(number::<u16>(zone.transitions.len()).to_le_bytes());
    out.push(number(zone.types.len()));
    write_text(out, zone.footer);
    for local in zone.types {
        out.extend(local.offset.to_le_bytes());
        out.push(u8::from(local.dst));
        write_text(out, local.abbr);
    }
    out.extend(zone.transitions.iter().flat_map(|t| t.to_le_bytes()));
    out.extend(zone.indices);
}

/// The database that [`pack`] wrote.
#[derive(Clone, Copy, Debug)]
pub struct Database {
    bytes: &'static [u8],
    version: &'static str,
    names: Reader,
    count: u16,
}

impl Database {
    /// The database of `bytes`, or nothing when they do not start as one.
    #[must_use]
    pub fn open(bytes: &'static [u8]) -> Option<Database> {
        let mut reader = Reader(bytes.strip_prefix(MAGIC)?);
        let version = reader.text()?;
        let count = u16::from_le_bytes(reader.array()?);
        Some(Database { bytes, version, names: reader, count })
    }

    /// The version of the IANA database.
    #[must_use]
    pub fn version(&self) -> &'static str {
        self.version
    }

    /// The zone names, in order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.entries().map(|(name, _)| name)
    }

    /// The zones, in the order of their names, or nothing when the bytes are damaged.
    #[must_use]
    pub fn zones(&self) -> Option<Vec<Zone>> {
        let zones: Vec<Zone> =
            self.entries().map(|(name, place)| self.zone(name, place)).collect::<Option<_>>()?;
        (zones.len() == usize::from(self.count)).then_some(zones)
    }

    /// The zone named `name`, or nothing when it is not in these bytes or they are damaged.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<Zone> {
        let (name, place) = self.entries().find(|(known, _)| *known == name)?;
        self.zone(name, place)
    }

    fn zone(&self, name: &'static str, place: u32) -> Option<Zone> {
        let data = PackedZone::read(Reader(self.bytes.get(usize::try_from(place).ok()?..)?))?;
        Some(Zone::packed(name, data))
    }

    fn entries(&self) -> impl Iterator<Item = (&'static str, u32)> {
        let mut reader = self.names;
        (0..self.count)
            .map_while(move |_| Some((reader.text()?, u32::from_le_bytes(reader.array()?))))
    }
}

/// A zone inside the bytes, checked: every place its functions read is there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PackedZone {
    pub transitions: &'static [[u8; 8]],
    pub indices: &'static [u8],
    pub footer: &'static str,
    /// The local types. Their length varies, so one is found by reading those before it.
    types: Reader,
}

impl PackedZone {
    fn read(mut reader: Reader) -> Option<PackedZone> {
        let transitions = usize::from(u16::from_le_bytes(reader.array()?));
        let types = reader.array::<1>()?[0];
        let footer = reader.text()?;
        let first = reader;
        for _ in 0..types {
            reader.local_type()?;
        }
        let (transitions, _) = reader.take(transitions * 8)?.as_chunks();
        let indices = reader.take(transitions.len())?;
        // The first type is the one before every transition.
        let good = types > 0 && indices.iter().all(|&index| index < types);
        good.then_some(PackedZone { transitions, indices, footer, types: first })
    }

    /// The local type `index`, which [`PackedZone::read`] found.
    pub fn local_type(&self, index: u8) -> Option<LocalType> {
        let mut reader = self.types;
        for _ in 0..index {
            reader.local_type()?;
        }
        reader.local_type()
    }
}

/// The bytes that are left to read.
#[derive(Clone, Copy, Debug)]
struct Reader(&'static [u8]);

impl Reader {
    fn take(&mut self, len: usize) -> Option<&'static [u8]> {
        let (taken, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn text(&mut self) -> Option<&'static str> {
        let len = self.array::<1>()?[0];
        std::str::from_utf8(self.take(usize::from(len))?).ok()
    }

    fn local_type(&mut self) -> Option<LocalType> {
        let offset = i32::from_le_bytes(self.array()?);
        let dst = self.array::<1>()?[0] != 0;
        Some(LocalType { offset, dst, abbr: self.text()? })
    }
}
