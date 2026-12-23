//! The data of CLDR by locale: the resource bundles of ICU as one tree of tables, arrays, strings and numbers, where
//! equal parts are stored once, and the lookups with what a locale inherits.
//!
//! The binary form is [`MAGIC`], the offset of the root, and the nodes one after the other, each after the ones it
//! holds. A node is a byte for its kind, a length and its content; the ones it holds go by their offset. All numbers
//! are of 32 bits, little-endian.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The first bytes of the binary form.
const MAGIC: &[u8; 8] = b"RTCLDR01";
/// The table that the bundles of each category are in, and the one of the data without a locale.
const SUPPLEMENTAL: &str = "supplemental";
/// The bundle of a category with what is the same in every locale.
const WITHOUT_LOCALE: &str = "supplementalData";
/// How long the code of a country is.
const REGION: std::ops::RangeInclusive<usize> = 2..=3;
/// The bundle that every locale inherits from.
const ROOT: &str = "root";
/// The string of what a locale does not have, though a parent has it.
const NOTHING: &str = "∅∅∅";
/// The start of an alias to a path of the same locale.
const LOCALE: &str = "/LOCALE/";
/// How many aliases a lookup follows, as many as ICU.
const ALIASES: usize = 256;

const STRING: u8 = 0;
const TABLE: u8 = 1;
const ARRAY: u8 = 2;
const INTS: u8 = 3;
const ALIAS: u8 = 4;

/// Data that is not the binary form of the bundles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidBundles;

impl std::fmt::Display for InvalidBundles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the data is not of the bundles of rt-cldr")
    }
}

impl std::error::Error for InvalidBundles {}

/// Writes nodes, each one once.
#[derive(Debug, Default)]
pub struct Writer {
    bytes: Vec<u8>,
    places: HashMap<Vec<u8>, u32>,
}

/// A node already written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node(u32);

impl Writer {
    fn node(&mut self, kind: u8, length: usize, content: impl IntoIterator<Item = u8>) -> Node {
        let mut node = vec![kind];
        node.extend(small(length).to_le_bytes());
        node.extend(content);
        let next = small(MAGIC.len() + 4 + self.bytes.len());
        Node(*self.places.entry(node).or_insert_with_key(|node| {
            self.bytes.extend(node);
            next
        }))
    }

    /// A string.
    pub fn string(&mut self, text: &str) -> Node {
        self.node(STRING, text.len(), text.bytes())
    }

    /// Another name of the resource at `path`.
    pub fn alias(&mut self, path: &str) -> Node {
        self.node(ALIAS, path.len(), path.bytes())
    }

    /// Numbers.
    pub fn ints(&mut self, numbers: &[i32]) -> Node {
        self.node(INTS, numbers.len(), numbers.iter().flat_map(|n| n.to_le_bytes()))
    }

    /// An array of nodes.
    pub fn array(&mut self, nodes: &[Node]) -> Node {
        self.node(ARRAY, nodes.len(), nodes.iter().flat_map(|node| node.0.to_le_bytes()))
    }

    /// A table.
    pub fn table(&mut self, entries: &BTreeMap<String, Node>) -> Node {
        let places: Vec<u32> = entries.iter().flat_map(|(key, node)| [self.string(key).0, node.0]).collect();
        self.node(TABLE, entries.len(), places.into_iter().flat_map(u32::to_le_bytes))
    }

    /// The binary form of the bundles with the root `root`: a table of the categories, each a table of its bundles.
    #[must_use]
    pub fn finish(self, root: Node) -> Vec<u8> {
        [MAGIC, &root.0.to_le_bytes()[..], &self.bytes].concat()
    }
}

fn small(n: usize) -> u32 {
    u32::try_from(n).expect("the bundles take less than 4 GiB")
}

/// A value of a bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'a> {
    /// A string.
    Str(&'a str),
    /// A table.
    Table(Table<'a>),
    /// An array.
    Array(Array<'a>),
    /// Numbers.
    Ints(Ints<'a>),
}

impl<'a> Value<'a> {
    /// The string, if this is one.
    #[must_use]
    pub fn as_str(self) -> Option<&'a str> {
        if let Value::Str(text) = self { Some(text) } else { None }
    }

    /// The table, if this is one.
    #[must_use]
    pub fn as_table(self) -> Option<Table<'a>> {
        if let Value::Table(table) = self { Some(table) } else { None }
    }

    /// The array, if this is one.
    #[must_use]
    pub fn as_array(self) -> Option<Array<'a>> {
        if let Value::Array(array) = self { Some(array) } else { None }
    }

    /// The numbers, if they are.
    #[must_use]
    pub fn as_ints(self) -> Option<Ints<'a>> {
        if let Value::Ints(ints) = self { Some(ints) } else { None }
    }
}

/// Numbers of a bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ints<'a>(&'a [u8]);

