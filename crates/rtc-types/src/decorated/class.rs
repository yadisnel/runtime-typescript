//! A decorated class, written without decorators.

use std::fmt::Write as _;

use rtc_swc::ast::{CallExpr, Class, ClassMember, Decorator, Expr, Key, PropName};
use rtc_swc::common::{Span, Spanned};

use super::Name;
use super::erased::Erased;
use super::factory::Factories;
use super::member::{Kind, Member, MemberKey};
use super::text::Edits;
use crate::binder::offset;
use crate::intern::{Signature, Type, well_known};
use crate::ir::Program;

/// Rewrites the classes of one module.
pub(super) struct Rewriter<'r, 'a> {
    pub program: &'r mut Program,
    pub file: usize,
    pub text: &'a str,
    pub edits: &'r mut Edits<'a>,
    pub factories: &'r Factories,
    /// The types of the class, for the functions that its decorators see.
    pub types: Erased,
}

/// The names of the private members that the rewritten class has for its member number `index`.
#[derive(Clone, Copy)]
pub(super) struct Names(pub u32);

impl Names {
    /// The code of a method, or the storage of an accessor.
    pub fn own(self) -> String {
        format!("#$o{}", self.0)
    }
    /// The function that stands for the method, the getter of an accessor or the getter.
    pub fn given(self) -> String {
        format!("#$v{}", self.0)
    }
    /// The function that stands for the setter of an accessor.
    pub fn setter(self) -> String {
        format!("#$w{}", self.0)
    }
    /// What changes the initial value.
    pub fn initializers(self) -> String {
        format!("#$i{}", self.0)
    }
    /// What runs after a field has its value.
    pub fn later(self) -> String {
        format!("#$e{}", self.0)
    }
}

/// What runs before the first field of an object, before those of the class, and at the end of the class.
pub(super) const OF_OBJECTS: &str = "#$m";
pub(super) const OF_CLASS: &str = "#$s";
const AT_END: &str = "#$c";

/// What goes at the beginning of the class: its private static fields, the evaluation of the decorators and their calls.
#[derive(Default)]
pub(super) struct Start {
    pub fields: String,
    pub evaluated: String,
    /// The calls for the methods and accessors, static or not, and for the fields, static or not.
    pub applied: [String; 4],
}

