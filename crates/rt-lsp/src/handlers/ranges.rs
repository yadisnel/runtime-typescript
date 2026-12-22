//! `textDocument/foldingRange` and `textDocument/selectionRange`: the pieces of a module by its syntax.

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;
use rtc_swc::ast::{
    BlockStmt, Class, Constructor, Decl, Expr, Function, ImportDecl, JSXElement, Module, ModuleDecl, ModuleItem, Pat,
    Stmt, TsType, TsTypeElement,
};
use rtc_swc::common::Spanned;
use rtc_syntax::walk::{self, Visit};

use crate::handlers::UriOf;
use crate::language::Asked;
use crate::message::object;
use crate::names::Place;
use crate::overlay::{offset, range};
use crate::server::Refusal;

/// Every node of a module, and which of them fold.
#[derive(Default)]
struct Pieces {
    all: Vec<Place>,
    folds: Vec<Place>,
}

impl Pieces {
    fn of(module: &Module) -> Self {
        let mut pieces = Self::default();
        pieces.all.push(Place::of(0, module));
        walk::walk_module(&mut pieces, module);
        pieces
    }

    fn add(&mut self, node: &impl Spanned, folds: bool) {
        let place = Place::of(0, node);
        self.all.push(place);
        if folds {
            self.folds.push(place);
        }
    }

    fn block(&mut self, block: Option<&BlockStmt>) {
        if let Some(block) = block {
            self.add(block, true);
        }
    }
}

impl<'a> Visit<'a> for Pieces {
    fn item(&mut self, item: &'a ModuleItem) {
        self.add(item, false);
        walk::walk_item(self, item);
    }

    fn stmt(&mut self, stmt: &'a Stmt) {
        self.add(stmt, matches!(stmt, Stmt::Block(_) | Stmt::Switch(_)));
        if let Stmt::Try(tried) = stmt {
            self.block(Some(&tried.block));
            self.block(tried.handler.as_ref().map(|handler| &handler.body));
            self.block(tried.finalizer.as_ref());
        }
        walk::walk_stmt(self, stmt);
    }

    fn decl(&mut self, decl: &'a Decl) {
        self.add(decl, matches!(decl, Decl::TsInterface(_) | Decl::TsEnum(_)));
        walk::walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        self.add(expr, matches!(expr, Expr::Object(_) | Expr::Array(_)));
        if let Expr::Arrow(arrow) = expr
            && let rtc_swc::ast::ArrowFunctionBody::FunctionBody(body) = arrow.body.as_ref()
        {
            self.add(body, true);
        }
        walk::walk_expr(self, expr);
    }

    fn pat(&mut self, pat: &'a Pat) {
        self.add(pat, false);
        walk::walk_pat(self, pat);
    }

    fn function(&mut self, function: &'a Function) {
        if let Some(body) = &function.body {
            self.add(body, true);
        }
        walk::walk_function(self, function);
    }

    fn constructor(&mut self, constructor: &'a Constructor) {
        if let Some(body) = &constructor.body {
            self.add(body, true);
        }
        walk::walk_constructor(self, constructor);
    }

    fn class(&mut self, class: &'a Class) {
        self.add(class, true);
        class.body.iter().for_each(|member| self.add(member, false));
        walk::walk_class(self, class);
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        self.add(element, true);
        walk::walk_jsx(self, element);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        self.add(ty, matches!(ty, TsType::TsTypeLit(_)));
        walk::walk_type(self, ty);
    }

    fn type_element(&mut self, member: &'a TsTypeElement) {
        self.add(member, false);
        walk::walk_type_element(self, member);
    }
}

fn module(asked: Asked<'_>) -> Option<&Module> {
    let analysis = asked.project.analysis.as_ref()?;
    let file = analysis.typed.iter().position(|source| *source == asked.source)?;
    analysis.checked.program.module(file).map(|module| &module.ast)
}

