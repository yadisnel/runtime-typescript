//! The reads of narrowed places that may find a value of another type. TypeScript keeps what a condition or
//! an assignment says of a variable or of a property through the calls and the waits after it, which may change what the
//! place holds. This finds the reads where nothing did: compiled code asks the value in all the others.
//!
//! A place is fresh when nothing ran since a read of it or an assignment to it that could give it another value. The
//! analysis keeps the fresh places and not the others, so a read that it says nothing about is asked too.

use std::collections::{BTreeSet, HashMap, HashSet};

use rtc_swc::ast::{Expr, Lit, MemberExpr, MemberProp, OptChainBase};
use rtc_swc::common::Span;
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;

use crate::devirt::Targets;
use crate::model::{FunctionId, FunctionKind, Model, Named, peel};
use crate::purity::{Purities, Purity};
use crate::reach::Reach;
use crate::stale_walk::Walker;
use crate::uses::{MemberUseKind, NameUse, Uses};

/// How a read of a narrowed place takes its value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reading {
    /// The value is of the type that the read has.
    Sure,
    /// The value may be of another type, and the code only tests it or gives it to what takes any value that the
    /// declaration lets it have.
    Tested,
    /// The value may be of another type, so the read asks it.
    #[default]
    Asked,
}

/// How each narrowed place is read.
#[derive(Clone, Debug, Default)]
pub struct Stale {
    readings: HashMap<(usize, Span), Reading>,
    /// The texts and the numbers, by their bits, of the literal types that a place may have lost.
    texts: HashSet<String>,
    numbers: HashSet<u64>,
}

impl Stale {
    /// The reads of the functions of `reach`.
    #[must_use]
    pub fn of(model: &Model<'_>, reach: &Reach, calls: &Calls<'_>) -> Self {
        let world = World::of(model, reach, calls);
        let mut readings = HashMap::new();
        for function in &reach.functions {
            Walker::new(&world, *function, &mut readings).run();
        }
        let mut stale = Self { readings, ..Self::default() };
        for (file, span, read) in model.program.narrowed_reads() {
            if !read.passes && stale.reading(file, span) != Reading::Sure {
                stale.lose_literals(model, read.narrowed);
            }
        }
        stale
    }

    /// How the read at `span` of `file` takes its value, when its place is narrowed there.
    #[must_use]
    pub fn reading(&self, file: usize, span: Span) -> Reading {
        self.readings.get(&(file, span)).copied().unwrap_or_default()
    }

    /// Whether a value whose type is the literal `text` may be another text.
    #[must_use]
    pub fn loses_text(&self, text: &str) -> bool {
        self.texts.contains(text)
    }

    /// Whether a value whose type is the literal of the number with these `bits` may be another number.
    #[must_use]
    pub fn loses_number(&self, bits: u64) -> bool {
        self.numbers.contains(&bits)
    }

    fn lose_literals(&mut self, model: &Model<'_>, ty: TypeId) {
        let types = &model.program.types;
        for member in types.members(ty) {
            match types.get(member) {
                Type::StringLiteral(text) => drop(self.texts.insert(text.clone())),
                Type::NumberLiteral(bits) => drop(self.numbers.insert(*bits)),
                Type::EnumMember { value, .. } => self.lose_literals(model, *value),
                _ => {}
            }
        }
    }
}

/// What is known of the calls of the program.
#[derive(Clone, Copy, Debug)]
pub struct Calls<'a> {
    /// What each one calls.
    pub targets: &'a Targets,
    /// The purity of each function.
    pub purity: &'a Purities,
    /// The functions that write to an object they are given.
    pub writers: &'a BTreeSet<FunctionId>,
}

impl Calls<'_> {
    /// Whether `function` changes nothing that existed before it ran.
    pub(crate) fn is_quiet(&self, function: FunctionId) -> bool {
        self.purity.get(&function).is_some_and(|purity| *purity <= Purity::ReadsOnly)
            && !self.writers.contains(&function)
    }
}

/// A step of the way to a place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Step {
    /// The property with this name.
    Name(String),
    /// The element at this index, or at the one that a variable nothing assigns again holds. A property that the
    /// runtime writes, as the length of a list, is one too.
    At(String, Option<SymbolId>),
    /// The property whose name a variable that nothing assigns again holds.
    Key(SymbolId),
}

/// The properties that the runtime writes.
fn is_of_runtime(name: &str) -> bool {
    matches!(name, "length" | "size" | "lastIndex" | "byteLength" | "byteOffset")
}

/// A variable, or a property of what one or `this` holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Place {
    /// The variable; none for `this`.
    pub root: Option<SymbolId>,
    pub steps: Vec<Step>,
}

