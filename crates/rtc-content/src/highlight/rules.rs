//! The rules of the `TextMate` grammars, read when a text needs them.

use std::collections::HashMap;
use std::rc::Rc;

use rt_json_core::{Object, Value};

/// The number of a rule.
pub(super) type RuleId = usize;

/// The scope of a rule, which may have parts of the match.
pub(super) type Name = Option<Rc<str>>;

/// What a group of a match is.
#[derive(Clone, Debug)]
pub(super) struct Capture {
    pub name: Name,
    /// The rule that reads its text.
    pub rule: Option<RuleId>,
}

/// The groups of a match by their number.
pub(super) type Captures = Rc<[Option<Capture>]>;

/// How a rule ends.
#[derive(Clone, Debug)]
pub(super) struct Last {
    /// The expression of its end, or the one that each of its lines has to start with.
    pub source: Rc<str>,
    pub captures: Captures,
    pub is_while: bool,
    /// The rules inside go before the end.
    pub is_late: bool,
}

/// A rule of a grammar.
#[derive(Clone, Debug)]
pub(super) struct Rule {
    pub name: Name,
    /// The scope of what is between its start and its end.
    pub content: Name,
    /// What it matches; a rule that has only others inside matches nothing.
    pub source: Option<Rc<str>>,
    pub captures: Captures,
    pub last: Option<Last>,
    /// The rules that it has inside.
    pub inside: Rc<[RuleId]>,
}

/// A rule of a file with the repositories where it is written, the closest first.
#[derive(Clone)]
struct Written<'g> {
    rule: &'g Object,
    grammar: &'g Value,
    repositories: Option<Rc<Repository<'g>>>,
}

struct Repository<'g> {
    rules: &'g Object,
    outer: Option<Rc<Self>>,
}

/// The rules of a grammar and of those that it includes.
pub(super) struct Rules<'g> {
    grammars: fn(&str) -> Option<&'g Value>,
    /// The grammar of the text.
    base: &'g Value,
    /// Each rule; one that is being read is not there yet.
    all: Vec<Option<Rule>>,
    /// The rules that are read, by where they are.
    known: HashMap<*const Object, RuleId>,
}

fn text(rule: &Object, key: &str) -> Name {
    rule.get(key).and_then(Value::as_str).map(Rc::from)
}

impl<'g> Rules<'g> {
    /// The rules of `base`, whose first one is the whole grammar.
    pub fn new(base: &'g Value, grammars: fn(&str) -> Option<&'g Value>) -> Self {
        let mut rules = Self { grammars, base, all: Vec::new(), known: HashMap::new() };
        rules.root(base);
        rules
    }

    pub fn get(&self, id: RuleId) -> Option<&Rule> {
        self.all.get(id)?.as_ref()
    }

    fn root(&mut self, grammar: &'g Value) -> Option<RuleId> {
        let rule = grammar.as_object()?;
        Some(self.read(&Written { rule, grammar, repositories: None }))
    }

    /// The number of a rule, which is read the first time.
    fn read(&mut self, written: &Written<'g>) -> RuleId {
        let place = std::ptr::from_ref(written.rule);
        if let Some(id) = self.known.get(&place) {
            return *id;
        }
        let id = self.all.len();
        self.all.push(None);
        self.known.insert(place, id);
        let rule = written.rule;
        let own = rule.get("repository").and_then(Value::as_object);
        let outer = written.repositories.clone();
        let repositories = own.map(|rules| Rc::new(Repository { rules, outer: outer.clone() })).or(outer);
        let here = Written { repositories, ..written.clone() };
        let begin = text(rule, "begin");
        let last = begin.as_ref().map(|_| self.last(&here));
        let first =
            if begin.is_some() { rule.get("beginCaptures").or(rule.get("captures")) } else { rule.get("captures") };
        let captures = self.captures(first, &here);
        let source = text(rule, "match").or(begin);
        let is_match = rule.get("match").is_some();
        let inside = if is_match { Rc::default() } else { self.inside(&here) };
        self.all[id] =
            Some(Rule { name: text(rule, "name"), content: text(rule, "contentName"), source, captures, last, inside });
        id
    }

