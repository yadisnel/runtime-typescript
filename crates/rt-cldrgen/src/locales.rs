//! The collation bundles read from ICU's `coll/*.txt`: the resolution of locale IDs
//! (`rt_collation::LocaleModel`, ICU's `CollationLoader`) and the rules text of each bundle's
//! collation types.

use std::collections::BTreeMap;

pub use rt_collation::Resolved;
use rt_collation::{BundleInfo, LocaleModel};

use crate::resbundle::{self, Res};
use crate::source::Source;

/// The collations of one bundle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bundle {
    /// `collations/default`, if the bundle says it.
    pub default: Option<String>,
    /// Type and rules (`Sequence`) of each tailoring, in file order.
    pub collations: Vec<(String, String)>,
    /// Whether the bundle has a `collations` table at all.
    pub has_collations: bool,
    /// The bundle it is another name of.
    pub alias: Option<String>,
    /// The parent it says.
    pub parent: Option<String>,
}

/// The bundles: how locale IDs resolve over them, and their rules.
#[derive(Clone, Debug, Default)]
pub struct IcuCollations {
    model: LocaleModel,
    rules: BTreeMap<(String, String), String>,
}

/// A bundle from its resource table.
fn bundle(res: &Res) -> Result<Bundle, String> {
    let name = |key: &str| res.get(key).and_then(Res::as_str).map(str::to_owned);
    let mut out = Bundle { alias: name("%%ALIAS"), parent: name("%%Parent"), ..Bundle::default() };
    let Some(Res::Table(entries)) = res.get("collations") else {
        return Ok(out);
    };
    out.has_collations = true;
    for (key, value) in entries {
        if key == "default" {
            out.default = Some(value.as_str().ok_or("a default that is not a string")?.to_owned());
            continue;
        }
        let rules = value
            .get("Sequence")
            .and_then(Res::as_str)
            .ok_or_else(|| format!("collation {key} without its rules"))?;
        out.collations.push((key.clone(), rules.to_owned()));
    }
    Ok(out)
}

impl IcuCollations {
    /// The bundles in the files of `source` under `dir`, but the ones whose names are other spellings of a locale (`de_`,
    /// `de__PHONEBOOK`).
    pub fn read(source: &dyn Source, dir: &str) -> Result<IcuCollations, String> {
        let mut bundles = BTreeMap::new();
        for file in source.names() {
            let Some(name) = file.strip_prefix(dir).and_then(|f| f.strip_suffix(".txt")) else {
                continue;
            };
            if name.ends_with('_') || name.contains("__") {
                continue;
            }
            let (key, res) =
                resbundle::parse(&source.read(file)?).map_err(|e| format!("{file}: {}", e.0))?;
            if key != name {
                return Err(format!("{file}: the bundle is named {key}"));
            }
            bundles.insert(key, bundle(&res).map_err(|e| format!("{file}: {e}"))?);
        }
        IcuCollations::new(bundles)
    }

    /// The collations of `bundles`, which must include a root with a `standard` collation.
    pub fn new(bundles: BTreeMap<String, Bundle>) -> Result<IcuCollations, String> {
        let mut rules = BTreeMap::new();
        let mut infos = BTreeMap::new();
        for (name, b) in bundles {
            let types = b.collations.iter().map(|(ty, _)| ty.clone()).collect();
            for (ty, text) in b.collations {
                rules.insert((name.clone(), ty), text);
            }
            let (alias, parent) = (b.alias, b.parent);
            let info = BundleInfo {
                has_collations: b.has_collations,
                default: b.default,
                types,
                alias,
                parent,
            };
            infos.insert(name, info);
        }
        Ok(IcuCollations { model: LocaleModel::new(infos)?, rules })
    }

    /// How locale IDs resolve over the bundles.
    pub fn model(&self) -> &LocaleModel {
        &self.model
    }

    /// The bundle where the rules of `collation` are found looking from `locale` up, and the rules.
    pub fn rules(&self, locale: &str, collation: &str) -> Option<(&str, &str)> {
        let owner = self.model.owner(locale, collation)?;
        let text = &self.rules[&(owner.to_owned(), collation.to_owned())];
        Some((owner, text.as_str()))
    }

    /// What ICU opens for the locale ID `requested`.
    pub fn resolve(&self, requested: &str) -> Resolved {
        self.model.resolve(requested)
    }

    /// Whether `requested` is exact: ICU's valid locale for it is the same string.
    pub fn accepts(&self, requested: &str) -> bool {
        self.model.accepts(requested)
    }

    /// Every exact locale ID.
    pub fn accepted(&self) -> Vec<String> {
        self.model.accepted()
    }
}