impl Place {
    /// The place `expr`, an expression of `file`, reads.
    pub fn of(model: &Model<'_>, file: usize, expr: &Expr) -> Option<Self> {
        let member = match peel(expr) {
            Expr::This(_) => return Some(Self::this()),
            Expr::Ident(name) => return Some(Self::of_name(model.symbol(file, name)?)),
            Expr::Member(member) => member,
            Expr::OptChain(chain) => match &*chain.base {
                OptChainBase::Member(member) => member,
                OptChainBase::Call(_) => return None,
            },
            _ => return None,
        };
        Self::of_member(model, file, member)
    }

    pub fn this() -> Self {
        Self { root: None, steps: Vec::new() }
    }

    pub fn of_name(symbol: SymbolId) -> Self {
        Self { root: Some(symbol), steps: Vec::new() }
    }

    /// The place `member` reads.
    pub fn of_member(model: &Model<'_>, file: usize, member: &MemberExpr) -> Option<Self> {
        if let Expr::Ident(object) = peel(&member.obj)
            && let Named::Namespace(module) = model.named_ident(file, object)
        {
            let name = crate::model::member_name(&member.prop)?;
            return Some(Self::of_name(model.export(module, &name)?));
        }
        let mut place = Self::of(model, file, &member.obj)?;
        place.steps.push(step(model, file, &member.prop)?);
        Some(place)
    }

    /// The place that holds the object of this one.
    pub fn holder(&self) -> Option<Self> {
        let (_, steps) = self.steps.split_last()?;
        Some(Self { root: self.root, steps: steps.to_vec() })
    }
}

/// What `prop` adds to the way to its object.
fn step(model: &Model<'_>, file: usize, prop: &MemberProp) -> Option<Step> {
    let named = |name: String| if is_of_runtime(&name) { Step::At(name, None) } else { Step::Name(name) };
    let MemberProp::Computed(computed) = prop else { return crate::model::member_name(prop).map(named) };
    match peel(&computed.expr) {
        Expr::Lit(Lit::Num(number)) => Some(Step::At(rtc_types::number_text(number.value), None)),
        Expr::Lit(Lit::Str(text)) => {
            let text = text.value.as_str()?;
            let is_index = text.parse::<u32>().is_ok();
            Some(if is_index { Step::At(text.to_owned(), None) } else { named(text.to_owned()) })
        }
        Expr::Ident(name) => {
            let symbol = model.symbol(file, name).filter(|symbol| !model.is_assigned(*symbol))?;
            let types = &model.program.types;
            let is_number = |ty| matches!(types.get(ty), Type::Number | Type::Native(_) | Type::NumberLiteral(_));
            let ty = model.program.type_of(file, &computed.expr)?;
            let is_index = types.members(ty).into_iter().all(is_number);
            Some(if is_index { Step::At(name.sym.to_string(), Some(symbol)) } else { Step::Key(symbol) })
        }
        _ => None,
    }
}

/// What may give a place another value, besides the code of the function that reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Exposure {
    /// Nothing.
    #[default]
    None,
    /// Code that waits for this function to end or to wait: the top level of a module, or a constructor that makes its
    /// object.
    Waits,
    /// The code that a call runs.
    Calls,
}

/// What code of others may run while some code does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Others {
    #[default]
    None,
    /// The functions that it calls.
    Called,
    /// Those and any code that waits.
    Waiting,
}

/// What some code does to the places.
#[derive(Clone, Debug, Default)]
pub(crate) struct Changes {
    pub others: Others,
    pub names: HashSet<SymbolId>,
    pub properties: HashSet<String>,
    /// Whether it writes an element, the length of a list or a property whose name only runs tell.
    pub elements: bool,
    pub any_property: bool,
    /// Whether it has a `break`.
    pub breaks: bool,
}

impl Changes {
    pub fn calls() -> Self {
        Self { others: Others::Called, ..Self::default() }
    }

    pub fn waits() -> Self {
        Self { others: Others::Waiting, ..Self::default() }
    }

    pub fn add(&mut self, other: &Self) {
        self.others = self.others.max(other.others);
        self.elements |= other.elements;
        self.any_property |= other.any_property;
        self.breaks |= other.breaks;
        self.names.extend(&other.names);
        self.properties.extend(other.properties.iter().cloned());
    }

    /// Whether they may give `place`, which has this `exposure`, another value.
    pub fn reach(&self, place: &Place, exposure: Exposure) -> bool {
        let writes_any = self.any_property || self.elements || !self.properties.is_empty();
        let is_written = |step: &Step| match step {
            Step::Name(name) => self.any_property || self.properties.contains(name),
            Step::At(name, None) => self.any_property || self.elements || self.properties.contains(name),
            Step::At(_, Some(key)) | Step::Key(key) => writes_any || self.names.contains(key),
        };
        self.others >= Others::Called && exposure == Exposure::Calls
            || self.others == Others::Waiting && exposure >= Exposure::Waits
            || place.root.is_some_and(|root| self.names.contains(&root))
            || place.steps.iter().any(is_written)
    }
}