    fn last(&mut self, here: &Written<'g>) -> Last {
        let rule = here.rule;
        let is_while = rule.get("while").is_some();
        let (source, captures) = if is_while { ("while", "whileCaptures") } else { ("end", "endCaptures") };
        Last {
            // One without an end goes on until that of the rule where it is.
            source: text(rule, source).unwrap_or_else(|| Rc::from("(?!)")),
            captures: self.captures(rule.get(captures).or(rule.get("captures")), here),
            is_while,
            is_late: rule.get("applyEndPatternLast").is_some_and(|value| !matches!(value, Value::Bool(false))),
        }
    }

    fn captures(&mut self, captures: Option<&'g Value>, here: &Written<'g>) -> Captures {
        let Some(captures) = captures.and_then(Value::as_object) else { return Rc::default() };
        let mut out = Vec::new();
        for (key, value) in captures.iter() {
            let (Ok(number), Some(rule)) = (key.parse::<usize>(), value.as_object()) else { continue };
            if out.len() <= number {
                out.resize(number + 1, None);
            }
            let is_read = rule.get("patterns").is_some();
            let id = is_read.then(|| self.read(&Written { rule, ..here.clone() }));
            out[number] = Some(Capture { name: text(rule, "name"), rule: id });
        }
        out.into()
    }

    fn inside(&mut self, here: &Written<'g>) -> Rc<[RuleId]> {
        let patterns = match here.rule.get("patterns").and_then(Value::as_array) {
            Some(patterns) => patterns.iter().collect(),
            // A rule that is only the name of another one.
            None if here.rule.get("include").is_some() => {
                return self.included(here.rule, here).into_iter().collect();
            }
            None => Vec::new(),
        };
        let rules = patterns.into_iter().filter_map(Value::as_object);
        rules.filter_map(|rule| self.included(rule, here)).collect()
    }

    /// The rule of a pattern, or the one that it names.
    fn included(&mut self, rule: &'g Object, here: &Written<'g>) -> Option<RuleId> {
        let Some(name) = rule.get("include").and_then(Value::as_str) else {
            return Some(self.read(&Written { rule, ..here.clone() }));
        };
        match name.split_once('#') {
            None if name == "$self" => self.root(here.grammar),
            None if name == "$base" => self.root(self.base),
            None => self.root((self.grammars)(name)?),
            Some(("", key)) => {
                let mut next = here.repositories.as_deref();
                while let Some(repository) = next {
                    if let Some(rule) = repository.rules.get(key).and_then(Value::as_object) {
                        return Some(self.read(&Written { rule, ..here.clone() }));
                    }
                    next = repository.outer.as_deref();
                }
                None
            }
            Some((scope, key)) => {
                let grammar = (self.grammars)(scope)?;
                let rules = grammar.get("repository").and_then(Value::as_object)?;
                let rule = rules.get(key).and_then(Value::as_object)?;
                let repositories = Some(Rc::new(Repository { rules, outer: None }));
                Some(self.read(&Written { rule, grammar, repositories }))
            }
        }
    }

    /// The rules that may start inside the rule `id`, in their order: those that match something.
    pub fn starts(&self, id: RuleId) -> Vec<RuleId> {
        let mut out = Vec::new();
        let mut open = Vec::new();
        self.add_starts(id, &mut open, &mut out);
        out
    }

    fn add_starts(&self, id: RuleId, open: &mut Vec<RuleId>, out: &mut Vec<RuleId>) {
        if open.contains(&id) {
            return;
        }
        open.push(id);
        for inside in self.get(id).map(|rule| rule.inside.clone()).iter().flat_map(|inside| inside.iter()) {
            match self.get(*inside) {
                Some(rule) if rule.source.is_some() => out.push(*inside),
                _ => self.add_starts(*inside, open, out),
            }
        }
        open.pop();
    }
}
