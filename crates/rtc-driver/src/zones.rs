//! The time zones that an executable carries (028 FR-003): those that its program can name.

use std::collections::BTreeSet;

use rtc_ir::Program;

/// The start of the names of the functions of the runtime that use the zones.
const USERS: &str = "rt_zone_";
/// The zone of `TimeZone.UTC`, which every program with zones has.
const UTC: &str = "UTC";

/// The section `.rt_zones` of `program`, which names the zones `named`, or any of the database when there are none; empty
/// when it uses no zone.
///
/// # Errors
///
/// A zone that the database does not have.
pub fn section(program: &Program, named: Option<&BTreeSet<String>>) -> Result<Vec<u8>, String> {
    let mut functions = program.modules.iter().flat_map(|module| &module.runtime);
    if !functions.any(|function| function.name.starts_with(USERS)) {
        return Ok(Vec::new());
    }
    let kept: Vec<&str> = match named {
        Some(named) => named.iter().map(String::as_str).chain([UTC]).collect(),
        None => rt_tz::names().collect(),
    };
    rt_tz::pack(&kept).map_err(|name| format!("rt has no time zone `{name}`"))
}
