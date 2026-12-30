//! The tables that the shaping of text asks for, written as the Rust source of `crates/rt-cldr/src/script_tables.rs`:
//! the general category and the script of each code point, and the pairs that mirror each other.

use std::collections::BTreeMap;

use crate::source::Source;
use crate::ucd::{CODE_POINTS, Lines, Rust, numbered, property};

/// The values of `General_Category`, in the order of `rt_cldr::Category`.
const CATEGORIES: [&str; 30] = [
    "Cn", "Cc", "Cf", "Co", "Cs", "Ll", "Lm", "Lo", "Lt", "Lu", "Mc", "Me", "Mn", "Nd", "Nl", "No",
    "Pc", "Pd", "Pe", "Pf", "Pi", "Po", "Ps", "Sc", "Sk", "Sm", "So", "Zl", "Zp", "Zs",
];
/// The code of ISO 15924 of a code point without a script.
const UNKNOWN: &str = "Zzzz";

/// The code of ISO 15924 of each script by its long name. The file has other properties too, whose first field is no
/// code point.
fn codes(ucd: &dyn Source) -> Result<BTreeMap<String, String>, String> {
    let name = "PropertyValueAliases.txt";
    let mut out = BTreeMap::new();
    for (n, line) in ucd.read(name)?.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let mut fields = line.split(';').map(str::trim);
        if fields.next() != Some("sc") {
            continue;
        }
        let (Some(code), Some(long)) = (fields.next(), fields.next()) else {
            return Err(format!("{name}:{}: the line does not read", n + 1));
        };
        out.insert(long.to_owned(), code.to_owned());
    }
    Ok(out)
}

/// The source of the tables.
///
/// # Errors
///
/// When a file is missing or a line does not read.
pub fn script_tables(ucd: &dyn Source) -> Result<String, String> {
    let categories = property(ucd, "extracted/DerivedGeneralCategory.txt", &CATEGORIES)?;
    let codes = codes(ucd)?;
    let mut scripts = vec![UNKNOWN; CODE_POINTS];
    Lines::new(ucd, "Scripts.txt")?.each(|cps, fields| {
        let code = codes.get(*fields.first()?)?;
        cps.into_iter().for_each(|cp| scripts[cp as usize] = code);
        Some(())
    })?;
    let mut mirrored = Vec::new();
    Lines::new(ucd, "BidiMirroring.txt")?.each(|cps, fields| {
        let to = u32::from_str_radix(fields.first()?, 16).ok()?;
        mirrored.push((*cps.first()?, to));
        Some(())
    })?;
    mirrored.sort_unstable();
    let mut distinct = vec![(UNKNOWN, 0)];
    let places = numbered(scripts.into_iter().zip(categories), &mut distinct);
    let mut rust = Rust::default();
    rust.line("//! Tables of the Unicode Character Database 17.0.0, written by `rt-cldrgen`: do not edit.");
    rust.line("");
    rust.line("use crate::Category;");
    rust.by_code_point("The place in `SCRIPTS` of each code point", "SCRIPTS_OF", "u16", &places);
    let kinds: Vec<String> = distinct
        .iter()
        .map(|(script, category)| {
            format!("(*b\"{script}\", Category::{})", CATEGORIES[usize::from(*category)])
        })
        .collect();
    rust.array(
        "The different scripts, by their code of ISO 15924, with the general categories that they have.",
        "SCRIPTS",
        "([u8; 4], Category)",
        &kinds,
    );
    let pairs: Vec<String> = mirrored.iter().map(|(a, b)| format!("({a:#x}, {b:#x})")).collect();
    rust.array(
        "The code points that another one mirrors, sorted, and which one.",
        "MIRRORED",
        "(u32, u32)",
        &pairs,
    );
    Ok(rust.finish())
}
