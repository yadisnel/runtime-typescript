//! The text of `rt build --explain`: the decision taken for each allocation and each call of a line, or
//! of a whole file, with its reason.

use rtc_diag::source_map::LineIndex;

use crate::Analysis;
use crate::devirt::{Target, Why as CallWhy};
use crate::escape::graph::Reason;
use crate::escape::ops::AllocationKind;
use crate::escape::{Region, Versions};
use crate::inline::Why as InlineWhy;
use crate::int_infer::Proof;
use crate::model::{FunctionId, FunctionKind, Model, Node};

/// The decisions at `line` of the file `file`, or at every line of it without one: a line of text for each, in the
/// order of the source. `text` is the source of the file and `name` the path to print.
#[must_use]
pub fn explain(analysis: &Analysis<'_>, file: usize, name: &str, text: &str, line: Option<u32>) -> String {
    let index = LineIndex::new(text);
    let mut out: Vec<(u32, u32, String)> = Vec::new();
    let mut add = |node: Node, said: String| {
        let program = analysis.model.program;
        let at = index.position(program.written_at(node.file, node.lo.saturating_sub(1)));
        let is_asked = node.file == file && line.is_none_or(|line| line == at.line);
        // What the compiler does for a decorator is not in the source.
        if is_asked && program.is_written(node.file, node.hi) {
            out.push((at.line, at.column, said));
        }
    };
    for (node, what, place) in allocations(analysis) {
        add(node, format!("{what} {place}"));
    }
    for (node, decision) in &analysis.targets.calls {
        let inlined = analysis.inlining.get(node).map(|d| inlining(d.inline, d.why)).unwrap_or_default();
        add(*node, format!("call {}{inlined}", target(&analysis.model, &decision.target, decision.why)));
    }
    for (node, decision) in &analysis.inlining {
        if !analysis.targets.calls.contains_key(node) {
            add(*node, format!("closure{}", inlining(decision.inline, decision.why)));
        }
    }
    out.sort();
    let lines: Vec<String> =
        out.iter().map(|(line, column, said)| format!("{name}:{line}:{column}: {said}\n")).collect();
    lines.concat()
}

/// Each allocation of the program: what it makes, and where it lives and why.
pub fn allocations(analysis: &Analysis<'_>) -> impl Iterator<Item = (Node, &'static str, String)> {
    analysis.escape.allocations.iter().map(|((node, kind), allocation)| {
        let versions = analysis.escape.functions.get(&allocation.function).map(|r| r.versions);
        (*node, what(*kind), place(allocation.region, allocation.reason, versions))
    })
}

/// How a `number` variable is held that takes only integers, and what proves it.
#[must_use]
pub const fn integer(proof: Proof) -> &'static str {
    match proof {
        Proof::Literal => "held as `i64`: every value it takes is an integer written in the program",
        Proof::Induction => "held as `i64`: it counts in a loop that has a bound",
        Proof::Range => "held as `i64`: it is made of integers, and a `number` holds the largest one exactly",
    }
}

fn what(kind: AllocationKind) -> &'static str {
    match kind {
        AllocationKind::Object => "object",
        AllocationKind::Array => "array",
        AllocationKind::Instance => "instance",
        AllocationKind::Closure => "closure",
        AllocationKind::Cell => "cell of a captured variable",
        AllocationKind::State => "state of a function that suspends",
        AllocationKind::Promise => "promise of an `async` function",
        AllocationKind::String => "string",
        AllocationKind::Native => "library object",
        AllocationKind::Element => "element",
    }
}

fn place(region: Region, reason: Reason, versions: Option<Versions>) -> String {
    let place = match (region, versions) {
        (Region::Stack, _) => "on the stack",
        (Region::Arena, _) => "in the arena",
        (Region::Heap, _) => "on the heap",
        (Region::Both, Some(Versions::Two)) => {
            "in the arena inside a request and on the heap outside, in two versions of its function"
        }
        (Region::Both, _) => "in the arena inside a request and on the heap outside, by a branch",
    };
    let why = match reason {
        Reason::Local => "nothing outside its function holds it",
        Reason::Stored => "an object of its function holds it",
        Reason::Caller => "the caller of its function may hold it",
        Reason::Size => "its size or its number is known only when it runs",
        Reason::ModuleBinding => "a module binding holds it",
        Reason::Native => "native code may keep it",
        Reason::UnknownCall => "a function that is not known gets it",
        Reason::UnknownCaller => "code that is not known may call its function",
        Reason::FloatingPromise => "nothing waits for the promise that holds it",
        Reason::OutsideRequest => "its function runs outside requests only",
    };
    format!("{place}: {why}")
}

/// A function as a message names it: `area` of `Circle` is `Circle.area`.
fn name(model: &Model<'_>, id: FunctionId) -> String {
    let info = &model.functions[id];
    let class = info.class.map(|c| model.program.classes[c].name.as_str());
    let own = model.program.written_name(info.node.file, &info.name);
    match (info.kind, class) {
        (FunctionKind::Constructor, class) => format!("the constructor of {}", class.unwrap_or_default()),
        (_, Some(class)) => format!("{class}.{own}"),
        (_, None) if own.is_empty() => "a function without a name".to_owned(),
        (_, None) => own.to_owned(),
    }
}

fn target(model: &Model<'_>, target: &Target, why: CallWhy) -> String {
    let names = |ids: &[FunctionId]| ids.iter().map(|id| name(model, *id)).collect::<Vec<_>>().join(", ");
    let called = match target {
        Target::Direct(id) => format!("direct to {}", name(model, *id)),
        Target::Virtual { slot, methods } => format!("virtual through slot {slot} to {}", names(methods)),
        Target::ByClass(_) => format!("by the class of the object to {}", names(&target.functions())),
        Target::Mixed(methods) if methods.is_empty() => "to a function value or to the library".to_owned(),
        Target::Mixed(methods) => format!("by the class of the object to {}, or to what it holds", names(methods)),
        Target::Value => "to a function value".to_owned(),
        Target::Native => "to the library".to_owned(),
    };
    let why = match why {
        CallWhy::Named => "it is called by name",
        CallWhy::Fixed => "a static member, a constructor and super have one target",
        CallWhy::KnownClass => "the object is made by a new of its class",
        CallWhy::OneImplementation => "the program has one implementation for the type",
        CallWhy::Overridden => "the classes of the type implement it differently",
        CallWhy::Held => "an object or a variable holds the function",
        CallWhy::Library => "the program does not declare it",
        CallWhy::Keyed => "the key of the call tells which member",
        CallWhy::MaybeLibrary => "the object may be one of the library",
    };
    format!("{called}: {why}")
}

fn inlining(inline: bool, why: InlineWhy) -> String {
    let why = match why {
        InlineWhy::Small => "the function is small",
        InlineWhy::CalledOnce => "nothing else calls it",
        InlineWhy::ClosureArgument => "a function of the library calls it for each element",
        InlineWhy::Recursive => "it calls itself",
        InlineWhy::Suspends => "it suspends",
        InlineWhy::Large => "it is large and other calls use it",
        InlineWhy::Growth => "its caller has grown to its limit",
        InlineWhy::MakesError => "it makes an error",
    };
    format!("; {}inlined: {why}", if inline { "" } else { "not " })
}
