//! The calls of `format` and `formatTo` of `rt:text` whose template is known (025 FR-002). The code writes the parts of
//! the template one after another, so the program does not read it.

use rt_std_text::format::{Argument, Part, Placeholder, Spec, parts};
use rtc_analysis::templates;
use rtc_ir::{Op, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;
use rtc_types::ir::SymbolId;

use crate::alloc::REGION_HEAP;
use crate::calls::Arguments;
use crate::context::{FunctionCx, Lower};
use crate::text::is_plain;

/// The functions of the module of `format` that write a part of a template.
const FITTED: &str = "fitted";
const FIELD_OF: &str = "fieldOf";
const APPEND_TO: &str = "appendTo";

impl FunctionCx<'_, '_> {
    /// The call of `symbol` when it is one of these; none for any other call, which runs the function.
    pub fn call_of_format(&mut self, symbol: SymbolId, arguments: &Arguments<'_>) -> Lower<Option<Value>> {
        let info = &self.cx.program().symbols[symbol];
        let library = info.file;
        let Some(place) = templates::place(self.cx.program(), library, &info.name) else { return Ok(None) };
        let args = arguments.args;
        if arguments.by_native || arguments.texts.is_some() || args.iter().any(|arg| arg.spread.is_some()) {
            return Ok(None);
        }
        let Some((template, given)) = args.get(place).map(|template| (&*template.expr, &args[place + 1..])) else {
            return Ok(None);
        };
        let known = templates::known_text(self.cx.program(), self.cx.file, template);
        let Some(parts) = known.and_then(|known| parts(&known).ok()).filter(|parts| fit(parts, given.len())) else {
            return Ok(None);
        };
        let out = args[..place].first().map(|out| self.expr(&out.expr)).transpose()?;
        if !matches!(template, Expr::Lit(_) | Expr::Tpl(_)) {
            self.expr(template)?;
        }
        let given = given.iter().map(|arg| Ok((self.expr(&arg.expr)?, self.checked(&arg.expr)?)));
        let given = given.collect::<Lower<Vec<_>>>()?;
        // The builder keeps the texts of `formatTo`, and where it lives is not known here.
        let region = if out.is_some() { REGION_HEAP } else { self.string_region(arguments.span)? };
        let call = Call { library, given, region, span: arguments.span };
        if let Some(out) = out {
            for part in &parts {
                let text = self.template_part(&call, part)?;
                self.call_library(&call, APPEND_TO, vec![out, text])?;
            }
            return Ok(Some(self.undefined()));
        }
        self.joined_parts(&call, &parts).map(Some)
    }

    /// The text of all the parts.
    fn joined_parts(&mut self, call: &Call, parts: &[Part]) -> Lower<Value> {
        let texts = parts.iter().map(|part| self.template_part(call, part)).collect::<Lower<Vec<_>>>()?;
        Ok(self.joined_texts(texts, call.region))
    }

    fn template_part(&mut self, call: &Call, part: &Part) -> Lower<Value> {
        let Placeholder { argument, spec } = match part {
            Part::Text(text) => return Ok(self.string(text)),
            Part::Value(placeholder) => placeholder,
        };
        let (value, types) = match (argument, call.given.last()) {
            (Argument::At(place), _) => (call.given[*place].0, vec![call.given[*place].1]),
            (Argument::Field(name), Some((last, _))) => {
                let name = self.string(name);
                (self.call_library(call, FIELD_OF, vec![*last, name])?, Vec::new())
            }
            (Argument::Field(_), None) => return self.fail(call.span, "a field of no argument"),
        };
        if *spec == Spec::default() && is_plain(&self.ty(value)) {
            return self.text_of(value, &types, call.region, call.span);
        }
        let text = |c: Option<char>| c.map(String::from).unwrap_or_default();
        let (fill, align, kind) = (text(Some(spec.fill)), text(spec.align), text(spec.kind));
        let flags = [spec.plus, spec.prefix, spec.zeros].map(|flag| self.boolean(flag));
        let args = [value, self.string(&fill), self.string(&align)].into_iter().chain(flags);
        let args =
            args.chain([self.number(spec.width), self.number(spec.precision.unwrap_or(-1.0)), self.string(&kind)]);
        self.call_library(call, FITTED, args.collect())
    }

    /// Calls the function `name` of the module of `format`.
    fn call_library(&mut self, call: &Call, name: &str, args: Vec<Value>) -> Lower<Value> {
        self.call_module(call.library, name, args, call.span)
    }

    /// Calls the function `name` of `file`, a module of the library.
    pub fn call_module(&mut self, file: usize, name: &str, args: Vec<Value>, span: Span) -> Lower<Value> {
        let program = self.cx.program();
        let is_it = |symbol: &SymbolId| {
            let info = &program.symbols[*symbol];
            info.file == file && info.name == name
        };
        let Some(symbol) = self.cx.shared.functions.keys().copied().find(is_it) else {
            return self.fail(span, format!("the library without its function `{name}`"));
        };
        let (function, ty) = self.function_named(symbol, (&[], None), span)?;
        let signature = self.cx.signature_of(ty, span)?;
        let args = args.into_iter().zip(&signature.params);
        let args = args.map(|(value, ty)| self.convert(value, ty, span)).collect::<Lower<_>>()?;
        Ok(self.call_op(Op::Call { function, args }, signature.ret))
    }
}

/// A call of `format` or `formatTo`.
struct Call {
    /// The file of the function.
    library: usize,
    /// The values after the template, with their types.
    given: Vec<(Value, TypeId)>,
    /// Where the texts it makes go.
    region: i64,
    span: Span,
}

/// Whether each placeholder has its argument among `given` ones. The function throws the error of one that has none.
fn fit(parts: &[Part], given: usize) -> bool {
    parts.iter().all(|part| match part {
        Part::Text(_) => true,
        Part::Value(Placeholder { argument: Argument::At(place), .. }) => *place < given,
        Part::Value(Placeholder { argument: Argument::Field(_), .. }) => given > 0,
    })
}
