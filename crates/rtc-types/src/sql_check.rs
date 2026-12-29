//! The rules of `sql` (036 FR-002): the text of a query is what the program writes in a template literal, and each part
//! of the template is a parameter. `sql::concatenation` is any other use of a tag of `rt:sql`, and
//! `sql::quoted-parameter` a part between quotes, which the server would read as text.

use rtc_swc::ast::{CallExpr, Callee, Expr, MemberProp, Module, ObjectLit, Prop, PropOrSpread, TaggedTpl, Tpl};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, Type};

/// The module of the tags.
const MODULE: &str = "rt:sql/mod.ts";
/// How the names of the modules of the library start.
const LIBRARY: &str = "rt:";
/// What its tags return: a query and a piece of one.
const QUERY: &str = "SqlQuery";
const FRAGMENT: &str = "SqlFragment";
/// The members of every function, which call it without a template.
const OF_FUNCTIONS: [&str; 3] = ["apply", "bind", "call"];

impl Checker {
    /// Finds the module of the tags among those of the program.
    pub(crate) fn find_sql_module(&mut self) {
        self.declared.sql_module = self.modules.iter().position(|module| module.name == MODULE);
    }

    /// The module of the tags, when the module being checked is not one of the library and the program has it.
    fn sql_module(&self) -> Option<usize> {
        let module = self.declared.sql_module?;
        self.modules.get(self.file).filter(|checked| !checked.name.starts_with(LIBRARY)).map(|_| module)
    }

    /// Whether `signature` is the one of a tag of `rt:sql`: it takes the texts of a template and gives a query or a piece
    /// of one.
    fn is_sql_tag(&mut self, signature: &Signature) -> bool {
        let Some(module) = self.sql_module() else { return false };
        let texts = self.library_type(crate::tagged::TEMPLATE_TEXTS);
        if texts.is_none() || signature.params.first().map(|param| param.ty) != texts {
            return false;
        }
        let Some(made) = self.class_of(signature.ret) else { return false };
        [QUERY, FRAGMENT].into_iter().any(|name| {
            let value = self.exported(module, name, 0).and_then(|found| found.value);
            value.is_some_and(|value| *self.types.get(self.symbols[value].ty) == Type::Class(made))
        })
    }

    /// Reports the call of a tag of `rt:sql` without a template. The arguments get no other error.
    pub(crate) fn is_sql_concatenation(&mut self, signature: &Signature, callee: &Expr) -> bool {
        if !self.is_sql_tag(signature) {
            return false;
        }
        let message = "The text of a query is a template literal, and this is a call.".to_owned();
        self.report(codes::SQL_CONCATENATION, callee.span(), message);
        true
    }

    /// Checks the templates of the tags of `rt:sql` in `module`, whose expressions have their types, and the tags that are
    /// used as values.
    pub(crate) fn check_sql(&mut self, module: &Module) {
        if self.sql_module().is_none() {
            return;
        }
        let mut finder = Finder { checker: self, found: Vec::new() };
        walk_module(&mut finder, module);
        for (code, span, message) in finder.found {
            self.report(code, span, message.to_owned());
        }
    }
}

struct Finder<'c> {
    checker: &'c mut Checker,
    found: Vec<(&'static str, Span, &'static str)>,
}

impl Finder<'_> {
    fn is_tag(&mut self, expr: &Expr) -> bool {
        let Some(ty) = self.checker.ir.type_of(self.checker.file, expr) else { return false };
        let signature = self.checker.first_signature(ty);
        signature.is_some_and(|signature| self.checker.is_sql_tag(&signature))
    }

    /// Goes on into the object that has the tag, which is where it should be.
    fn owner(&mut self, tag: &Expr) {
        match tag {
            Expr::Paren(paren) => self.owner(&paren.expr),
            Expr::Member(member) => self.object(&member.obj),
            _ => {}
        }
    }

    /// The object of a member: a tag has members of its own.
    fn object(&mut self, object: &Expr) {
        if self.is_tag(object) { self.owner(object) } else { self.expr(object) }
    }

    fn template(&mut self, tagged: &TaggedTpl) {
        self.owner(&tagged.tag);
        let quoted = "The parameter is between quotes, so it would be a part of the text.";
        for part in quoted_parts(&tagged.tpl) {
            self.found.push((codes::SQL_QUOTED_PARAMETER, part, quoted));
        }
        tagged.tpl.exprs.iter().for_each(|part| self.expr(part));
    }

    /// The properties of an object that take the name and the value of a tag, which the walk does not visit.
    fn shorthands(&mut self, object: &ObjectLit) {
        for prop in &object.props {
            if let PropOrSpread::Prop(prop) = prop
                && let Prop::Shorthand(name) = &**prop
                && self.is_tag(&Expr::Ident(name.clone()))
            {
                self.value(name.span);
            }
        }
    }

    /// A tag that is used as a value.
    fn value(&mut self, at: Span) {
        let message = "A tag of `rt:sql` is only used with a template literal after it.";
        self.found.push((codes::SQL_CONCATENATION, at, message));
    }

    /// A call of a tag, which has its error.
    fn call(&mut self, call: &CallExpr, callee: &Expr) {
        self.owner(callee);
        call.args.iter().for_each(|argument| self.expr(&argument.expr));
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::TaggedTpl(tagged) if self.is_tag(&tagged.tag) => self.template(tagged),
            Expr::Call(call) if matches!(&call.callee, Callee::Expr(callee) if self.is_tag(callee)) => {
                if let Callee::Expr(callee) = &call.callee {
                    self.call(call, callee);
                }
            }
            Expr::Member(member) if self.is_tag(&member.obj) && !self.is_tag(expr) && !of_functions(&member.prop) => {
                self.object(&member.obj);
            }
            Expr::Paren(_) => walk_expr(self, expr),
            Expr::Object(object) => {
                self.shorthands(object);
                walk_expr(self, expr);
            }
            _ if self.is_tag(expr) => {
                self.value(expr.span());
            }
            _ => walk_expr(self, expr),
        }
    }
}

