//! The collations of a program: the root and the tailorings of its locales, read from their binary form. The mappings of
//! a tailoring over the root are built the first time a collation uses it.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use crate::Collation;
use crate::data::{Ce, DataError, Tables};
use crate::elements::{Mappings, elements_numeric};
use crate::locale_data::{LocaleTables, TailoringData};
use crate::locales::LocaleModel;
use crate::options::Settings;
use crate::reorder::Reordering;
use crate::root::Root;
use crate::sortkey::{KeyOptions, Strength, sort_key};
use crate::tailored::Tailored;

/// One of the tailorings of a [`Collations`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TailoringId(usize);

/// A tailoring ready for lookups.
#[derive(Debug)]
struct Built {
    mappings: Tailored<Arc<Root>>,
    reordering: Option<Reordering>,
}

/// The root collation and the tailorings of some locales.
#[derive(Debug)]
pub struct Collations {
    root: Arc<Root>,
    model: LocaleModel,
    index: HashMap<(String, String), TailoringId>,
    data: Vec<TailoringData>,
    built: Vec<OnceLock<Built>>,
}

impl Collations {
    /// The collations of the root `tables` and the `locales`.
    ///
    /// # Errors
    ///
    /// When the locales have no root, or a tailoring reorders the scripts in a way that does not exist.
    pub fn new(tables: Tables, locales: LocaleTables) -> Result<Collations, String> {
        let root = Arc::new(Root::new(tables));
        let model = locales.model()?;
        let mut index = HashMap::new();
        let mut data = Vec::new();
        for (bundle, ty, tailoring) in locales.tailorings {
            reordering(&root, &tailoring).map_err(|e| format!("{bundle} {ty}: {e}"))?;
            index.insert((bundle, ty), TailoringId(data.len()));
            data.push(tailoring);
        }
        let built = data.iter().map(|_| OnceLock::new()).collect();
        Ok(Collations { root, model, index, data, built })
    }

    /// The collations read from the binary form of [`Tables`] and of [`LocaleTables`].
    ///
    /// # Errors
    ///
    /// When the bytes are of another format, or as [`Collations::new`].
    pub fn from_bytes(root: &[u8], locales: &[u8]) -> Result<Collations, String> {
        let text = |e: DataError| e.to_string();
        Collations::new(
            Tables::from_bytes(root).map_err(text)?,
            LocaleTables::from_bytes(locales).map_err(text)?,
        )
    }

    /// The root collation.
    #[must_use]
    pub fn root(&self) -> &Root {
        &self.root
    }

    /// How locale IDs resolve over the locales.
    #[must_use]
    pub fn model(&self) -> &LocaleModel {
        &self.model
    }

    /// The collation that ICU opens for a locale ID (`sv`, `de@collation=phonebook`), with the options its tailoring
    /// sets. A locale that is not here opens the nearest one it falls back to.
    #[must_use]
    pub fn collation(&self, locale: &str) -> Collation {
        let resolved = self.model.resolve(locale);
        let tailoring = self.index.get(&(resolved.locale, resolved.collation)).copied();
        let mut c = Collation { tailoring, ..Collation::default() };
        let Some(TailoringId(id)) = tailoring else { return c };
        let s = &self.data[id].settings;
        c.strength = s.strength.unwrap_or(c.strength);
        c.alternate = s.alternate.unwrap_or(c.alternate);
        c.case_first = s.case_first.unwrap_or(c.case_first);
        c.case_level = s.case_level.unwrap_or(c.case_level);
        c.numeric_ordering = s.numeric_ordering.unwrap_or(c.numeric_ordering);
        c.max_variable = s.max_variable.unwrap_or(c.max_variable);
        c.normalization = s.normalization.unwrap_or(c.normalization);
        c.backwards = s.backwards;
        c
    }

    /// What the tailoring of a collation sets; `None` for the root.
    #[must_use]
    pub fn settings(&self, collation: &Collation) -> Option<&Settings> {
        collation.tailoring.map(|TailoringId(id)| &self.data[id].settings)
    }

    /// The mappings of a tailoring over the root. The mappings of the tables are what remained after
    /// `[suppressContractions]`, so it applies first.
    fn built(&self, TailoringId(id): TailoringId) -> &Built {
        self.built[id].get_or_init(|| {
            let t = &self.data[id];
            let mut mappings = Tailored::new(Arc::clone(&self.root));
            for (lo, hi) in &t.suppressed {
                mappings.suppress_contractions(*lo, *hi);
            }
            for (before, cps, ces) in &t.mappings {
                mappings.insert_context(before, cps, ces.clone());
            }
            Built { mappings, reordering: reordering(&self.root, t).unwrap_or_default() }
        })
    }

    /// The sort key of a string.
    #[must_use]
    pub fn sort_key(&self, collation: &Collation, s: &str) -> Vec<u8> {
        self.sort_key_code_points(collation, &s.chars().map(u32::from).collect::<Vec<_>>())
    }

    /// The sort key of any code points, lone surrogates included.
    #[must_use]
    pub fn sort_key_code_points(&self, collation: &Collation, cps: &[u32]) -> Vec<u8> {
        match collation.tailoring.map(|id| self.built(id)) {
            Some(b) => collation.sort_key_in(&b.mappings, &self.root, b.reordering.as_ref(), cps),
            None => collation.sort_key_in(&self.root, &self.root, None, cps),
        }
    }

    /// Compares two strings.
    #[must_use]
    pub fn compare(&self, collation: &Collation, a: &str, b: &str) -> Ordering {
        self.sort_key(collation, a).cmp(&self.sort_key(collation, b))
    }
}

/// The script reordering a tailoring asks for, if any.
fn reordering(root: &Root, t: &TailoringData) -> Result<Option<Reordering>, String> {
    Reordering::new(t.settings.reorder.as_deref().unwrap_or_default(), root.groups())
}

impl Collation {
    /// The sort key of code points with the elements of `mappings` (the root or a tailoring over
    /// `root`) and a script reordering.
    pub fn sort_key_in<M: Mappings<Element = Ce>>(
        &self,
        mappings: &M,
        root: &Root,
        reorder: Option<&Reordering>,
        cps: &[u32],
    ) -> Vec<u8> {
        let text = if self.normalization {
            root.nfd(cps.iter().copied())
        } else {
            root.decompose(cps.iter().copied())
        };
        let ces = elements_numeric(mappings, &text, self.numeric_ordering);
        let nfd = if self.strength == Strength::Identical && !self.normalization {
            root.nfd(cps.iter().copied())
        } else {
            text
        };
        let options = KeyOptions {
            strength: self.strength,
            alternate: self.alternate,
            variable_top: root.variable_top_for(self.max_variable),
            case_first: self.case_first,
            case_level: self.case_level,
            backwards: self.backwards,
            reorder,
        };
        sort_key(&ces, &nfd, &options)
    }
}
