//! Functions and classes.

use rtc_swc::ast::{
    AutoAccessor, Class, ClassMember, ClassMethod, ClassProp, Constructor, Decorator, Function, Ident, Key, MethodKind,
    PrivateMethod, PrivateName, PrivateProp, TsExprWithTypeArgs, TsIndexSignature,
};
use rtc_swc::common::Spanned;

use crate::doc::{Doc, cat, group, indent, join};
use crate::print::Printer;
use crate::print::expr::function_marks;
use crate::print::pat::{Arg, accessibility};
use crate::print::stmt::{braced, lines};
use crate::source::{at, end, start};

/// The words of `marks` that hold, in their order.
fn words<'a>(marks: &[(bool, &'static str)]) -> Doc<'a> {
    cat(marks.iter().filter(|(holds, _)| *holds).map(|(_, word)| Doc::Text(word)).collect())
}

const fn accessor(kind: MethodKind) -> &'static str {
    match kind {
        MethodKind::Method => "",
        MethodKind::Getter => "get ",
        MethodKind::Setter => "set ",
    }
}

/// Where a member starts and ends, with its decorators.
fn place(member: &ClassMember) -> (usize, usize) {
    let decorators = match member {
        ClassMember::Method(method) => &method.function.decorators,
        ClassMember::PrivateMethod(method) => &method.function.decorators,
        ClassMember::ClassProp(prop) => &prop.decorators,
        ClassMember::PrivateProp(prop) => &prop.decorators,
        ClassMember::AutoAccessor(prop) => &prop.decorators,
        _ => return (start(member), end(member)),
    };
    (decorators.first().map_or(start(member), start).min(start(member)), end(member))
}

impl<'a> Printer<'a> {
    /// Decorators, each on its line when it was on one.
    pub fn decorators(&mut self, decorators: &'a [Decorator]) -> Doc<'a> {
        let mut parts = Vec::new();
        for decorator in decorators {
            let lead = self.lead(start(decorator));
            // The tree has no brackets around the expression of a decorator.
            let bracket = self.source.token(start(decorator) + 1);
            let inner = start(decorator.expr.as_ref());
            let bracketed = bracket < inner && self.source.text[bracket..].starts_with('(');
            let (open, close) = if bracketed { ("(", ")") } else { ("", "") };
            parts.extend([lead, Doc::Text("@"), Doc::Text(open), self.expr(&decorator.expr), Doc::Text(close)]);
            let after = end(decorator);
            let broken = self.source.breaks(after, self.source.token(after)) > 0;
            parts.push(if broken { Doc::Hard } else { Doc::Text(" ") });
        }
        if let Some(last) = decorators.last() {
            parts.push(self.lead(self.source.token(end(last))));
        }
        cat(parts)
    }

    pub fn named_function(&mut self, name: Option<&'a Ident>, function: &'a Function) -> Doc<'a> {
        let decorators = self.decorators(&function.decorators);
        let word = Doc::Text(match (function.is_async, function.is_generator) {
            (false, false) => "function",
            (true, false) => "async function",
            (false, true) => "function*",
            (true, true) => "async function*",
        });
        let name_doc = name.map_or(Doc::Nil, |name| {
            let lead = self.lead(start(name));
            cat(vec![Doc::Text(" "), lead, self.ident(name)])
        });
        let gap = if name.is_none() { Doc::Text(" ") } else { Doc::Nil };
        let from = name.map_or(at(function.span.lo), end);
        cat(vec![decorators, word, name_doc, gap, self.signature(function, from)])
    }

    /// The parameters, the result and the body of a function whose name ends at `from`.
    pub fn signature(&mut self, function: &'a Function, from: usize) -> Doc<'a> {
        let types = self.type_params(function.type_params.as_deref());
        let from = function.type_params.as_ref().map_or(from, |types| end(types.as_ref()));
        let this = function.this_param.iter().map(|this| Arg::This(this));
        let params = self.params(this.chain(function.params.iter().map(Arg::Param)).collect(), from);
        let result = self.type_ann(function.return_type.as_deref());
        let body = function.body.as_ref().map_or(Doc::Nil, |body| self.function_body(body));
        cat(vec![types, params, result, body])
    }

    pub fn class(&mut self, name: Option<&'a Ident>, class: &'a Class) -> Doc<'a> {
        cat(vec![self.decorators(&class.decorators), self.class_rest(name, class)])
    }

