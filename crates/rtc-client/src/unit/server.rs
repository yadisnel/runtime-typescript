//! The files that run only on the server, `*.server.ts`: the browser gets the calls of their server functions and nothing
//! else of them. No other part of the crate reads one.

use std::collections::HashMap;

use rtc_swc::ast::Ident;
use rtc_swc::common::{DUMMY_SP, Span, SyntaxContext};
use rtc_types::WireForm;
use rtc_types::ir::{Program, SymbolId};

use crate::emit::{self, Problem};
use crate::stubs::{SERVER_IN_CLIENT, Stub, is_server_only};
use crate::tree;
use crate::unit::{Item, Key, Loader, OTHER, Source, Unit};
use crate::wire::{self, Missing, Way};

/// The module of the browser with their calls.
const SERVER_FUNCTIONS: &str = "ui/client/fn.ts";

/// Whether `file` of `program` runs only on the server.
pub(super) fn is_of_server(program: &Program, file: usize) -> bool {
    program.module(file).is_some_and(|module| is_server_only(&module.name))
}

impl Loader<'_> {
    /// Whether `file` runs only on the server.
    pub fn is_of_server(&self, file: usize) -> bool {
        is_of_server(self.program, file)
    }

    /// The unit of a file that runs only on the server: its server functions, as the browser calls them.
    pub(super) fn of_server(&mut self, file: usize) -> Unit {
        let program = self.program;
        let mut unit = Unit::empty(Key::Program(file));
        for (name, symbol) in program.module(file).map_or(&[][..], |module| &module.export_symbols) {
            let symbol = program.target_of(*symbol);
            let of = &program.symbols[symbol];
            if of.namespace.is_some() || of.file != file {
                unit.exports.insert(name.clone(), self.source_of(symbol));
                continue;
            }
            if self.server_function(symbol).is_none() {
                continue;
            }
            if !unit.places.contains_key(&of.decl) {
                let number = self.numbering.next().binding();
                let local = Ident { span: of.decl, ..tree::ident(&of.name) };
                unit.items.extend(self.stub(file, &local, number, symbol, &mut unit.imports));
                unit.places.insert(of.decl, number);
            }
            unit.exports.insert(name.clone(), Source::Own(unit.places[&of.decl]));
        }
        self.imported.extend(unit.imports.keys());
        unit
    }

    /// The symbol that `local`, an import of `file`, names, when its module runs only on the server.
    pub(super) fn server_symbol(&self, file: usize, local: &Ident) -> Option<SymbolId> {
        let symbol = self.program.target_of(*self.symbols.get(&(file, local.span))?);
        let of = &self.program.symbols[symbol];
        (of.namespace.is_none() && self.is_of_server(of.file)).then_some(symbol)
    }

    /// The call that the server function `symbol` is in the browser; none for anything else of its module.
    pub(super) fn server_function(&self, symbol: SymbolId) -> Option<Stub> {
        let file = self.program.symbols[symbol].file;
        let exports = &self.program.module(file)?.export_symbols;
        let own = exports.iter().filter(|(_, export)| self.program.target_of(*export) == symbol);
        own.map(|(name, _)| name).find_map(|name| self.stubs.stub(file, name))
    }

    /// `const like = action("<url>", writer, reader)`, in place of the import of a server function.
    pub(super) fn stub(
        &mut self,
        file: usize,
        local: &Ident,
        number: u32,
        symbol: SymbolId,
        imports: &mut HashMap<u32, Source>,
    ) -> Option<Item> {
        let Some(stub) = self.server_function(symbol) else {
            self.refuse(file, (Some(&local.sym), self.program.symbols[symbol].file), local.span);
            return None;
        };
        let mut change = |form: &WireForm, way: Way| match wire::function(self.stubs.forms(), form, way) {
            Ok(code) => code.unwrap_or_else(tree::null),
            Err(Missing(name)) => {
                let message = format!("`{}` has a `{name}`, which the browser does not have", local.sym);
                self.problems.push(Problem { file, span: local.span, code: emit::NOT_IN_BROWSER, message });
                tree::null()
            }
        };
        let (writer, reader) = (change(&stub.input, Way::Write), change(&stub.output, Way::Read));
        let source = Source::Export(Key::Runtime(SERVER_FUNCTIONS.to_owned()), stub.function.to_owned());
        let function = self.numbering.next();
        imports.insert(function.binding(), source);
        let call = tree::call(tree::name(OTHER), vec![tree::text(&stub.url), writer, reader]);
        let ctxt = SyntaxContext::of_binding(number);
        Some(self.item((&local.sym, ctxt), call, (stub.function, function), imports))
    }

    fn exported(&self, file: usize, name: &str) -> Option<SymbolId> {
        let exports = &self.program.module(file)?.export_symbols;
        exports.iter().find(|(export, _)| export == name).map(|(_, symbol)| *symbol)
    }

    /// Reports the export `name` of `file`, a module of the server, that the browser would load by itself.
    pub fn refuse_wanted(&mut self, file: usize, name: &str) {
        let symbol = self.exported(file, name).map(|symbol| self.program.target_of(symbol));
        let place = symbol.map(|symbol| &self.program.symbols[symbol]).filter(|of| of.file == file).map(|of| of.decl);
        let message = format!("`{name}` goes to the browser, and {} runs only on the server.", self.name_of(file));
        self.refused(file, place.unwrap_or(DUMMY_SP), message);
    }

    /// Reports that `file` takes `name`, or what it does when there is none, of the module `of` of the server.
    pub fn refuse(&mut self, file: usize, (name, of): (Option<&str>, usize), span: Span) {
        let module = self.name_of(of);
        let what = name.map_or_else(|| module.to_owned(), |name| format!("`{name}` of {module}"));
        self.refused(file, span, format!("{what} runs only on the server, and an island imports it."));
    }

    fn name_of(&self, file: usize) -> &str {
        self.program.module(file).map_or("", |module| module.name.as_str())
    }

    fn refused(&mut self, file: usize, span: Span, message: String) {
        let problem = Problem { file, span, code: SERVER_IN_CLIENT, message };
        if !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }
}