impl<'a> Ints<'a> {
    /// The numbers in order.
    pub fn iter(self) -> impl Iterator<Item = i32> + 'a {
        self.0.as_chunks().0.iter().copied().map(i32::from_le_bytes)
    }
}

/// An array of a bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Array<'a>(Held<'a>);

impl<'a> Array<'a> {
    /// The value at `at`.
    #[must_use]
    pub fn get(self, at: usize) -> Option<Value<'a>> {
        self.0.value(at)
    }

    /// The values in order.
    pub fn iter(self) -> impl Iterator<Item = Value<'a>> {
        (0..self.0.places.len() / 4).filter_map(move |at| self.get(at))
    }
}

/// A table of a bundle, without what the locale inherits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Table<'a>(Held<'a>);

impl<'a> Table<'a> {
    /// How many entries it has.
    fn len(self) -> usize {
        self.0.places.len() / 8
    }

    fn key(self, at: usize) -> Option<&'a str> {
        match self.0.found(at * 2)? {
            Found::Value(Value::Str(key)) => Some(key),
            _ => None,
        }
    }

    fn found(self, key: &str) -> Option<Found<'a>> {
        let (mut low, mut high) = (0, self.len());
        while low < high {
            let middle = usize::midpoint(low, high);
            match self.key(middle)?.cmp(key) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Equal => return self.0.found(middle * 2 + 1),
                std::cmp::Ordering::Greater => high = middle,
            }
        }
        None
    }

    /// The value of `key`; `None` too if it is an alias, which only a [`Bundle`] follows.
    #[must_use]
    pub fn get(self, key: &str) -> Option<Value<'a>> {
        self.found(key)?.value()
    }

    /// The keys and their values, by key, without the aliases.
    pub fn iter(self) -> impl Iterator<Item = (&'a str, Value<'a>)> {
        (0..self.len()).filter_map(move |at| Some((self.key(at)?, self.0.value(at * 2 + 1)?)))
    }
}

/// The offsets of the nodes that a node holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held<'a> {
    /// The bytes before the node: what it holds is there, so that no node holds itself.
    before: &'a [u8],
    places: &'a [u8],
}

impl<'a> Held<'a> {
    fn found(self, at: usize) -> Option<Found<'a>> {
        read(self.before, number(self.places, at * 4)?)
    }

    fn value(self, at: usize) -> Option<Value<'a>> {
        self.found(at)?.value()
    }
}

#[derive(Clone, Copy, Debug)]
enum Found<'a> {
    Value(Value<'a>),
    Alias(&'a str),
}

impl<'a> Found<'a> {
    fn value(self) -> Option<Value<'a>> {
        if let Found::Value(value) = self { Some(value) } else { None }
    }
}

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    let number = u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?);
    usize::try_from(number).ok()
}

/// The node at `at`.
fn read(bytes: &[u8], at: usize) -> Option<Found<'_>> {
    let (kind, length) = (*bytes.get(at)?, number(bytes, at + 1)?);
    let size = match kind {
        STRING | ALIAS => 1,
        TABLE => 8,
        _ => 4,
    };
    let content = bytes.get(at + 5..)?.get(..length.checked_mul(size)?)?;
    let held = Held { before: &bytes[..at], places: content };
    Some(match kind {
        STRING => Found::Value(Value::Str(std::str::from_utf8(content).ok()?)),
        ALIAS => Found::Alias(std::str::from_utf8(content).ok()?),
        TABLE => Found::Value(Value::Table(Table(held))),
        ARRAY => Found::Value(Value::Array(Array(held))),
        INTS => Found::Value(Value::Ints(Ints(content))),
        _ => return None,
    })
}

/// The bundles of every category and locale.
#[derive(Clone, Debug)]
pub struct Bundles<'a> {
    categories: Table<'a>,
}

impl<'a> Bundles<'a> {
    /// The bundles of a binary form.
    ///
    /// # Errors
    ///
    /// When `bytes` does not start as one or has no root table.
    pub fn new(bytes: &'a [u8]) -> Result<Bundles<'a>, InvalidBundles> {
        let root = number(bytes, MAGIC.len()).filter(|_| bytes.starts_with(MAGIC)).ok_or(InvalidBundles)?;
        let root = read(bytes, root).and_then(Found::value).and_then(Value::as_table);
        root.map(|categories| Bundles { categories }).ok_or(InvalidBundles)
    }

    fn table(&self, category: &str, name: &str) -> Option<Table<'a>> {
        self.categories.get(category)?.as_table()?.get(name)?.as_table()
    }

