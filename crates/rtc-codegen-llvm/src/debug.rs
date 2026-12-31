//! From the places of the machine code to the tables: which function of the source each one is of, the
//! calls that brought its code, and an object for each module with its DWARF.

use std::collections::HashMap;

use rt_object::write::{Object, Symbol, SymbolId, SymbolSection};
use rt_object::{Architecture, BinaryFormat, Endianness, SymbolFlags, SymbolKind, SymbolScope};
use rtc_codegen_common::backend::{CodegenError, ObjectFile, Target};
use rtc_codegen_common::dwarf::{self, FunctionDebug};
use rtc_codegen_common::names::symbol;
use rtc_codegen_common::rt_lines::{FunctionLines, LineFragment, Row};
use rtc_codegen_common::type_tables::TypeFragment;
use rtc_ir::{Function, InlinedCall, Module, Span};

use crate::lines::Code;
use crate::module::Places;

/// A function: the number of its module and its own in it.
type Id = (usize, usize);

/// The modules with the numbers of their places.
pub(crate) struct Source<'m> {
    pub modules: &'m [&'m Module],
    pub places: &'m [Places],
}

impl Source<'_> {
    /// The function and the place with the number `place`.
    fn place(&self, place: u32) -> Option<(Id, Span)> {
        let module = self.places.partition_point(|places| places.first <= place).checked_sub(1)?;
        let found = self.places[module].all.get((place - self.places[module].first) as usize)?;
        Some(((module, found.function as usize), found.span))
    }

    fn function(&self, (module, function): Id) -> &Function {
        &self.modules[module].functions[function]
    }
}

/// The table of files of a module, which grows with those of the code that comes from others.
struct Files<'s, 'm> {
    source: &'s Source<'m>,
    all: Vec<String>,
}

impl Files<'_, '_> {
    /// `span`, of the module `module`, with the number of its file in this table and in the call `call`.
    fn span(&mut self, module: usize, span: Span, call: u32) -> Span {
        let name = self.source.modules[module].files.get(span.file as usize).cloned().unwrap_or_default();
        let found = self.all.iter().position(|file| *file == name).unwrap_or_else(|| {
            self.all.push(name);
            self.all.len() - 1
        });
        Span { file: u32::try_from(found).unwrap_or(u32::MAX), call, ..span }
    }
}

/// The calls whose code a function has, those that rt put in its IR and those that LLVM did.
#[derive(Default)]
struct Calls {
    all: Vec<InlinedCall>,
    known: HashMap<(String, Span), u32>,
}

impl Calls {
    /// The number of a call, from 1.
    fn number(&mut self, call: InlinedCall) -> u32 {
        let next = u32::try_from(self.all.len() + 1).unwrap_or(u32::MAX);
        let key = (call.function.clone(), call.at);
        let number = *self.known.entry(key).or_insert(next);
        if number == next {
            self.all.push(call);
        }
        number
    }

    /// The number here of the call `call` of the function `id`, whose own code is in the call `base`.
    fn of_ir(&mut self, files: &mut Files<'_, '_>, id: Id, call: u32, base: u32) -> u32 {
        let Some(at) = call.checked_sub(1) else { return base };
        let Some(inlined) = files.source.function(id).inlined.get(at as usize).cloned() else { return base };
        let around = self.of_ir(files, id, inlined.at.call, base);
        let (span, at) = (files.span(id.0, inlined.span, 0), files.span(id.0, inlined.at, around));
        self.number(InlinedCall { function: inlined.function, span, at })
    }
}

/// The function whose code starts `code`: the one of its first place that no call brought.
fn owner(source: &Source<'_>, code: &Code) -> Option<Id> {
    let first = code.rows.first()?;
    source.place(first.calls.first().copied().unwrap_or(first.place)).map(|(id, _)| id)
}