    /// A class without its decorators.
    pub fn class_rest(&mut self, name: Option<&'a Ident>, class: &'a Class) -> Doc<'a> {
        let mut head = vec![Doc::Text(if class.is_abstract { "abstract class" } else { "class" })];
        if let Some(name) = name {
            head.extend([Doc::Text(" "), self.lead(start(name)), self.ident(name)]);
        }
        head.push(self.type_params(class.type_params.as_deref()));
        let mut heritage = Vec::new();
        if let Some(parent) = &class.super_class {
            let parent = self.expr(parent);
            heritage.push(cat(vec![Doc::Text("extends "), parent, self.type_args(class.super_type_params.as_deref())]));
        }
        if !class.implements.is_empty() {
            heritage.push(cat(vec![Doc::Text("implements "), self.parents(&class.implements)]));
        }
        head.push(match heritage.len() {
            0 | 1 => cat(heritage.into_iter().flat_map(|part| [Doc::Text(" "), part]).collect()),
            _ => indent(cat(heritage.into_iter().flat_map(|part| [Doc::Line, part]).collect())),
        });
        let kept = class.body.iter().filter(|m| !matches!(m, ClassMember::Empty(_)));
        let members = self.items(kept, at(class.span.hi) - 1, place, Self::class_member);
        cat(vec![group(cat(head)), Doc::Text(" "), braced(lines(members))])
    }

    /// The types a class implements or an interface extends.
    pub fn parents(&mut self, parents: &'a [TsExprWithTypeArgs]) -> Doc<'a> {
        let parents = parents
            .iter()
            .map(|parent| {
                let name = self.expr(&parent.expr);
                cat(vec![name, self.type_args(parent.type_args.as_deref())])
            })
            .collect();
        join(parents, &Doc::Text(", "))
    }

    fn class_member(&mut self, member: &'a ClassMember) -> Doc<'a> {
        match member {
            ClassMember::Constructor(constructor) => self.constructor(constructor),
            ClassMember::Method(method) => self.method(method),
            ClassMember::PrivateMethod(method) => self.private_method(method),
            ClassMember::ClassProp(prop) => self.class_prop(prop),
            ClassMember::PrivateProp(prop) => self.private_prop(prop),
            ClassMember::TsIndexSignature(signature) => cat(vec![self.index_signature(signature), Doc::Text(";")]),
            ClassMember::Empty(_) => Doc::Nil,
            ClassMember::StaticBlock(block) => cat(vec![Doc::Text("static "), self.block(&block.body)]),
            ClassMember::AutoAccessor(prop) => self.auto_accessor(prop),
        }
    }

    pub fn index_signature(&mut self, signature: &'a TsIndexSignature) -> Doc<'a> {
        let marks = words(&[(signature.is_static, "static "), (signature.readonly, "readonly ")]);
        let params = signature.params.iter().map(|param| self.fn_param(param)).collect();
        let ty = self.type_ann(signature.type_ann.as_deref());
        cat(vec![marks, Doc::Text("["), cat(params), Doc::Text("]"), ty])
    }

    fn constructor(&mut self, constructor: &'a Constructor) -> Doc<'a> {
        let access = accessibility(constructor.accessibility);
        let key = self.prop_name(&constructor.key);
        let mark = words(&[(constructor.is_optional, "?")]);
        let params = self.params(constructor.params.iter().map(Arg::from).collect(), end(&constructor.key));
        let body = constructor.body.as_ref().map_or(Doc::Text(";"), |body| self.function_body(body));
        cat(vec![access, key, mark, params, body])
    }

    fn method(&mut self, method: &'a ClassMethod) -> Doc<'a> {
        let function = &method.function;
        let decorators = self.decorators(&function.decorators);
        let marks = words(&[
            (method.is_static, "static "),
            (method.is_abstract, "abstract "),
            (method.is_override, "override "),
        ]);
        let access = accessibility(method.accessibility);
        let kind = Doc::Text(accessor(method.kind));
        let stars = Doc::Text(function_marks(function.is_async, function.is_generator));
        let key = self.prop_name(&method.key);
        let mark = words(&[(method.is_optional, "?")]);
        let rest = self.signature(function, end(&method.key));
        let semicolon = words(&[(function.body.is_none(), ";")]);
        cat(vec![decorators, access, marks, kind, stars, key, mark, rest, semicolon])
    }

    fn private_method(&mut self, method: &'a PrivateMethod) -> Doc<'a> {
        let function = &method.function;
        let decorators = self.decorators(&function.decorators);
        let marks = words(&[
            (method.is_static, "static "),
            (method.is_abstract, "abstract "),
            (method.is_override, "override "),
        ]);
        let access = accessibility(method.accessibility);
        let kind = Doc::Text(accessor(method.kind));
        let stars = Doc::Text(function_marks(function.is_async, function.is_generator));
        let key = self.private_name(&method.key);
        let mark = words(&[(method.is_optional, "?")]);
        let rest = self.signature(function, end(&method.key));
        let semicolon = words(&[(function.body.is_none(), ";")]);
        cat(vec![decorators, access, marks, kind, stars, key, mark, rest, semicolon])
    }

    fn private_name(&mut self, name: &'a PrivateName) -> Doc<'a> {
        cat(vec![self.lead(start(name)), Doc::Text(self.source.slice(name.span()))])
    }

    fn class_prop(&mut self, prop: &'a ClassProp) -> Doc<'a> {
        let decorators = self.decorators(&prop.decorators);
        let declare = words(&[(prop.declare, "declare ")]);
        let access = accessibility(prop.accessibility);
        let marks = words(&[
            (prop.is_static, "static "),
            (prop.is_abstract, "abstract "),
            (prop.is_override, "override "),
            (prop.readonly, "readonly "),
        ]);
        let key = self.prop_name(&prop.key);
        let mark = words(&[(prop.is_optional, "?"), (prop.definite, "!")]);
        let ty = self.type_ann(prop.type_ann.as_deref());
        let value = self.initial(prop.value.as_deref(), at(prop.span.hi));
        cat(vec![decorators, declare, access, marks, key, mark, ty, value])
    }

    fn private_prop(&mut self, prop: &'a PrivateProp) -> Doc<'a> {
        let decorators = self.decorators(&prop.decorators);
        let access = accessibility(prop.accessibility);
        let marks =
            words(&[(prop.is_static, "static "), (prop.is_override, "override "), (prop.readonly, "readonly ")]);
        let key = self.private_name(&prop.key);
        let mark = words(&[(prop.is_optional, "?"), (prop.definite, "!")]);
        let ty = self.type_ann(prop.type_ann.as_deref());
        let value = self.initial(prop.value.as_deref(), at(prop.span.hi));
        cat(vec![decorators, access, marks, key, mark, ty, value])
    }

    fn auto_accessor(&mut self, prop: &'a AutoAccessor) -> Doc<'a> {
        let decorators = self.decorators(&prop.decorators);
        let access = accessibility(prop.accessibility);
        let marks = words(&[
            (prop.is_static, "static "),
            (prop.is_abstract, "abstract "),
            (prop.is_override, "override "),
            (true, "accessor "),
        ]);
        let key = match &prop.key {
            Key::Private(name) => self.private_name(name),
            Key::Public(name) => self.prop_name(name),
        };
        let mark = words(&[(prop.definite, "!")]);
        let ty = self.type_ann(prop.type_ann.as_deref());
        let value = self.initial(prop.value.as_deref(), at(prop.span.hi));
        cat(vec![decorators, access, marks, key, mark, ty, value])
    }

    /// The value of a property that ends at `limit`, and its semicolon.
    fn initial(&mut self, value: Option<&'a rtc_swc::ast::Expr>, limit: usize) -> Doc<'a> {
        let value = value.map_or(Doc::Nil, |value| cat(vec![Doc::Text(" "), self.assigned("=", value)]));
        cat(vec![value, self.end(limit)])
    }
}
