//! What a rule asks about a module.

use std::collections::HashMap;

use rtc_diag::{Code, Diagnostic, Edit, Span};
use rtc_swc::ast::{ArrowFunctionBody, BinaryOp, Callee, Expr, Lit, Prop, PropName, PropOrSpread, Stmt};
use rtc_swc::common::{Span as Place, Spanned};
use rtc_syntax::parse::{Comment, FileKind, parse_file};
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::Program;

use crate::SourceFile;
use crate::names::{Kind, Names, member_name, str_text};
use crate::nodes::Nodes;

/// How many constants a value may go through: a cycle of them ends there.
const MAX_CONSTANTS: usize = 16;

/// A module with what the rules read.
pub struct Module<'a> {
    pub program: &'a Program,
    pub file: &'a SourceFile<'a>,
    pub ast: &'a rtc_swc::ast::Module,
    pub names: Names<'a>,
    pub nodes: Nodes<'a>,
    pub comments: Vec<Comment>,
    /// The texts of the files of the project, by their index in the program.
    pub texts: &'a HashMap<usize, &'a str>,
}

/// The place of an offset of the parser, which counts from 1.
#[must_use]
pub const fn offset(at: rtc_swc::common::BytePos) -> u32 {
    at.0 - 1
}

/// An expression without the brackets and the assertions around it.
#[must_use]
pub fn bare(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(e) => bare(&e.expr),
        Expr::TsAs(e) => bare(&e.expr),
        Expr::TsSatisfies(e) => bare(&e.expr),
        Expr::TsConstAssertion(e) => bare(&e.expr),
        Expr::TsNonNull(e) => bare(&e.expr),
        Expr::TsTypeAssertion(e) => bare(&e.expr),
        other => other,
    }
}

/// Whether a function gives bytes made only of its arguments: `Uint8Array.of`, `Bytes.from`.
fn copies(callee: &Expr) -> bool {
    let Expr::Member(member) = bare(callee) else { return false };
    let bytes = matches!(bare(&member.obj), Expr::Ident(ident) if matches!(&*ident.sym, "Uint8Array" | "Bytes"));
    bytes && member_name(&member.prop).is_some_and(|name| matches!(name, "from" | "of" | "view" | "concat"))
}

/// The place of the word a node starts with.
#[must_use]
pub fn first_word(node: Place, word: &str) -> Place {
    let length = u32::try_from(word.len()).unwrap_or(0);
    Place { lo: node.lo, hi: rtc_swc::common::BytePos(node.lo.0 + length) }
}

/// The name of a field, when it is written.
#[must_use]
pub fn key(key: &PropName) -> Option<&str> {
    match key {
        PropName::Ident(name) => Some(&name.sym),
        PropName::Str(str) => Some(str_text(str)),
        _ => None,
    }
}

/// Whether a function is written with an empty body.
#[must_use]
pub fn does_nothing(function: &Expr) -> bool {
    let nothing = |stmts: &[Stmt]| stmts.iter().all(|stmt| matches!(stmt, Stmt::Empty(_)));
    match bare(function) {
        Expr::Arrow(arrow) => {
            matches!(arrow.body.as_ref(), ArrowFunctionBody::FunctionBody(body) if nothing(&body.stmts))
        }
        Expr::Fn(function) => function.function.body.as_ref().is_some_and(|body| nothing(&body.stmts)),
        _ => false,
    }
}

impl<'a> Module<'a> {
    /// The module of a file; none when the file has a syntax error.
    #[must_use]
    pub fn of(program: &'a Program, file: &'a SourceFile<'a>, texts: &'a HashMap<usize, &'a str>) -> Option<Self> {
        let ast = &program.module(file.file)?.ast;
        let tsx = std::path::Path::new(file.path).extension().is_some_and(|extension| extension == "tsx");
        let kind = match file.path {
            path if path.ends_with(".d.ts") => FileKind::Dts,
            _ if tsx => FileKind::Tsx,
            _ => FileKind::Ts,
        };
        let comments = parse_file(file.text.as_bytes(), kind).comments;
        Some(Self { program, file, ast, names: Names::of(ast), nodes: Nodes::of(ast), comments, texts })
    }

    /// The bytes `start` to `end` of the file, for a diagnostic.
    #[must_use]
    pub const fn span(&self, start: u32, end: u32) -> Span {
        Span { file: self.file.source, start, end }
    }