/// Whether `prop` is a member that all the functions have.
fn of_functions(prop: &MemberProp) -> bool {
    matches!(prop, MemberProp::Ident(name) if OF_FUNCTIONS.contains(&&*name.sym))
}

/// The parts of a template between two quotes of its text.
fn quoted_parts(template: &Tpl) -> Vec<Span> {
    let mut place = Place::Text;
    let mut out = Vec::new();
    for (text, part) in template.quasis.iter().zip(&template.exprs) {
        let cooked =
            text.cooked.as_ref().map_or_else(|| text.raw.to_string(), |text| text.to_string_lossy().into_owned());
        place = place.after(&cooked);
        if matches!(place, Place::Quoted { .. } | Place::Dollars(_)) {
            out.push(part.span());
        }
    }
    out
}

/// Where a place of the text of a query is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    /// Where a parameter may be.
    Text,
    /// After an opening quote: `'`, `"` or the one of `MySQL`. After an `E` the text has escapes with `\`.
    Quoted { quote: char, escapes: bool },
    /// After the opening mark of a text of `PostgreSQL`, `$$` or `$name$`.
    Dollars(String),
    /// After `--`, up to the end of the line.
    Line,
    /// Inside this many `/*`.
    Comment(usize),
}

impl Place {
    /// The place after `text`, which starts here.
    fn after(mut self, text: &str) -> Self {
        let mut rest = text;
        let mut before = None;
        while let Some(first) = rest.chars().next() {
            let (next, taken) = self.step(rest, first, before);
            let taken = taken.min(rest.len());
            before = rest[..taken].chars().next_back();
            rest = &rest[taken..];
            self = next;
        }
        self
    }

    /// The place after the first piece of `rest`, which starts with `first` and follows `before`, and its length.
    fn step(self, rest: &str, first: char, before: Option<char>) -> (Self, usize) {
        let one = first.len_utf8();
        match self {
            Self::Text => Self::opened(rest, first, before),
            Self::Quoted { escapes: true, .. } if first == '\\' => {
                (self, one + rest[one..].chars().next().map_or(0, char::len_utf8))
            }
            // Two quotes are a quote of the text: the second one opens it again.
            Self::Quoted { quote, .. } if first == quote => {
                if rest[one..].starts_with(quote) {
                    (self, 2 * one)
                } else {
                    (Self::Text, one)
                }
            }
            Self::Dollars(ref mark) if rest.starts_with(mark.as_str()) => {
                let length = mark.len();
                (Self::Text, length)
            }
            Self::Line if first == '\n' => (Self::Text, one),
            Self::Comment(depth) if rest.starts_with("/*") => (Self::Comment(depth + 1), 2),
            Self::Comment(depth) if rest.starts_with("*/") => {
                (if depth > 1 { Self::Comment(depth - 1) } else { Self::Text }, 2)
            }
            inside => (inside, one),
        }
    }

    /// What starts at `rest`, outside quotes and comments.
    fn opened(rest: &str, first: char, before: Option<char>) -> (Self, usize) {
        let in_name = before.is_some_and(is_of_name);
        match first {
            '\'' | '"' | '`' => (Self::Quoted { quote: first, escapes: false }, 1),
            'e' | 'E' if !in_name && rest[1..].starts_with('\'') => (Self::Quoted { quote: '\'', escapes: true }, 2),
            '-' if rest.starts_with("--") => (Self::Line, 2),
            '/' if rest.starts_with("/*") => (Self::Comment(1), 2),
            '$' if !in_name => match dollar_mark(rest) {
                Some(mark) => (Self::Dollars(mark.to_owned()), mark.len()),
                None => (Self::Text, 1),
            },
            _ => (Self::Text, first.len_utf8()),
        }
    }
}

fn is_of_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The `$$` or `$name$` that `text` starts with.
fn dollar_mark(text: &str) -> Option<&str> {
    let name = text[1..].split('$').next()?;
    let is_name =
        !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    (is_name && text[1 + name.len()..].starts_with('$')).then(|| &text[..name.len() + 2])
}

#[cfg(test)]
mod tests {
    use super::Place;

    fn is_quoted(text: &str) -> bool {
        matches!(Place::Text.after(text), Place::Quoted { .. } | Place::Dollars(_))
    }

    #[test]
    fn a_text_left_open_is_quoted() {
        for text in [
            "name = '",
            "name = 'it''s ",
            "\"",
            "`",
            "e'it\\'s ",
            "E'\\\\' || '",
            "$$ ",
            "$tag$ $$ ",
            "'a' 'b",
            "'-- ",
            "'/* ",
            "-- it's\n'",
            "/* ' /* ' */ */ '",
            "x$1 '",
            "'ñ",
        ] {
            assert!(is_quoted(text), "{text}");
        }
    }

    #[test]
    fn a_text_that_is_closed_is_not() {
        for text in [
            "",
            "id = ",
            "'a' = ",
            "'it''s' = ",
            "'a\\' = ",
            "e'it\\'s' = ",
            "name'a' = ",
            "$$ ' $$ = ",
            "$a$ $$ $a$ = ",
            "$1 = ",
            "a$b$ = ",
            "-- it's ",
            "-- it's\n",
            "/* it's */ ",
            "/* /* */ it's ",
            "'--' = ",
            "a - b / c",
            "$",
        ] {
            assert!(!is_quoted(text), "{text}");
        }
    }
}
