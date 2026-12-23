//! The data of the locales that an executable carries (019 FR-014, D-034): only what its program can ask for.

use rt_cldr::{BUNDLES, Bundles, COLLATION_LOCALES, COLLATION_ROOT};
use rt_collation::LocaleTables;
use rt_std_lang::intl::service::{Data, Service};
use rtc_ir::Program;

/// The start of the names of the functions of the runtime that use the data.
const USERS: &str = "rt_intl_";
/// Those that use the collations.
const OF_COLLATIONS: [&str; 2] = ["rt_intl_compare", "rt_intl_values"];

/// The locales of a project, as `rt.toml` writes them.
#[derive(Clone, Copy, Debug)]
pub struct Locales<'a> {
    /// `i18n.locales`.
    pub all: &'a [&'a str],
    /// `i18n.default`.
    pub usual: &'a str,
}

/// The section `.rt_locales` of `program`; empty when it uses no function of `Intl`.
///
/// # Errors
///
/// A locale that rt has no data for, or a default one that is not in the list.
pub fn section(program: &Program, locales: Locales<'_>) -> Result<Vec<u8>, String> {
    let functions = program.modules.iter().flat_map(|module| &module.runtime).map(|function| &*function.name);
    let used: Vec<&str> = functions.filter(|name| name.starts_with(USERS)).collect();
    if used.is_empty() {
        return Ok(Vec::new());
    }
    check(locales)?;
    let names: Vec<String> = locales.all.iter().map(|tag| tag.replace('-', "_")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let bundles = Bundles::new(BUNDLES).map_err(|error| error.to_string())?.select(&names);
    let (root, collations) = if used.iter().any(|name| OF_COLLATIONS.contains(name)) {
        let all = LocaleTables::from_bytes(COLLATION_LOCALES).map_err(|error| error.to_string())?;
        (COLLATION_ROOT, all.select(&names).to_bytes())
    } else {
        (&[][..], Vec::new())
    };
    let data = Data { bundles: &bundles, collation_root: root, collation_locales: &collations, usual: locales.usual };
    Ok(data.to_section())
}

fn check(locales: Locales<'_>) -> Result<(), String> {
    let data = Data {
        bundles: BUNDLES,
        collation_root: COLLATION_ROOT,
        collation_locales: COLLATION_LOCALES,
        usual: locales.usual,
    };
    let service = Service::new(data, "UTC").map_err(|error| error.to_string())?;
    for tag in locales.all {
        let known = service.supported(&format!("{tag} "), "").map_err(|error| format!("`i18n.locales`: {error}"))?;
        if known.is_empty() {
            return Err(format!("`i18n.locales` has `{tag}`, and rt has no data for it"));
        }
    }
    if locales.all.contains(&locales.usual) {
        return Ok(());
    }
    Err(format!("`i18n.default` is `{}`, which `i18n.locales` does not have", locales.usual))
}
