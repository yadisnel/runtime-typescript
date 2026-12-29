//! Generators (009 FR-006): the functions of `std/lang/generator.ts` that make their objects join a program that has one,
//! and what a `yield*` or a `for await` goes over becomes a call of the one that takes the steps of its iterator.

use rtc_swc::ast::{CallExpr, Callee, ComputedPropName, Expr, ExprOrSpread, Ident, IdentName, MemberExpr, MemberProp};
use rtc_swc::common::{BytePos, Span, SyntaxContext};

use crate::intern::{Signature, Type, TypeId, well_known};
use crate::ir::{ModuleIr, Program, SymbolId};
use crate::lang::Calls;

/// The name of the module of the functions as the owner of its members. No value has it.
pub(crate) const GENERATOR: &str = "Generator";

/// The module of the functions.
const MODULE: &str = "rt:lang/generator.ts";

/// The functions of `std/lang/generator.ts` that the compiler calls in a generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generators {
    /// The one that gives the object, from the function that goes on with the body.
    pub made: SymbolId,
    /// The same for an `async` generator.
    pub made_async: SymbolId,
    /// The one that makes what a `yield` gives.
    pub yielded: SymbolId,
    /// The one that makes what the end gives.
    pub ended: SymbolId,
}

/// How the iterator of a `yield*` or a `for await` gives its steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Steps {
    /// At once.
    Plain,
    /// In promises.
    Async,
    /// At once, in code that waits for their values.
    Awaited,
    /// In promises or at once, which only the value says.
    Either,
}

/// What a `yield*` or a `for await` goes over.
#[derive(Clone, Debug)]
pub(crate) struct Delegation {
    /// Where the word `yield` or `for` is: nothing else is in it.
    pub at: BytePos,
    pub steps: Steps,
    /// The type of the iterator, or none for [`Steps::Either`].
    pub iterator: Option<TypeId>,
    /// The types of its values, of its result and of what its `next` takes.
    pub arguments: Vec<TypeId>,
}

/// Whether `text` may have a generator or a `for await`.
pub(crate) fn is_written(text: &str) -> bool {
    text.contains("yield") || text.contains("await") && text.contains("for") || has_star(text)
}

/// Whether `text` has a `function*`, which may have no `yield`.
fn has_star(text: &str) -> bool {
    text.match_indices("function").any(|(at, word)| text[at + word.len()..].trim_start().starts_with('*'))
}

/// Records the functions in `program` when it has a generator, and makes the modules with one import theirs.
pub(crate) fn join(program: &mut Program, modules: &mut [ModuleIr]) {
    let Some(module) = modules.iter().find(|module| module.name == MODULE) else { return };
    let named = |name: &str| {
        let found = module.export_symbols.iter().find(|(export, _)| export == name);
        found.map(|(_, symbol)| program.target_of(*symbol))
    };
    let functions = (named("generatorOf"), named("asyncGeneratorOf"), named("yielded"), named("ended"));
    let (Some(made), Some(made_async), Some(yielded), Some(ended)) = functions else { return };
    let file = module.file;
    let with_one: Vec<&mut ModuleIr> =
        modules.iter_mut().filter(|module| program.has_generators(module.file)).collect();
    if with_one.is_empty() {
        return;
    }
    program.generators = Some(Generators { made, made_async, yielded, ended });
    for module in with_one {
        if !module.imports.contains(&file) {
            module.imports.push(file);
            module.imports.sort_unstable();
        }
    }
}

impl Calls<'_> {
    /// Makes `source`, when a `yield*` or a `for await` goes over it, the function that gives each step of its iterator.
    pub(crate) fn delegate(&mut self, source: &mut Expr) {
        use rtc_swc::common::Spanned;
        let Some(delegation) = self.program.take_delegation(self.file, source.span()) else { return };
        let Delegation { at, steps, iterator, arguments } = delegation;
        // The types go by the place of each node, and no other one is in the word.
        let place = |from: u32, to: u32| Span { lo: BytePos(at.0 + from), hi: BytePos(at.0 + to) };
        let name = if steps == Steps::Async { "asyncIterator" } else { "iterator" };
        let gone_over = match iterator {
            Some(iterator) => self.iterator_of(source.clone(), name, iterator, &place),
            None => source.clone(),
        };
        let function = match steps {
            Steps::Plain => "delegated",
            Steps::Async => "delegatedAsync",
            Steps::Awaited => "delegatedSync",
            Steps::Either => "delegatedEither",
        };
        let members = self.members;
        let Some(found) = members.of_global.get(&(GENERATOR, function.to_owned())) else { return };
        let ty = found.ty;
        let args = vec![ExprOrSpread { spread: None, expr: Box::new(gone_over) }];
        let callee = Ident::from((function.into(), place(0, 1)));
        let span = place(1, 2);
        let callee = self.name_of(found, callee, (&args, arguments.clone()), (span, None));
        let callee = Callee::Expr(Box::new(Expr::Ident(callee)));
        *source = Expr::Call(CallExpr { span, ctxt: SyntaxContext::default(), callee, args, type_args: None });
        if let Some(signature) = self.signature(ty) {
            let map: Vec<(u32, TypeId)> = signature.type_params.iter().copied().zip(arguments).collect();
            let given = self.program.types.substitute(signature.ret, &map);
            self.program.set_type(self.file, source, given);
        }
    }

    /// `source[Symbol.name]()`, whose value is of type `iterator`.
    fn iterator_of(&mut self, source: Expr, name: &str, iterator: TypeId, place: &dyn Fn(u32, u32) -> Span) -> Expr {
        let symbol = Expr::Member(MemberExpr {
            span: place(2, 3),
            obj: Box::new(Expr::Ident(Ident::from(("Symbol".into(), place(0, 2))))),
            prop: MemberProp::Ident(IdentName { sym: name.into(), span: place(0, 3) }),
        });
        self.program.set_type(self.file, &symbol, well_known::SYMBOL);
        let key = ComputedPropName { span: place(1, 3), expr: Box::new(symbol) };
        let member =
            Expr::Member(MemberExpr { span: place(1, 3), obj: Box::new(source), prop: MemberProp::Computed(key) });
        let method = Signature::new(Vec::new(), iterator);
        let method = self.program.types.intern(Type::Object { properties: Vec::new(), calls: vec![method] });
        self.program.set_type(self.file, &member, method);
        let mut call = Expr::Call(CallExpr {
            span: place(2, 3),
            ctxt: SyntaxContext::default(),
            callee: Callee::Expr(Box::new(member)),
            args: Vec::new(),
            type_args: None,
        });
        self.program.set_type(self.file, &call, iterator);
        self.change(&mut call);
        call
    }
}