    /// The table `name` of the data without a locale: `plurals`, `metaZones`.
    #[must_use]
    pub fn supplemental(&self, name: &str) -> Option<Table<'a>> {
        self.table(SUPPLEMENTAL, name)
    }

    /// The table of a category, `curr`, with what is the same in every locale.
    #[must_use]
    pub fn without_locale(&self, category: &str) -> Option<Table<'a>> {
        self.table(category, WITHOUT_LOCALE)
    }

    /// Whether there are texts of its own for `locale`, `es_MX`, or it is another name of one that has them.
    #[must_use]
    pub fn has(&self, locale: &str) -> bool {
        locale != ROOT && (self.table("locales", locale).is_some() || self.with_script(locale).is_some())
    }

    /// The locale with the script that its country writes, when only that one has texts: `kk_Arab_CN` for `kk_CN`.
    fn with_script(&self, locale: &str) -> Option<String> {
        let (language, region) = locale.split_once('_').filter(|(_, region)| REGION.contains(&region.len()))?;
        let all_likely = self.supplemental("likelySubtags")?;
        let likely = all_likely.get(locale).or_else(|| all_likely.get(language))?.as_str()?;
        let script = likely.split('_').nth(1)?;
        let whole = format!("{language}_{script}_{region}");
        (self.table("locales", locale).is_none() && self.table("locales", &whole).is_some()).then_some(whole)
    }

    /// Every name that [`Bundles::has`] knows, those of the same locale included.
    #[must_use]
    pub fn all_names(&self) -> Vec<String> {
        let all = self.categories.get("locales").and_then(Value::as_table).into_iter().flat_map(Table::iter);
        let without_script = |name: &str| {
            let (language, rest) = name.split_once('_')?;
            let (_, region) = rest.split_once('_')?;
            Some(format!("{language}_{region}")).filter(|name| self.with_script(name).is_some())
        };
        let names: BTreeSet<String> = all
            .filter(|(name, _)| *name != ROOT)
            .flat_map(|(name, _)| [Some(name.to_owned()), without_script(name)])
            .flatten()
            .collect();
        names.into_iter().collect()
    }

    /// The names of the locales, without the root and the other names of a locale.
    #[must_use]
    pub fn locales(&self) -> Vec<&'a str> {
        let all = self.categories.get("locales").and_then(Value::as_table);
        let own = |(name, bundle): (&'a str, Value<'a>)| {
            (name != ROOT && bundle.as_table()?.get("%%ALIAS").is_none()).then_some(name)
        };
        all.into_iter().flat_map(Table::iter).filter_map(own).collect()
    }

    /// The parent that a locale has instead of its name without the last subtag.
    fn said_parent(&self, locale: &str) -> Option<&'a str> {
        self.supplemental("parents")?.get(locale)?.as_str()
    }

    /// `locale`, by the name of its bundles, and the locales it inherits from, the root last.
    #[must_use]
    pub fn chain<'n>(&self, locale: &'n str) -> Vec<Cow<'n, str>>
    where
        'a: 'n,
    {
        let mut chain: Vec<Cow<'n, str>> = Vec::new();
        let mut next: Cow<'n, str> = Cow::Borrowed(locale);
        while next != ROOT && !chain.contains(&next) {
            let alias = self.table("locales", &next).and_then(|bundle| bundle.get("%%ALIAS")?.as_str());
            if let Some(name) = alias {
                next = Cow::Borrowed(name);
                continue;
            }
            if let Some(whole) = self.with_script(&next) {
                next = Cow::Owned(whole);
                continue;
            }
            let parent = match self.said_parent(&next) {
                Some(parent) => Cow::Borrowed(parent),
                None => match &next {
                    Cow::Borrowed(name) => Cow::Borrowed(name.rsplit_once('_').map_or(ROOT, |(parent, _)| parent)),
                    Cow::Owned(name) => Cow::Owned(name.rsplit_once('_').map_or(ROOT, |(parent, _)| parent).to_owned()),
                },
            };
            chain.push(std::mem::replace(&mut next, parent));
        }
        chain.push(Cow::Borrowed(ROOT));
        chain
    }

    /// The bundle of `category` (`locales`, `curr`, `lang`, `region`, `unit`, `zone`) for `locale`, `es_MX`, with what
    /// it inherits.
    #[must_use]
    pub fn open(&self, category: &str, locale: &str) -> Bundle<'a> {
        Bundle { tables: self.chain(locale).iter().filter_map(|name| self.table(category, name)).collect() }
    }

    /// The binary form with only `locales`, what they inherit from and the data without a locale. A locale that is not
    /// there adds what it would inherit.
    #[must_use]
    pub fn select(&self, locales: &[&str]) -> Vec<u8> {
        let mut names: BTreeSet<Cow<'_, str>> = locales.iter().flat_map(|locale| self.chain(locale)).collect();
        // Another name of a locale keeps its bundle, which says the name.
        names.extend(locales.iter().map(|locale| Cow::Borrowed(*locale)));
        names.insert(Cow::Borrowed(WITHOUT_LOCALE));
        let mut copy = Copy::default();
        let categories = self.categories.iter().filter_map(|(category, bundles)| {
            let bundles = bundles.as_table()?.iter();
            let bundles = bundles.filter(|(name, _)| category == SUPPLEMENTAL || names.contains(*name));
            let bundles = bundles.map(|(name, bundle)| (name.to_owned(), copy.value(bundle))).collect();
            Some((category.to_owned(), copy.writer.table(&bundles)))
        });
        let categories = categories.collect();
        let root = copy.writer.table(&categories);
        copy.writer.finish(root)
    }
}

