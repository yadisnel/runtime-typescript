//! IANA time zones without I/O: the database of the pinned release, generated into [`tzdata`] by
//! `rt-tzgen`. Names are case-sensitive.
//!
//! A zone gives the local type (offset, daylight saving and abbreviation) of any instant, and how
//! long it holds: its transitions up to the last one the data lists, and its POSIX rule after that.
#![forbid(unsafe_code)]

mod packed;
mod posix;
pub mod tzdata;

use std::cell::Cell;

use packed::PackedZone;
pub use packed::{Database, pack};
pub use posix::Rule;

/// One local time type of a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalType {
    /// Seconds east of UTC.
    pub offset: i32,
    /// Whether it is daylight saving time.
    pub dst: bool,
    /// Its abbreviation (`CET`, `+0530`, `LMT`).
    pub abbr: &'static str,
}

/// The data of one zone, as the generator writes it.
#[derive(Debug)]
pub struct ZoneData {
    /// The instants of its transitions, in seconds since the epoch, ascending.
    pub transitions: &'static [i64],
    /// The local type each transition goes to.
    pub indices: &'static [u8],
    /// Its local types; the first is the one before every transition.
    pub types: &'static [LocalType],
    /// The POSIX TZ rule for instants after the last transition.
    pub footer: &'static str,
}

/// A time zone of the database.
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    name: &'static str,
    data: Data,
}

/// Where the data of a zone is.
#[derive(Clone, Copy, Debug)]
enum Data {
    Table(&'static ZoneData),
    Packed(PackedZone),
}

impl Data {
    /// Whether both are the data of one zone, which are read-only and in one place.
    fn is(&self, other: &Data) -> bool {
        match (self, other) {
            (Data::Table(own), Data::Table(other)) => std::ptr::eq(*own, *other),
            (Data::Packed(own), Data::Packed(other)) => {
                std::ptr::eq(own.footer, other.footer) && std::ptr::eq(own.indices, other.indices)
            }
            _ => false,
        }
    }

    /// How many transitions happen at `secs` or before.
    fn passed(&self, secs: i64) -> usize {
        match self {
            Data::Table(d) => d.transitions.partition_point(|t| *t <= secs),
            Data::Packed(d) => d.transitions.partition_point(|t| i64::from_le_bytes(*t) <= secs),
        }
    }

    /// The instant of the transition `index`.
    fn transition(&self, index: usize) -> Option<i64> {
        match self {
            Data::Table(d) => d.transitions.get(index).copied(),
            Data::Packed(d) => d.transitions.get(index).map(|t| i64::from_le_bytes(*t)),
        }
    }

    /// The local type after `passed` transitions.
    fn local_type(&self, passed: usize) -> LocalType {
        let of = |indices: &[u8]| passed.checked_sub(1).map_or(0, |last| indices[last]);
        match self {
            Data::Table(d) => d.types[usize::from(of(d.indices))],
            Data::Packed(d) => {
                d.local_type(of(d.indices)).expect("a zone is checked when it is read")
            }
        }
    }

    fn footer(&self) -> &'static str {
        match self {
            Data::Table(d) => d.footer,
            Data::Packed(d) => d.footer,
        }
    }
}

/// The type of an instant in a zone, and the instant's offset in seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    /// Seconds east of UTC.
    pub offset: i32,
    /// Whether it is daylight saving time.
    pub dst: bool,
    /// The abbreviation.
    pub abbr: &'static str,
}

/// A time with the same local type, from a change of the clock to the next one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    /// Its first instant, in seconds since the epoch, or `None` when nothing changed before.
    pub start: Option<i64>,
    /// The instant of the next change, or `None` when there is no other.
    pub end: Option<i64>,
    /// The local type.
    pub local: Local,
}

/// The seconds of a day.
const DAY: i64 = 86_400;

thread_local! {
    /// The last span that the thread computed. A program asks for the days of one zone one after another, and the next
    /// change of the clock is months away.
    static LAST: Cell<Option<(Data, Span)>> = const { Cell::new(None) };
}

