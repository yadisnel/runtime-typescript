//! The names of the time zones.

use rt_cldr::{Bundle, Bundles, Table, Value};
use rt_tz::{Local, Zone};

use crate::intl::number::symbols::Symbols;
use crate::intl::tag::region_of;

/// A time zone.
#[derive(Clone, Copy, Debug)]
pub enum TimeZone {
    /// One of the database.
    Named(Zone),
    /// Always these minutes ahead of UTC.
    Fixed(i32),
}

/// What is written of a time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoneName {
    /// `CEST`.
    Short,
    /// `Central European Summer Time`.
    Long,
    /// `GMT+2`.
    ShortOffset,
    /// `GMT+02:00`.
    LongOffset,
    /// `CET` in summer too.
    ShortGeneric,
    /// `Central European Time` in summer too.
    LongGeneric,
}

const SECONDS_PER_HOUR: u32 = 3_600;
const SECONDS_PER_DAY: i64 = 86_400;
/// A zone has summer time if it had it, or will have it, less than these days away.
const SUMMER_TIME_NEAR: i64 = 184;
/// The region of what belongs to the whole world.
const WORLD: &str = "001";
/// The short codes of zones that do not start with their region.
const REGIONS_OF_CODES: [(&str, &str); 4] = [("ancur", "CW"), ("gazastrp", "PS"), ("hebron", "PS"), ("jeruslm", "IL")];
/// The codes of the zones of no region.
const NO_REGION: [&str; 3] = ["gmt", "unk", "utc"];

impl TimeZone {
    /// Its clock at `secs` seconds since the epoch.
    pub(super) fn at(self, secs: i64) -> Local {
        match self {
            TimeZone::Named(zone) => zone.at(secs),
            TimeZone::Fixed(minutes) => Local { offset: minutes * 60, dst: false, abbr: "" },
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct ZoneNames<'a> {
    names: Bundle<'a>,
    regions: Bundle<'a>,
    metazones: Option<Table<'a>>,
    types: Option<Table<'a>>,
    region: String,
}

/// The number of a date of the table of metazones, `1970-01-01 00:00`, which sorts as the dates do.
fn minutes(text: &str) -> Option<i64> {
    let numbers: Vec<i64> = text.split(['-', ' ', ':']).map_while(|part| part.parse().ok()).collect();
    let [year, month, day, hour, minute] = numbers[..] else { return None };
    let days = super::calendar::day_of_gregorian(year, month, day);
    Some((days * 24 + hour) * 60 + minute)
}

/// What a table of names of zones says of `name`, which has bars.
fn renamed<'a>(types: Option<Table<'a>>, table: &str, name: &str) -> Option<&'a str> {
    types?.get(table)?.as_table()?.get("timezone")?.as_table()?.get(&name.replace('/', ":"))?.as_str()
}

/// The primary name of a zone of the database: `Asia/Kolkata` for `Asia/Calcutta`, `UTC` for `GMT`.
#[must_use]
pub fn primary_zone(bundles: &Bundles<'_>, name: &str) -> String {
    let types = bundles.supplemental("timezoneTypes");
    let name = renamed(types, "typeAlias", name).unwrap_or(name);
    if ["Etc/UTC", "Etc/GMT", "UTC"].contains(&name) {
        return "UTC".to_owned();
    }
    renamed(types, "ianaMap", name).unwrap_or(name).to_owned()
}

impl<'a> ZoneNames<'a> {
    pub(super) fn new(bundles: &Bundles<'a>, locale: &str) -> ZoneNames<'a> {
        ZoneNames {
            names: bundles.open("zone", locale),
            regions: bundles.open("region", locale),
            metazones: bundles.supplemental("metaZones"),
            types: bundles.supplemental("timezoneTypes"),
            region: region_of(bundles, locale),
        }
    }

    /// The name of a zone at `secs` seconds since the epoch.
    pub(super) fn name(&self, zone: TimeZone, secs: i64, name: ZoneName, symbols: &Symbols<'_>) -> String {
        let local = zone.at(secs);
        let is_long = matches!(name, ZoneName::Long | ZoneName::LongOffset | ZoneName::LongGeneric);
        let id = match zone {
            TimeZone::Named(zone) => Some(self.canonical(zone.name())),
            TimeZone::Fixed(0) => Some("Etc:GMT".to_owned()),
            TimeZone::Fixed(_) => None,
        };
        let named = id.and_then(|id| match name {
            ZoneName::ShortOffset | ZoneName::LongOffset => None,
            ZoneName::Short | ZoneName::Long => self.specific(&id, secs, local.dst, is_long),
            ZoneName::ShortGeneric | ZoneName::LongGeneric => self.generic(&id, zone, secs, is_long),
        });
        named.unwrap_or_else(|| self.offset(local.offset, is_long, symbols))
    }

    /// The name of a zone in CLDR, with the bars as its keys have them.
    fn canonical(&self, name: &str) -> String {
        renamed(self.types, "typeAlias", name).unwrap_or(name).replace('/', ":")
    }

    /// The name of a kind (`ls` is the long one of the standard time) of a zone, or of its metazone.
    fn of_kind(&self, id: &str, secs: i64, kind: &str) -> Option<&'a str> {
        let of_metazone = || self.names.str(&format!("zoneStrings/meta:{}/{kind}", self.metazone(id, secs)?));
        self.names.str(&format!("zoneStrings/{id}/{kind}")).or_else(of_metazone)
    }