/// The tables of the function `id`, whose code is `code`.
fn woven(files: &mut Files<'_, '_>, id: Id, code: &Code) -> FunctionLines {
    let mut calls = Calls::default();
    let mut rows = Vec::new();
    for row in &code.rows {
        let Some((inner, span)) = files.source.place(row.place) else { continue };
        let around: Vec<(Id, Span)> = row.calls.iter().filter_map(|call| files.source.place(*call)).collect();
        // Each call is in the function that the one before it goes to.
        let functions: Vec<Id> = around.iter().map(|(id, _)| *id).chain([inner]).collect();
        if functions[0] != id {
            continue;
        }
        let mut base = 0;
        for ((of, at), to) in around.iter().zip(&functions[1..]) {
            let call = calls.of_ir(files, *of, at.call, base);
            let called = files.source.function(*to);
            let (name, declared) = (called.name.clone(), called.span);
            let (span, at) = (files.span(to.0, declared, 0), files.span(of.0, *at, call));
            base = calls.number(InlinedCall { function: name, span, at });
        }
        let call = calls.of_ir(files, inner, span.call, base);
        let Span { file, line, column, call } = files.span(inner.0, span, call);
        rows.push(Row { offset: row.offset, file, line, column, call });
    }
    let name = files.source.function(id).name.clone();
    let copy = code.symbol.strip_prefix(&symbol(&name)).unwrap_or_default().to_owned();
    FunctionLines { copy, ..FunctionLines::new(name, code.size, calls.all, rows) }
}

/// The tables of each module, whose functions have the code `codes`, in the order of its functions.
pub(crate) fn fragments(source: &Source<'_>, codes: &[Code]) -> Vec<LineFragment> {
    let mut of_module: Vec<Vec<(Id, &Code)>> = vec![Vec::new(); source.modules.len()];
    for code in codes {
        if let Some(id) = owner(source, code) {
            of_module[id.0].push((id, code));
        }
    }
    let fragment = |(module, mut codes): (usize, Vec<(Id, &Code)>)| {
        codes.sort_by(|(a, x), (b, y)| (a, &x.symbol).cmp(&(b, &y.symbol)));
        let mut files = Files { source, all: source.modules[module].files.clone() };
        let functions = codes.into_iter().map(|(id, code)| woven(&mut files, id, code)).collect();
        LineFragment { files: files.all, functions }
    };
    of_module.into_iter().enumerate().map(fragment).collect()
}

/// The object with the DWARF of `module`, which names the functions of `lines` and those of its bindings that `has` says
/// the program kept.
pub(crate) fn object(
    module: &Module,
    lines: LineFragment,
    target: Target,
    has: impl Fn(&str) -> bool,
) -> Result<ObjectFile, CodegenError> {
    let failed = |message: String| CodegenError::new(&*module.name, message);
    let architecture = match target {
        Target::X64 => Architecture::X86_64,
        Target::Arm64 => Architecture::Aarch64,
    };
    let mut object = Object::new(BinaryFormat::Elf, architecture, Endianness::Little);
    let mut import = |name: String, kind| -> SymbolId {
        object.add_symbol(Symbol {
            name: name.into_bytes(),
            value: 0,
            size: 0,
            kind,
            scope: SymbolScope::Linkage,
            weak: false,
            section: SymbolSection::Undefined,
            flags: SymbolFlags::None,
        })
    };
    let by_name: HashMap<&str, &Function> = module.functions.iter().map(|f| (&*f.name, f)).collect();
    let mut functions = Vec::new();
    for lines in &lines.functions {
        let Some(function) = by_name.get(&*lines.symbol) else { continue };
        let symbol = import(lines.object_symbol(), SymbolKind::Text);
        // The values of a release build move from place to place, so its variables have none to show.
        functions.push(FunctionDebug { symbol, span: function.span, ret: &function.ret, lines, variables: Vec::new() });
    }
    let kept = (0..).zip(&module.globals).filter(|(_, global)| !global.external && has(&global.name));
    let globals: Vec<(u32, SymbolId)> =
        kept.map(|(id, global)| (id, import(global.name.clone(), SymbolKind::Tls))).collect();
    if !functions.is_empty() || !globals.is_empty() {
        // Nothing leads a debugger to an object of a release build of this back end: it has no variables.
        dwarf::add(&mut object, (module, &lines.files), &functions, &globals, &[])?;
    }
    drop(functions);
    let types = TypeFragment::of(module).map_err(failed)?;
    let bytes = object.write().map_err(|error| failed(error.to_string()))?;
    Ok(ObjectFile { name: module.name.clone(), bytes, lines, types })
}