impl Zone {
    /// The zone named `name`, as written in the database (`Europe/Madrid`, `US/Eastern`, `UTC`).
    #[must_use]
    pub fn named(name: &str) -> Option<Zone> {
        let i = tzdata::NAMES.binary_search_by(|(n, _)| (*n).cmp(name)).ok()?;
        let (name, index) = tzdata::NAMES[i];
        Some(Zone { name, data: Data::Table(&tzdata::ZONES[usize::from(index)]) })
    }

    /// The zone whose name is `name` in upper or lower case (`europe/madrid`): no two names of the database differ in that
    /// alone.
    #[must_use]
    pub fn in_any_case(name: &str) -> Option<Zone> {
        Self::named(name)
            .or_else(|| Self::named(names().find(|known| known.eq_ignore_ascii_case(name))?))
    }

    /// A zone of data that is not in the database (generated elsewhere, or for a test).
    #[must_use]
    pub fn from_data(name: &'static str, data: &'static ZoneData) -> Zone {
        Zone { name, data: Data::Table(data) }
    }

    fn packed(name: &'static str, data: PackedZone) -> Zone {
        Zone { name, data: Data::Packed(data) }
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The local type at `secs` seconds since the epoch.
    #[must_use]
    pub fn at(&self, secs: i64) -> Local {
        self.kept(secs).map_or_else(|| self.local_at(secs), |span| span.local)
    }

    /// The last span of the thread, when it is of this zone and has `secs`.
    fn kept(&self, secs: i64) -> Option<Span> {
        let (data, span) = LAST.get()?;
        let has_it =
            span.start.is_none_or(|start| start <= secs) && span.end.is_none_or(|end| secs < end);
        (has_it && data.is(&self.data)).then_some(span)
    }

    fn local_at(&self, secs: i64) -> Local {
        let passed = self.data.passed(secs);
        // After the last transition (or with none) the POSIX rule decides, when there is one.
        let past_last = self.data.transition(passed).is_none();
        if past_last && let Some(rule) = Rule::parse(self.data.footer()) {
            return rule.at(secs);
        }
        let t = self.data.local_type(passed);
        Local { offset: t.offset, dst: t.dst, abbr: t.abbr }
    }

    /// The local type at `secs` seconds since the epoch, with the changes of the clock around it.
    #[must_use]
    pub fn span(&self, secs: i64) -> Span {
        self.kept(secs).unwrap_or_else(|| {
            let span = self.span_at(secs);
            LAST.set(Some((self.data, span)));
            span
        })
    }

    fn span_at(&self, secs: i64) -> Span {
        let next = self.data.passed(secs);
        let start = next.checked_sub(1).and_then(|last| self.data.transition(last));
        let local = self.local_at(secs);
        if let Some(end) = self.data.transition(next) {
            return Span { start, end: Some(end), local };
        }
        let Some(rule) = Rule::parse(self.data.footer()) else {
            return Span { start, end: None, local };
        };
        let (before, end) = rule.changes_around(secs);
        Span { start: before.max(start), end, local }
    }

    /// The UTC instant of local time `local` (seconds since the epoch, read as wall clock time), as
    /// `compatible` of Temporal resolves it. A time that the clock jumps over is read with the offset
    /// before the jump: `02:30` the night Madrid goes from `02:00` to `03:00` is `01:30Z`. One that
    /// happens twice is the first: `02:30` the night it goes back is `00:30Z`.
    #[must_use]
    pub fn utc_of(&self, local: i64) -> i64 {
        // No offset is as long as a day, so the instant is after the start of this span.
        let mut span = self.span(local.saturating_sub(DAY));
        loop {
            let utc = local.saturating_sub(i64::from(span.local.offset));
            let Some(end) = span.end.filter(|end| utc >= *end) else { return utc };
            let next = self.span(end);
            if local.saturating_sub(i64::from(next.local.offset)) < end {
                return utc;
            }
            span = next;
        }
    }
}

/// The version of the IANA database.
#[must_use]
pub fn version() -> &'static str {
    tzdata::VERSION
}

/// Every zone name, in order.
pub fn names() -> impl Iterator<Item = &'static str> {
    tzdata::NAMES.iter().map(|(n, _)| *n)
}