/// The members of the context of a decorator, each with its code.
pub(super) struct Context(Vec<(&'static str, String)>);

impl Context {
    /// The literal with the members among `names`, or with all of them when there are none.
    fn text(&self, names: &[String]) -> String {
        let is_seen = |(name, _): &&(&str, String)| names.is_empty() || names.iter().any(|one| one == name);
        let members: Vec<String> =
            self.0.iter().filter(is_seen).map(|(name, code)| format!("{name}: {code}")).collect();
        format!("{{ {} }}", members.join(", "))
    }
}

impl Rewriter<'_, '_> {
    /// Rewrites `class`, whose name is `name`.
    pub fn class(mut self, class: &Class, name: Name<'_>) {
        let shown = match name {
            Name::Own(ident) => ident.sym.to_string(),
            Name::Given(given) => given.to_owned(),
        };
        let called = if shown.is_empty() || shown == "default" { "$Class".to_owned() } else { shown.clone() };
        let (at, body) = self.open_brace(class);
        if matches!(name, Name::Given(_)) {
            self.edits.insert(at, &format!(" {called}"), at);
        }
        let mut start = Start::default();
        self.decorators_away(&class.decorators);
        let of_class = format!("typeof {called}");
        self.types = self.erased_types(class, &called);
        for (list, this) in [(OF_OBJECTS, &self.types.instance), (OF_CLASS, &of_class), (AT_END, &of_class)] {
            let _ = write!(start.fields, "static {list}: $Later<{this}> = []; ");
        }
        let context = whole_context(&shown, &called);
        if called != shown && !has_static_name(class) {
            let _ = write!(start.fields, "static readonly name: string = {}; ", quoted(&shown));
        }
        let decorators = self.evaluated(&class.decorators, "c", (&called, &context), &mut start.evaluated);
        self.members(class, &called, &mut start);
        let same = format!(
            "if ($given !== undefined && $given !== {called}) throw new TypeError(\"A class decorator returned another class\");"
        );
        let whole = self.calls(decorators, (&called, &context), &same).0;
        let Start { fields, evaluated, applied } = start;
        let applied = applied.concat();
        let text = format!(
            " {fields}static {{ {evaluated}{applied}{whole}}} static {{ $extra({called}, {called}.{OF_CLASS}); }}"
        );
        // The body may be empty, or its first member be right after the brace.
        self.edits.insert_first(body, &text, at);
    }

    /// The members of `class`, and what goes after them.
    fn members(&mut self, class: &Class, called: &str, start: &mut Start) {
        let mut waiting = Some(format!("$extra(this, {called}.{OF_OBJECTS})"));
        for member in &class.body {
            // No other member of the module has the number.
            let names = Names(offset(member.span().lo));
            match Member::of(member) {
                Some(member) if matches!(member.kind, Kind::Field | Kind::Accessor) => {
                    self.field(&member, class, (called, names), start, &mut waiting);
                }
                Some(member) => self.method(&member, (called, names), start),
                None => self.plain_field(member, &mut waiting),
            }
        }
        let last = offset(class.span.hi) - 1;
        if let Some(waiting) = waiting {
            self.edits.insert(last, &format!(" #$z = {waiting};"), last);
        }
        self.edits.insert(last, &format!(" static {{ $extra({called}, {called}.{AT_END}); }} "), last);
    }

    /// Where the name of `class` ends, or would go, and where its body begins, after the brace.
    fn open_brace(&self, class: &Class) -> (u32, u32) {
        let begin = class.decorators.last().map_or(class.span.lo, |last| last.span.hi);
        let begin = offset(begin);
        let word = begin + find(&self.text[begin as usize..], "class") + 5;
        let heritage = class.super_type_params.as_ref().map(|p| p.span.hi);
        let after = [
            class.type_params.as_ref().map(|p| p.span.hi),
            class.super_class.as_ref().map(|c| c.span().hi),
            heritage,
            class.implements.last().map(|i| i.span.hi),
        ];
        let from = after.into_iter().flatten().map(offset).max().unwrap_or(word).max(word);
        (word, from + find(&self.text[from as usize..], "{") + 1)
    }

    pub(super) fn decorators_away(&mut self, decorators: &[Decorator]) {
        for decorator in decorators {
            self.edits.remove((offset(decorator.span.lo), offset(decorator.span.hi)));
        }
    }

    pub(super) fn text_of(&self, span: Span) -> &str {
        &self.text[offset(span.lo) as usize..offset(span.hi) as usize]
    }

    /// The decorators of one place with what calls each: a constant for one that is made, which `out` declares. They
    /// decorate `first`, with `context`.
    pub(super) fn evaluated<'d>(
        &mut self,
        decorators: &'d [Decorator],
        of: &str,
        (first, context): (&str, &Context),
        out: &mut String,
    ) -> Vec<(&'d Decorator, String)> {
        let mut each = Vec::new();
        for (index, decorator) in decorators.iter().enumerate() {
            let text = self.text_of(decorator.expr.span());
            let Expr::Call(call) = crate::flow::unparenthesized(&decorator.expr) else {
                each.push((decorator, format!("({text})")));
                continue;
            };
            let made = self.made(decorator, call, (first, context));
            let text = made.unwrap_or_else(|| self.with_type_arguments(call));
            let _ = write!(out, "const $d{of}_{index} = {text}; ");
            each.push((decorator, format!("$d{of}_{index}")));
        }
        each
    }

    /// The text of `call` with the type arguments that the checker found for it. It read some of them from the place
    /// that the decorator is for, which the text no longer has.
    fn with_type_arguments(&self, call: &CallExpr) -> String {
        let (whole, callee) = (self.text_of(call.span), self.text_of(call.callee.span()));
        let found = self.program.type_arguments_at(self.file, call.span).filter(|_| call.type_args.is_none());
        let Some(found) = found.filter(|found| !found.arguments.is_empty()) else { return whole.to_owned() };
        let list: Vec<String> = found.arguments.iter().map(|ty| self.program.types.display(*ty)).collect();
        let after = &whole[(call.callee.span().hi.0 - call.span.lo.0) as usize..];
        format!("{callee}<{}>{after}", self.types.text(&list.join(", ")))
    }

    /// The call of a function that gives a generic decorator, which takes what the decorator takes too.
    fn made(&mut self, decorator: &Decorator, call: &CallExpr, (first, context): (&str, &Context)) -> Option<String> {
        let made = self.factories.made(self.file, call)?;
        let said = call.type_args.iter().flat_map(|args| &args.params).map(|ty| self.text_of(ty.span()));
        let mut args: Vec<String> = said.map(|ty| format!("undefined as ({ty}) | undefined")).collect();
        args.resize(made.said, "undefined".to_owned());
        let context = context.text(&self.names_of_context(&decorator.expr)).replace("$done", "{ is: true }");
        args.extend([first.to_owned(), context].into_iter().take(made.passed));
        args.extend(call.args.iter().map(|arg| {
            let spread = if arg.spread.is_some() { "..." } else { "" };
            format!("{spread}{}", self.text_of(arg.expr.span()))
        }));
        Some(format!("{}({})", self.text_of(call.callee.span()), args.join(", ")))
    }

    /// The signature of the decorator `expr`, when it has only one.
    fn signature(&mut self, expr: &Expr) -> Option<Signature> {
        let ty = self.program.type_of(self.file, expr)?;
        let ty = self.program.types.expand(ty);
        let Type::Object { calls, .. } = self.program.types.get(ty) else { return None };
        if let [only] = calls.as_slice() { Some(only.clone()) } else { None }
    }

    /// Whether the decorator `expr` returns nothing.
    fn gives_nothing(&mut self, expr: &Expr) -> bool {
        self.signature(expr).is_some_and(|call| matches!(call.ret, well_known::VOID | well_known::UNDEFINED))
    }

    /// The members of the context that the decorator `expr` can see: a literal may have no others. None are said for a
    /// context of any other type than an object.
    fn names_of_context(&mut self, expr: &Expr) -> Vec<String> {
        let Some(context) = self.signature(expr).and_then(|call| call.params.get(1).map(|param| param.ty)) else {
            return Vec::new();
        };
        let context = self.program.types.expand(context);
        let Type::Object { properties, .. } = self.program.types.get(context) else { return Vec::new() };
        properties.iter().map(|property| property.name.clone()).collect()
    }

    /// The calls of the decorators of one place, the last one first, with what they take: what they decorate and its
    /// context. `taken` is what is done with what one gives, `$given`. Also, whether some decorator gives something.
    pub(super) fn calls(
        &mut self,
        decorators: Vec<(&Decorator, String)>,
        (first, context): (&str, &Context),
        taken: &str,
    ) -> (String, bool) {
        let (mut out, mut gives) = (String::new(), false);
        for (decorator, callee) in decorators.into_iter().rev() {
            let context = context.text(&self.names_of_context(&decorator.expr));
            let call = format!("{callee}({first}, {context})");
            let _ = if self.gives_nothing(&decorator.expr) {
                write!(out, "{{ const $done = {{ is: false }}; {call}; $done.is = true; }} ")
            } else {
                gives = true;
                write!(out, "{{ const $done = {{ is: false }}; const $given = {call}; $done.is = true; {taken} }} ")
            };
        }
        (out, gives)
    }

    /// A field without decorators: the first one runs what waits for the fields of an object.
    fn plain_field(&mut self, member: &ClassMember, waiting: &mut Option<String>) {
        let value = match member {
            ClassMember::ClassProp(p) if !p.is_static => p.value.as_deref(),
            ClassMember::PrivateProp(p) if !p.is_static => p.value.as_deref(),
            ClassMember::AutoAccessor(a) if !a.is_static => a.value.as_deref(),
            _ => None,
        };
        if let Some(value) = value
            && let Some(before) = waiting.take()
        {
            self.around(value, &format!("({before}, ("), "))");
        }
    }

    pub(super) fn around(&mut self, value: &Expr, before: &str, after: &str) {
        let (lo, hi) = (offset(value.span().lo), offset(value.span().hi));
        self.edits.insert(lo, before, lo);
        self.edits.insert(hi, after, lo);
    }

    /// The type of the object that has a member of `class`, as the member sees it.
    pub(super) fn this(&self, member: &Member<'_>, class: &str) -> String {
        if member.is_static { format!("typeof {class}") } else { self.types.instance.clone() }
    }

    /// The context of the decorators of `member`. `called` is for a generic method, which is no value: the parameters and
    /// the result of a function that calls it, and what it passes on.
    pub(super) fn context(
        &self,
        member: &Member<'_>,
        (class, later): (&str, &str),
        ty: &str,
        called: Option<(String, &str)>,
    ) -> Context {
        let this = self.this(member, class);
        // The only object with a static member is the class.
        let ty = self.types.text(ty);
        let o = if member.is_static { class } else { "o" };
        let (name, read, has) = match member.key {
            MemberKey::Private(name) => (quoted(&format!("#{name}")), format!("{o}.#{name}"), "true".to_owned()),
            MemberKey::Public(PropName::Ident(name)) => {
                (quoted(&name.sym), format!("{o}.{}", name.sym), format!("{} in {o}", quoted(&name.sym)))
            }
            MemberKey::Public(PropName::Computed(key)) => {
                let key = self.text_of(key.expr.span());
                (key.to_owned(), format!("{o}[{key}]"), format!("({key}) in {o}"))
            }
            MemberKey::Public(key) => {
                let key = self.text_of(key.span());
                (format!("String({key})"), format!("{o}[{key}]"), format!("{key} in {o}"))
            }
        };
        // The class always has a static member, and its objects a private one.
        let has = if member.is_static { "true".to_owned() } else { has };
        let asked = if has == "true" { "_o" } else { "o" };
        let o = if member.is_static { "_o" } else { "o" };
        let read_as = called.map_or_else(|| read.clone(), |(of, given)| format!("{of} => {read}({given})"));
        let mut access = format!("has: ({asked}: {this}): boolean => {has}");
        if member.kind != Kind::Setter {
            let _ = write!(access, ", get: ({o}: {this}) => {read_as}");
        }
        if !matches!(member.kind, Kind::Method | Kind::Getter) {
            let _ = write!(access, ", set: ({o}: {this}, v: {ty}): void => {{ {read} = v; }}");
        }
        let is_private = matches!(member.key, MemberKey::Private(_));
        Context(vec![
            ("kind", format!("\"{}\"", member.kind.name())),
            ("name", name),
            ("static", member.is_static.to_string()),
            ("private", is_private.to_string()),
            ("access", format!("{{ {access} }}")),
            ("addInitializer", format!("$adder({class}.{later}, $done)")),
            ("metadata", "undefined".to_owned()),
        ])
    }
}

/// Whether a class has a static member `name`, which hides its own name.
fn has_static_name(class: &Class) -> bool {
    let is_name = |key: &PropName| crate::classes::prop_name(key).is_some_and(|name| name == "name");
    class.body.iter().any(|member| match member {
        ClassMember::Method(m) => m.is_static && is_name(&m.key),
        ClassMember::ClassProp(p) => p.is_static && is_name(&p.key),
        ClassMember::AutoAccessor(a) => a.is_static && matches!(&a.key, Key::Public(key) if is_name(key)),
        _ => false,
    })
}

/// The context of the decorators of a class whose name is `shown`, and `called` in the code.
fn whole_context(shown: &str, called: &str) -> Context {
    Context(vec![
        ("kind", "\"class\"".to_owned()),
        ("name", quoted(shown)),
        ("addInitializer", format!("$adder({called}.{AT_END}, $done)")),
        ("metadata", "undefined".to_owned()),
    ])
}

/// The place of `what` in `text`, outside comments; its length when it is not there.
pub(super) fn find(text: &str, what: &str) -> u32 {
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with(what) {
            break;
        }
        at += if rest.starts_with("//") {
            rest.find('\n').unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            rest.find("*/").map_or(rest.len(), |end| end + 2)
        } else {
            rest.chars().next().map_or(1, char::len_utf8)
        };
    }
    u32::try_from(at).unwrap_or(u32::MAX)
}

fn quoted(text: &str) -> String {
    format!("{text:?}")
}

/// Whether `name` is a word that names no function expression.
pub(super) fn is_reserved(name: &str) -> bool {
    const WORDS: [&str; 40] = [
        "arguments",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "eval",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "new",
        "null",
        "return",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "var",
        "void",
        "while",
        "with",
    ];
    WORDS.contains(&name)
        || ["yield", "let", "implements", "interface", "package", "private", "protected", "public"].contains(&name)
}