    fn specific(&self, id: &str, secs: i64, dst: bool, is_long: bool) -> Option<String> {
        let kind = match (is_long, dst) {
            (true, true) => "ld",
            (true, false) => "ls",
            (false, true) => "sd",
            (false, false) => "ss",
        };
        self.of_kind(id, secs, kind).map(str::to_owned)
    }

    /// The metazone of a zone at a moment. Nobody says it before 1970.
    fn metazone(&self, id: &str, secs: i64) -> Option<&'a str> {
        let used = self.metazones?.get("metazoneInfo")?.as_table()?.get(id)?;
        let Value::Array(used) = used else { return None };
        let at = secs.div_euclid(60);
        used.iter().find_map(|one| {
            let Value::Array(one) = one else { return None };
            let text = |place: usize| one.get(place).and_then(Value::as_str);
            let from = text(1).and_then(minutes).unwrap_or_default();
            let is_before_end = text(2).and_then(minutes).is_none_or(|to| at < to);
            text(0).filter(|_| at >= from && is_before_end)
        })
    }

    /// The zone that a region takes for a metazone.
    fn reference(&self, metazone: &str, region: &str) -> Option<String> {
        let zones = self.metazones?.get("mapTimezones")?.as_table()?.get(metazone)?.as_table()?;
        let zone = zones.get(region).or_else(|| zones.get(WORLD))?.as_str()?;
        Some(zone.replace('/', ":"))
    }

    fn generic(&self, id: &str, zone: TimeZone, secs: i64, is_long: bool) -> Option<String> {
        let of_place = || self.of_place(id);
        self.generic_of_metazone(id, zone, secs, is_long).or_else(of_place)
    }

    fn generic_of_metazone(&self, id: &str, zone: TimeZone, secs: i64, is_long: bool) -> Option<String> {
        let (generic, standard) = if is_long { ("lg", "ls") } else { ("sg", "ss") };
        if let Some(name) = self.names.str(&format!("zoneStrings/{id}/{generic}")) {
            return Some(name.to_owned());
        }
        let metazone = self.metazone(id, secs)?;
        let of_metazone = self.names.str(&format!("zoneStrings/meta:{metazone}/{generic}"));
        if !has_summer_time_near(zone, secs)
            && let Some(name) = self.of_kind(id, secs, standard)
            && of_metazone.is_none_or(|generic| generic.to_lowercase() != name.to_lowercase())
        {
            return Some(name.to_owned());
        }
        let name = of_metazone?;
        let golden = self.reference(metazone, &self.region)?;
        if golden == id || self.agrees(&golden, zone, secs) {
            return Some(name.to_owned());
        }
        let region = self.region_of_zone(id);
        let is_of_region =
            region.as_ref().is_some_and(|region| self.reference(metazone, region).as_deref() == Some(id));
        let place = if is_of_region { region.and_then(|region| self.region_name(&region)) } else { None };
        let place = place.unwrap_or_else(|| self.city(id));
        let format = self.names.str("zoneStrings/fallbackFormat").unwrap_or("{1} ({0})");
        Some(format.replace("{1}", name).replace("{0}", &place))
    }

    /// Whether the zone `golden` shows the same time as `zone` when `zone` shows the one of `secs`.
    fn agrees(&self, golden: &str, zone: TimeZone, secs: i64) -> bool {
        let clock = |local: Local| (local.offset, local.dst);
        let local = zone.at(secs);
        let golden = self.database(golden);
        golden.is_some_and(|golden| clock(golden.at(golden.utc_of(secs + i64::from(local.offset)))) == clock(local))
    }

    /// The zone of the database of a name of CLDR, which may be an old one.
    fn database(&self, id: &str) -> Option<Zone> {
        let name = id.replace(':', "/");
        Zone::named(&name).or_else(|| {
            let aliases = self.types?.get("typeAlias")?.as_table()?.get("timezone")?.as_table()?;
            let mut newer = aliases.iter().filter(|(_, old)| old.as_str() == Some(&name));
            newer.find_map(|(key, _)| Zone::named(&key.replace(':', "/")))
        })
    }

    /// The region of a zone, from the short code of CLDR, which starts with it.
    fn region_of_zone(&self, id: &str) -> Option<String> {
        let codes = self.codes()?;
        region_of_code(codes.get(id)?.as_str()?)
    }

    fn codes(&self) -> Option<Table<'a>> {
        self.types?.get("typeMap")?.as_table()?.get("timezone")?.as_table()
    }

    fn region_name(&self, region: &str) -> Option<String> {
        self.regions.str(&format!("Countries/{region}")).map(str::to_owned)
    }

    /// `Spain Time`, or with the city when the region has several zones.
    fn of_place(&self, id: &str) -> Option<String> {
        let region = self.region_of_zone(id)?;
        let codes = self.codes()?;
        let of_region =
            codes.iter().filter(|(_, code)| code.as_str().and_then(region_of_code).as_ref() == Some(&region)).count();
        let primary = || self.metazones?.get("primaryZones")?.as_table()?.get(&region)?.as_str();
        let is_primary = of_region == 1 || primary().is_some_and(|primary| primary.replace('/', ":") == id);
        let place = if is_primary { self.region_name(&region) } else { None };
        let format = self.names.str("zoneStrings/regionFormat").unwrap_or("{0}");
        Some(format.replace("{0}", &place.unwrap_or_else(|| self.city(id))))
    }

    /// The city of a zone, or the last part of its name.
    fn city(&self, id: &str) -> String {
        let of_name = || id.rsplit(':').next().unwrap_or(id).replace('_', " ");
        self.names.str(&format!("zoneStrings/{id}/ec")).map_or_else(of_name, str::to_owned)
    }

    /// `GMT+5:30`, or `GMT+05:30` when it is long.
    fn offset(&self, offset: i32, is_long: bool, symbols: &Symbols<'_>) -> String {
        let hours = self.names.str("zoneStrings/hourFormat").unwrap_or("+HH:mm;-HH:mm");
        let (ahead, behind) = hours.split_once(';').unwrap_or((hours, hours));
        let pattern = if offset < 0 { behind } else { ahead };
        let start = pattern.find('H').unwrap_or(pattern.len());
        let (sign, rest) = pattern.split_at(start);
        let rest = rest.trim_start_matches('H');
        let (separator, end) = rest.split_once("mm").unwrap_or((":", ""));
        let offset = offset.unsigned_abs();
        let (hour, minute, second) = (offset / SECONDS_PER_HOUR, offset / 60 % 60, offset % 60);
        let two = |number: u32| symbols.digits(&format!("{number:02}"));
        let mut text = sign.to_owned() + &if is_long { two(hour) } else { symbols.digits(&hour.to_string()) };
        if is_long || minute > 0 || second > 0 {
            text += separator;
            text += &two(minute);
        }
        if second > 0 {
            text += separator;
            text += &two(second);
        }
        if is_long || minute > 0 || second > 0 {
            text += end;
        }
        self.names.str("zoneStrings/gmtFormat").unwrap_or("GMT{0}").replace("{0}", &text)
    }
}

fn region_of_code(code: &str) -> Option<String> {
    if NO_REGION.iter().any(|start| code.starts_with(start)) {
        return None;
    }
    let other = REGIONS_OF_CODES.iter().find(|(own, _)| *own == code).map(|(_, region)| (*region).to_owned());
    other.or_else(|| code.get(..2).map(str::to_ascii_uppercase))
}

fn has_summer_time_near(zone: TimeZone, secs: i64) -> bool {
    let TimeZone::Named(zone) = zone else { return false };
    let span = zone.span(secs);
    let near = SUMMER_TIME_NEAR * SECONDS_PER_DAY;
    let had = span.start.is_some_and(|start| secs - start < near && zone.at(start - 1).dst);
    let will_have = span.end.is_some_and(|end| end - secs < near && zone.at(end).dst);
    span.local.dst || had || will_have
}