    /// Where a node is, for a diagnostic.
    #[must_use]
    pub const fn place(&self, place: Place) -> Span {
        self.span(offset(place.lo), offset(place.hi))
    }

    /// The text of a node.
    #[must_use]
    pub fn slice(&self, start: u32, end: u32) -> &'a str {
        self.file.text.get(start as usize..end as usize).unwrap_or_default()
    }

    /// A finding at a node.
    #[must_use]
    pub fn finding(&self, code: Code, message: impl Into<String>, place: Place, label: &str) -> Diagnostic {
        code.diagnostic(message).at(self.place(place), label)
    }

    /// A change of the file.
    #[must_use]
    pub fn edit(&self, start: u32, end: u32, text: impl Into<String>) -> Edit {
        Edit { span: self.span(start, end), text: text.into() }
    }

    /// The type of an expression, without the brackets around it.
    #[must_use]
    pub fn type_of(&self, expr: &Expr) -> Option<TypeId> {
        let inner = if let Expr::Paren(paren) = expr { return self.type_of(&paren.expr) } else { expr };
        self.program.type_of(self.file.file, inner)
    }

    /// The type of an expression as a person writes it; empty when it has none.
    #[must_use]
    pub fn type_name(&self, expr: &Expr) -> String {
        self.type_of(expr).map(|ty| self.program.types.display(ty)).unwrap_or_default()
    }

    /// Whether the value of an expression may be a promise, or another object that `await` waits for.
    #[must_use]
    pub fn is_promise(&self, expr: &Expr) -> bool {
        let types = &self.program.types;
        self.type_of(expr).is_some_and(|ty| types.members(ty).into_iter().any(|member| self.has_then(member)))
    }

    fn has_then(&self, ty: TypeId) -> bool {
        let types = &self.program.types;
        let object = match types.get(ty) {
            Type::Instance { generic, .. } => {
                let name = types.display(ty);
                if name.starts_with("Promise<") || name.starts_with("PromiseLike<") {
                    return true;
                }
                types.generic_body(*generic)
            }
            _ => ty,
        };
        matches!(types.get(object), Type::Object { properties, .. } if properties.iter().any(|p| p.name == "then"))
    }

    /// The module a name comes from and what it is there.
    #[must_use]
    pub fn imported_name(&self, ident: &rtc_swc::ast::Ident) -> Option<(&'a str, &'a str)> {
        match self.names.binding(ident)?.kind {
            Kind::Import { module, name } => Some((module, name.unwrap_or_default())),
            _ => None,
        }
    }

    /// The module an expression comes from and its name there, with its members: `rt:crypto` and `aead.encrypt`.
    #[must_use]
    pub fn imported(&self, expr: &Expr) -> Option<(&'a str, String)> {
        match bare(expr) {
            Expr::Ident(ident) => self.imported_name(ident).map(|(module, name)| (module, name.to_owned())),
            Expr::Member(member) => {
                let (module, object) = self.imported(&member.obj)?;
                let name = member_name(&member.prop)?;
                let whole = if object.is_empty() { name.to_owned() } else { format!("{object}.{name}") };
                Some((module, whole))
            }
            _ => None,
        }
    }

    /// Whether an expression is the name `name` of the module `module`.
    #[must_use]
    pub fn is_from(&self, expr: &Expr, module: &str, name: &str) -> bool {
        self.imported(expr).is_some_and(|(from, whole)| from == module && whole == name)
    }

    /// The value an object gives a field, when the module writes the object.
    #[must_use]
    pub fn field<'e>(&self, object: &'e Expr, name: &str) -> Option<&'e Expr>
    where
        'a: 'e,
    {
        let Expr::Object(object) = self.held(object) else { return None };
        object.props.iter().rev().find_map(|prop| match prop {
            PropOrSpread::Prop(prop) => match prop.as_ref() {
                Prop::KeyValue(pair) if key(&pair.key) == Some(name) => Some(pair.value.as_ref()),
                Prop::Shorthand(own) if &*own.sym == name => match self.names.binding(own)?.kind {
                    Kind::Variable(init) => init,
                    _ => None,
                },
                _ => None,
            },
            PropOrSpread::Spread(_) => None,
        })
    }

    /// What a `const` holds, or the expression itself.
    #[must_use]
    pub fn held<'e>(&self, expr: &'e Expr) -> &'e Expr
    where
        'a: 'e,
    {
        let mut current = bare(expr);
        for _ in 0..MAX_CONSTANTS {
            let Expr::Ident(ident) = current else { break };
            let Some(Kind::Variable(Some(init))) = self.names.binding(ident).map(|binding| binding.kind) else { break };
            current = bare(init);
        }
        current
    }

    /// Whether the value is the same each time the program runs, as far as the module says.
    #[must_use]
    pub fn is_constant(&self, expr: &Expr) -> bool {
        match self.held(expr) {
            Expr::Lit(literal) => !matches!(literal, Lit::Regex(_)),
            Expr::Tpl(template) => template.exprs.iter().all(|e| self.is_constant(e)),
            Expr::Unary(unary) => self.is_constant(&unary.arg),
            Expr::Bin(binary) => self.is_constant(&binary.left) && self.is_constant(&binary.right),
            Expr::Cond(cond) => self.is_constant(&cond.cons) && self.is_constant(&cond.alt),
            Expr::Array(array) => {
                array.elems.iter().flatten().all(|elem| elem.spread.is_none() && self.is_constant(&elem.expr))
            }
            Expr::New(new) => {
                let args = new.args.iter().flatten();
                self.is_global(&new.callee, "Uint8Array") && args.into_iter().all(|arg| self.is_constant(&arg.expr))
            }
            Expr::Call(call) => {
                let Callee::Expr(callee) = &call.callee else { return false };
                self.is_global(callee, "comptime")
                    || (copies(callee) && call.args.iter().all(|arg| self.is_constant(&arg.expr)))
            }
            _ => false,
        }
    }

    /// The text of an expression without the parts that change while the program runs, and whether it has none.
    #[must_use]
    pub fn fixed_text(&self, expr: &Expr) -> (String, bool) {
        match self.held(expr) {
            Expr::Lit(Lit::Str(text)) => (str_text(text).to_owned(), true),
            Expr::Lit(Lit::Num(number)) => (number.value.to_string(), true),
            Expr::Tpl(template) => {
                let (mut text, mut whole) = (String::new(), true);
                for (at, part) in template.quasis.iter().enumerate() {
                    text.push_str(part.cooked.as_ref().and_then(|cooked| cooked.as_str()).unwrap_or_default());
                    if let Some(value) = template.exprs.get(at) {
                        let (value, value_whole) = self.fixed_text(value);
                        text.push_str(&value);
                        whole &= value_whole;
                    }
                }
                (text, whole)
            }
            Expr::Bin(binary) if binary.op == BinaryOp::Add => {
                let (left, right) = (self.fixed_text(&binary.left), self.fixed_text(&binary.right));
                (left.0 + &right.0, left.1 && right.1)
            }
            _ => (String::new(), false),
        }
    }

    /// The text of an expression that is always the same.
    #[must_use]
    pub fn constant_text(&self, expr: &Expr) -> Option<String> {
        let (text, whole) = self.fixed_text(expr);
        whole.then_some(text)
    }

    /// Whether an expression is a name that no module declares.
    #[must_use]
    pub fn is_global(&self, expr: &Expr, name: &str) -> bool {
        matches!(bare(expr), Expr::Ident(ident) if &*ident.sym == name && self.names.binding(ident).is_none())
    }

    /// Whether the file only declares what is elsewhere.
    #[must_use]
    pub fn is_declaration(&self) -> bool {
        self.file.path.ends_with(".d.ts")
    }

    /// Whether the file is a test.
    #[must_use]
    pub fn is_test(&self) -> bool {
        let path = self.file.path;
        path.starts_with("tests/") || path.ends_with(".test.ts") || path.ends_with(".test.tsx")
    }

    /// Whether a comment is between two bytes of the file.
    #[must_use]
    pub fn has_comment(&self, start: u32, end: u32) -> bool {
        self.comments.iter().any(|comment| comment.start < end && comment.end > start)
    }
}

/// Where a node starts and ends.
#[must_use]
pub fn bounds(node: &impl Spanned) -> (u32, u32) {
    let span = node.span();
    (offset(span.lo), offset(span.hi))
}
