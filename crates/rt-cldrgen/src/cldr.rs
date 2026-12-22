//! The data of CLDR by locale, from the bundles of ICU, as the file that `rt_cldr::Bundles` reads.

use std::collections::BTreeMap;

use rt_cldr::{Node, Writer};

use crate::resbundle::{self, Res};
use crate::source::Source;

/// The folders of ICU's data with a bundle for each locale.
const CATEGORIES: [&str; 6] = ["locales", "curr", "lang", "region", "unit", "zone"];
/// The keys of the bundles of locales that nothing of rt uses.
const UNUSED: [&str; 15] = [
    "AuxExemplarCharacters",
    "Ellipsis",
    "ExemplarCharacters",
    "ExemplarCharactersIndex",
    "ExemplarCharactersNumbers",
    "ExemplarCharactersPunctuation",
    "MoreInformation",
    "Version",
    "characterLabel",
    "contextTransforms",
    "delimiters",
    "layout",
    "measurementSystemNames",
    "parse",
    "personNames",
];
/// The bundles of the folder `misc` with data that has no locale.
const SUPPLEMENTAL: [&str; 9] = [
    "dayPeriods",
    "keyTypeData",
    "metaZones",
    "metadata",
    "numberingSystems",
    "pluralRanges",
    "plurals",
    "supplementalData",
    "timezoneTypes",
];
/// The keys of those bundles that nothing of rt uses.
const UNUSED_SUPPLEMENTAL: [&str; 9] = [
    "codeMappings",
    "idValidity",
    "languageData",
    "languageMatchingInfo",
    "languageMatchingNew",
    "personNamesDefaults",
    "subdivisionContainment",
    "territoryContainment",
    "territoryInfo",
];
/// Where the likely subtags are in the archive of CLDR.
const LIKELY: &str = "common/supplemental/likelySubtags.xml";

fn node(writer: &mut Writer, res: &Res) -> Node {
    match res {
        Res::Str(text) => writer.string(text),
        Res::Alias(path) => writer.alias(path),
        Res::Ints(ints) => writer.ints(ints),
        Res::Array(all) => {
            let nodes: Vec<Node> = all.iter().map(|res| node(writer, res)).collect();
            writer.array(&nodes)
        }
        Res::Table(entries) => {
            let entries =
                entries.iter().map(|(key, res)| (key.clone(), node(writer, res))).collect();
            writer.table(&entries)
        }
    }
}

/// The table of a bundle without the keys `unused`.
fn bundle(source: &dyn Source, file: &str, unused: &[&str]) -> Result<Res, String> {
    let (_, res) = resbundle::parse(&source.read(file)?).map_err(|e| format!("{file}: {}", e.0))?;
    let Res::Table(entries) = res else { return Err(format!("{file}: a table expected")) };
    Ok(Res::Table(entries.into_iter().filter(|(key, _)| !unused.contains(&key.as_str())).collect()))
}

/// The parents that `parentLocales` says; the locales in another script than the usual one of their language say theirs,
/// the root, in their bundles.
fn said_parents(supplemental: &Res) -> Result<BTreeMap<String, String>, String> {
    let Some(Res::Table(all)) = supplemental.get("parentLocales") else {
        return Err("supplementalData: no parentLocales".to_owned());
    };
    let mut parents = BTreeMap::new();
    for (parent, children) in all {
        let children = match children {
            Res::Array(children) => children.iter().filter_map(Res::as_str).collect(),
            child => Vec::from_iter(child.as_str()),
        };
        parents.extend(children.into_iter().map(|child| (child.to_owned(), parent.clone())));
    }
    Ok(parents)
}

/// The likely subtags of CLDR: what a language, a script or a region alone means.
fn likely(cldr: &dyn Source) -> Result<BTreeMap<String, String>, String> {
    let text = cldr.read(LIKELY)?;
    let attribute = |line: &str, name: &str| {
        let (_, after) = line.split_once(&format!(" {name}=\""))?;
        Some(after.split_once('"')?.0.to_owned())
    };
    let lines = text.lines().filter(|line| line.contains("<likelySubtag "));
    let pairs = lines.map(|line| Some((attribute(line, "from")?, attribute(line, "to")?)));
    pairs.collect::<Option<_>>().ok_or_else(|| format!("{LIKELY}: a line does not read"))
}

/// The file of the bundles, from the data of ICU and the archive of CLDR.
///
/// # Errors
///
/// When a file is missing or does not read.
pub fn bundles(icu: &dyn Source, cldr: &dyn Source) -> Result<Vec<u8>, String> {
    let mut writer = Writer::default();
    let (mut categories, mut parents) = (BTreeMap::new(), BTreeMap::new());
    for category in CATEGORIES {
        let mut bundles = BTreeMap::new();
        for file in icu.names() {
            let name = file
                .strip_prefix("data/")
                .and_then(|f| f.strip_prefix(category)?.strip_prefix('/'));
            // The names that end in `_` are other spellings of a locale, for old programs of ICU.
            let Some(name) =
                name.and_then(|f| f.strip_suffix(".txt")).filter(|n| !n.ends_with('_'))
            else {
                continue;
            };
            let res = bundle(icu, file, &UNUSED)?;
            if let Some(parent) = res.get("%%Parent").and_then(Res::as_str) {
                parents.insert(name.to_owned(), parent.to_owned());
            }
            bundles.insert(name.to_owned(), node(&mut writer, &res));
        }
        categories.insert(category.to_owned(), writer.table(&bundles));
    }
    let mut supplemental = BTreeMap::new();
    let strings = |writer: &mut Writer, map: BTreeMap<String, String>| {
        let entries = map.into_iter().map(|(key, text)| (key, writer.string(&text))).collect();
        writer.table(&entries)
    };
    for name in SUPPLEMENTAL {
        let res = bundle(icu, &format!("data/misc/{name}.txt"), &UNUSED_SUPPLEMENTAL)?;
        if name == "supplementalData" {
            parents.append(&mut said_parents(&res)?);
        }
        supplemental.insert(name.to_owned(), node(&mut writer, &res));
    }
    supplemental.insert("parents".to_owned(), strings(&mut writer, parents));
    supplemental.insert("likelySubtags".to_owned(), strings(&mut writer, likely(cldr)?));
    categories.insert("supplemental".to_owned(), writer.table(&supplemental));
    let root = writer.table(&categories);
    Ok(writer.finish(root))
}