/// Copies nodes to a new binary form.
#[derive(Default)]
struct Copy {
    writer: Writer,
}

impl Copy {
    fn held(&mut self, held: Held<'_>, at: usize) -> Option<Node> {
        Some(match held.found(at)? {
            Found::Value(value) => self.value(value),
            Found::Alias(path) => self.writer.alias(path),
        })
    }

    fn value(&mut self, value: Value<'_>) -> Node {
        match value {
            Value::Str(text) => self.writer.string(text),
            Value::Ints(ints) => self.writer.ints(&ints.iter().collect::<Vec<_>>()),
            Value::Array(Array(held)) => {
                let nodes: Vec<Node> = (0..held.places.len() / 4).filter_map(|at| self.held(held, at)).collect();
                self.writer.array(&nodes)
            }
            Value::Table(table) => {
                let entry = |at| Some((table.key(at)?.to_owned(), self.held(table.0, at * 2 + 1)?));
                let entries = (0..table.len()).filter_map(entry).collect();
                self.writer.table(&entries)
            }
        }
    }
}

/// The bundles of a locale in a category, from its own to the root.
#[derive(Clone, Debug)]
pub struct Bundle<'a> {
    tables: Vec<Table<'a>>,
}

/// What is at a path of one table.
enum Step<'a> {
    Nothing,
    Value(Value<'a>),
    /// The path that an alias on the way leads to.
    Moved(String),
}

fn step<'a>(table: Table<'a>, path: &str) -> Step<'a> {
    let mut value = Value::Table(table);
    let mut rest = path;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('/').unwrap_or((rest, ""));
        let found = match value {
            Value::Table(table) => table.found(key),
            Value::Array(array) => key.parse().ok().and_then(|at| array.0.found(at)),
            _ => None,
        };
        rest = after;
        value = match found {
            None => return Step::Nothing,
            Some(Found::Value(value)) => value,
            Some(Found::Alias(to)) => {
                let to = to.strip_prefix(LOCALE).unwrap_or(to);
                return Step::Moved(if rest.is_empty() { to.to_owned() } else { format!("{to}/{rest}") });
            }
        };
    }
    Step::Value(value)
}

impl<'a> Bundle<'a> {
    /// The value at `path`, keys and places in arrays between `/`, in the first locale that has it. A table is the one
    /// of that locale: [`entries`](Self::entries) adds what it inherits.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<Value<'a>> {
        self.follow(path, &mut |_| true).1
    }

    /// The string at `path`.
    #[must_use]
    pub fn str(&self, path: &str) -> Option<&'a str> {
        self.get(path)?.as_str()
    }

    /// The entries of the table at `path`, by key, with the ones it inherits.
    #[must_use]
    pub fn entries(&self, path: &str) -> BTreeMap<&'a str, Value<'a>> {
        let mut entries = BTreeMap::new();
        self.follow(path, &mut |value| {
            for (key, value) in value.as_table().into_iter().flat_map(Table::iter) {
                entries.entry(key).or_insert(value);
            }
            false
        });
        entries.retain(|_, value| value.as_str() != Some(NOTHING));
        entries
    }

    /// The table of each locale at `path`, from its own to the root. An entry of one hides the same of the next ones.
    #[must_use]
    pub fn tables(&self, path: &str) -> Vec<Table<'a>> {
        let mut tables = Vec::new();
        self.follow(path, &mut |value| {
            tables.extend(value.as_table());
            false
        });
        tables
    }

    /// Gives `take` what each locale has at `path`, until it takes one. An alias goes on from the first locale at the
    /// path it says, as in ICU.
    fn follow(&self, path: &str, take: &mut dyn FnMut(Value<'a>) -> bool) -> (String, Option<Value<'a>>) {
        let mut path = path.to_owned();
        'alias: for _ in 0..ALIASES {
            for table in &self.tables {
                match step(*table, &path) {
                    Step::Nothing => {}
                    Step::Value(Value::Str(NOTHING)) => return (path, None),
                    Step::Value(value) => {
                        if take(value) {
                            return (path, Some(value));
                        }
                    }
                    Step::Moved(to) => {
                        path = to;
                        continue 'alias;
                    }
                }
            }
            break;
        }
        (path, None)
    }
}