/// A `FoldingRange`, from line 1 of the protocol 0; none in one line.
fn fold(first: u32, last: u32, kind: Option<&str>) -> Option<Value> {
    let lines = [("startLine", (first - 1).into()), ("endLine", (last - 1).into())];
    let kind = kind.map(|kind| ("kind", kind.into()));
    (first < last).then(|| object(lines.into_iter().chain(kind)))
}

/// The comments of a text with more than a line, by their bytes, outside of the nodes given.
fn comments(text: &str, items: &[Place]) -> Vec<(u32, u32)> {
    let ends = items.iter().map(|place| place.start as usize);
    let starts = std::iter::once(0).chain(items.iter().map(|place| place.end as usize));
    let mut out = Vec::new();
    for (start, end) in starts.zip(ends) {
        let mut at = start;
        while let Some(open) = text.get(at..end).and_then(|gap| gap.find("/*")) {
            let close = text[at + open..].find("*/").map_or(end, |close| at + open + close + 2);
            let bytes = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
            out.push((bytes(at + open), bytes(close)));
            at = close;
        }
    }
    out
}

/// `textDocument/foldingRange`: the bodies, the literals of several lines, the imports together and the comments.
///
/// # Errors
///
/// None; the type is that of the handlers.
pub fn folding(asked: Asked<'_>, _: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let Some(module) = module(asked) else { return Ok(Value::Null) };
    let text = &asked.project.sources[asked.source].text;
    let index = LineIndex::new(text);
    let line = |byte: u32| index.position(byte).line;
    let mut folds = Pieces::of(module).folds;
    folds.sort_unstable();
    folds.dedup_by_key(|place| line(place.start));
    // The line with the closing brace stays in view.
    let mut out: Vec<Value> =
        folds.iter().filter_map(|place| fold(line(place.start), line(place.end).saturating_sub(1), None)).collect();
    let import = |item: &ModuleItem| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(Place::of(0, import as &ImportDecl)),
        _ => None,
    };
    let imports: Vec<Place> = module.body.iter().map_while(import).collect();
    if let (Some(first), Some(last)) = (imports.first(), imports.last()) {
        out.extend(fold(line(first.start), line(last.end), Some("imports")));
    }
    let items: Vec<Place> = module.body.iter().map(|item| Place::of(0, item)).collect();
    let comments = comments(text, &items).into_iter();
    out.extend(comments.filter_map(|(start, end)| fold(line(start), line(end), Some("comment"))));
    Ok(Value::Array(out))
}

/// `textDocument/selectionRange`: for each position, the nodes that hold it, the smallest first, each inside the next.
///
/// # Errors
///
/// When the parameters have no positions.
pub fn selection(asked: Asked<'_>, params: &Value, _: UriOf<'_>) -> Result<Value, Refusal> {
    let positions = params.get("positions").and_then(Value::as_array).ok_or_else(Refusal::parameters)?;
    let Some(module) = module(asked) else { return Ok(Value::Null) };
    let index = LineIndex::new(&asked.project.sources[asked.source].text);
    let mut all = Pieces::of(module).all;
    all.sort_by_key(|place| std::cmp::Reverse(place.end - place.start));
    all.dedup();
    let one = |position: &Value| {
        let at = offset(&index, position).ok_or_else(Refusal::parameters)?;
        let here = object([("range", range(&index, (at, at)))]);
        let mut outer: Option<(Place, Value)> = None;
        for place in all.iter().filter(|place| place.holds(0, at)) {
            let inside = outer.as_ref().is_none_or(|(o, _)| o != place && o.start <= place.start && place.end <= o.end);
            if inside {
                let parent = outer.take().map(|(_, value)| ("parent", value));
                let own = [("range", range(&index, (place.start, place.end)))];
                outer = Some((*place, object(own.into_iter().chain(parent))));
            }
        }
        Ok(outer.map_or(here, |(_, value)| value))
    };
    positions.iter().map(one).collect::<Result<Vec<_>, _>>().map(Value::Array)
}