/// What the program writes, and where.
pub(crate) struct World<'a, 'p> {
    pub model: &'a Model<'p>,
    pub calls: &'a Calls<'a>,
    /// The functions that assign each variable, after its declaration.
    names: HashMap<SymbolId, BTreeSet<FunctionId>>,
    properties: HashMap<String, Exposure>,
    /// Whether some code writes a property whose name only runs tell.
    writes_any: bool,
    /// The names of the accessors.
    pub getters: HashSet<String>,
    pub setters: HashSet<String>,
    /// Whether `instanceof` may run code of the program.
    pub has_instance_tests: bool,
}

impl<'a, 'p> World<'a, 'p> {
    fn of(model: &'a Model<'p>, reach: &Reach, calls: &'a Calls<'a>) -> Self {
        let named = |kind| {
            let of_kind = model.functions.iter().filter(move |function| function.kind == kind);
            of_kind.map(|function| function.name.clone()).collect()
        };
        let mut world = World {
            model,
            calls,
            names: HashMap::new(),
            properties: HashMap::new(),
            writes_any: false,
            getters: named(FunctionKind::Getter),
            setters: named(FunctionKind::Setter),
            has_instance_tests: model.functions.iter().any(|function| function.name == "[Symbol.hasInstance]"),
        };
        for function in &reach.functions {
            world.writes_of(*function, &model.uses[*function]);
        }
        for (symbol, uses) in &model.binding_uses {
            let module = model.modules.get(&model.program.symbols[*symbol].file);
            if let Some(module) = module {
                world.writes_of(*module, uses);
            }
        }
        world
    }

    fn writes_of(&mut self, function: FunctionId, uses: &Uses<'_>) {
        self.writes_any |= uses.writes_any;
        for (symbol, _) in uses.names.iter().filter(|(_, how)| *how == NameUse::Written) {
            self.names.entry(*symbol).or_default().insert(function);
        }
        let kind = self.model.functions[function].kind;
        for member in uses.members.iter().filter(|member| member.kind == MemberUseKind::Written) {
            let is_first = kind == FunctionKind::Module || kind == FunctionKind::Constructor && member.on_this;
            let exposure = if is_first { Exposure::Waits } else { Exposure::Calls };
            let known = self.properties.entry(member.name.clone()).or_default();
            *known = (*known).max(exposure);
        }
    }

    /// What may change `place` while `function` runs.
    pub fn exposure(&self, function: FunctionId, place: &Place) -> Exposure {
        let root = place.root.map_or(Exposure::None, |root| self.exposure_of_name(function, root));
        let of_step = |step: &Step| match step {
            Step::Name(_) if self.writes_any => Exposure::Calls,
            Step::Name(name) => self.properties.get(name).copied().unwrap_or_default(),
            Step::At(..) | Step::Key(_) => Exposure::Calls,
        };
        place.steps.iter().map(of_step).fold(root, Exposure::max)
    }

    fn exposure_of_name(&self, function: FunctionId, name: SymbolId) -> Exposure {
        let Some(writers) = self.names.get(&name) else { return Exposure::None };
        let is_own = self.model.owner(name) == Some(function);
        let exposure = |writer: &FunctionId| match self.model.functions[*writer].kind {
            _ if is_own && *writer == function => Exposure::None,
            FunctionKind::Module if *writer != function => Exposure::Waits,
            _ => Exposure::Calls,
        };
        writers.iter().map(exposure).max().unwrap_or_default()
    }

    /// Whether nothing assigns `place` once it has a value.
    pub fn is_constant(&self, place: &Place) -> bool {
        let is_written = |step: &Step| match step {
            Step::Name(name) => {
                self.writes_any || self.properties.contains_key(name) || self.model.program.is_given_as_is(name)
            }
            Step::At(..) | Step::Key(_) => true,
        };
        let is_steady = |root: SymbolId| {
            !self.names.contains_key(&root)
                && !self.model.program.is_given_as_is(&self.model.program.symbols[root].name)
        };
        place.root.is_none_or(is_steady) && !place.steps.iter().any(is_written)
    }

    /// Whether a read of `place` runs code, which may give another value each time.
    pub fn is_computed(&self, place: &Place) -> bool {
        place.steps.iter().any(|step| match step {
            Step::Name(name) | Step::At(name, None) => self.getters.contains(name),
            Step::At(_, Some(_)) => false,
            Step::Key(_) => !self.getters.is_empty(),
        })
    }
}
