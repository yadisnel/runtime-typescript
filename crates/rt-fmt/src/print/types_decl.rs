//! Declarations of types, and the members of types.

use rtc_swc::ast::{
    TsEnumDecl, TsEnumMember, TsEnumMemberId, TsFnParam, TsInterfaceDecl, TsModuleDecl, TsModuleName, TsNamespaceBody,
    TsTypeAliasDecl, TsTypeAnn, TsTypeElement, TsTypeParamDecl,
};

use crate::doc::{Doc, cat, group, indent};
use crate::print::Printer;
use crate::print::pat::Arg;
use crate::print::stmt::{braced, lines};
use crate::source::{at, end, start};

impl<'a> Printer<'a> {
    pub fn alias(&mut self, alias: &'a TsTypeAliasDecl) -> Doc<'a> {
        let word = Doc::Text(if alias.declare { "declare type " } else { "type " });
        let name = cat(vec![self.lead(start(&alias.id)), self.ident(&alias.id)]);
        let params = self.type_params(alias.type_params.as_deref());
        let ty = self.ty(&alias.type_ann);
        cat(vec![word, name, params, Doc::Text(" = "), ty, self.end(at(alias.span.hi))])
    }

    pub fn interface(&mut self, interface: &'a TsInterfaceDecl) -> Doc<'a> {
        let word = Doc::Text(if interface.declare { "declare interface " } else { "interface " });
        let name = cat(vec![self.lead(start(&interface.id)), self.ident(&interface.id)]);
        let params = self.type_params(interface.type_params.as_deref());
        let parents = if interface.extends.is_empty() {
            Doc::Nil
        } else {
            indent(cat(vec![Doc::Line, Doc::Text("extends "), self.parents(&interface.extends)]))
        };
        let close = at(interface.body.span.hi) - 1;
        let lead = self.lead(at(interface.body.span.lo));
        let members = self.items(
            &interface.body.body,
            close,
            |m| (start(m), end(m)),
            |printer, member| cat(vec![printer.type_element(member), Doc::Text(";")]),
        );
        let head = group(cat(vec![word, name, params, parents]));
        cat(vec![head, Doc::Text(" "), lead, braced(lines(members))])
    }

    pub fn enumeration(&mut self, inner: &'a TsEnumDecl) -> Doc<'a> {
        let word = Doc::Text(match (inner.declare, inner.is_const) {
            (false, false) => "enum ",
            (true, false) => "declare enum ",
            (false, true) => "const enum ",
            (true, true) => "declare const enum ",
        });
        let name = cat(vec![self.lead(start(&inner.id)), self.ident(&inner.id)]);
        let close = at(inner.span.hi) - 1;
        let members = self.items(&inner.members, close, |m| (start(m), end(m)), Self::enum_member);
        cat(vec![word, name, Doc::Text(" "), braced(lines(members))])
    }

    fn enum_member(&mut self, member: &'a TsEnumMember) -> Doc<'a> {
        let name = match &member.id {
            TsEnumMemberId::Ident(ident) => self.ident(ident),
            TsEnumMemberId::Str(str) if self.source.text[self.source.token(start(member) + 1)..].starts_with('`') => {
                // A template is a name only between brackets, and the tree does not say that it is one.
                let written = self.source.token(start(member) + 1);
                let close = self.source.seek(end(str), b']');
                cat(vec![Doc::Text("["), Doc::Text(self.source.text[written..close].trim_end()), Doc::Text("]")])
            }
            TsEnumMemberId::Str(str) => self.string(str),
        };
        let init = member.init.as_ref().map_or(Doc::Nil, |init| cat(vec![Doc::Text(" "), self.assigned("=", init)]));
        cat(vec![name, init, Doc::Text(",")])
    }

    pub fn namespace(&mut self, module: &'a TsModuleDecl) -> Doc<'a> {
        let declare = if module.declare { Doc::Text("declare ") } else { Doc::Nil };
        let word = Doc::Text(match (module.global, module.namespace) {
            (true, _) => "",
            (false, true) => "namespace ",
            (false, false) => "module ",
        });
        let lead = self.lead(start(&module.id));
        let name = match &module.id {
            TsModuleName::Ident(ident) => self.ident(ident),
            TsModuleName::Str(str) => self.string(str),
        };
        let body = module.body.as_ref().map_or(Doc::Text(";"), |body| self.namespace_body(body));
        cat(vec![declare, word, lead, name, body])
    }

    fn namespace_body(&mut self, body: &'a TsNamespaceBody) -> Doc<'a> {
        match body {
            TsNamespaceBody::TsModuleBlock(block) => {
                let lead = self.lead(at(block.span.lo));
                let items = self.nested_items(&block.body, at(block.span.hi) - 1);
                cat(vec![Doc::Text(" "), lead, braced(items)])
            }
            TsNamespaceBody::TsNamespaceDecl(inner) => {
                let lead = self.lead(start(&inner.id));
                cat(vec![Doc::Text("."), lead, self.ident(&inner.id), self.namespace_body(&inner.body)])
            }
        }
    }

    pub fn fn_param(&mut self, param: &'a TsFnParam) -> Doc<'a> {
        self.param(Arg::Type(param))
    }

    /// The type parameters, the parameters and the result of a member whose name ends at `from`.
    fn call_type(
        &mut self,
        types: Option<&'a TsTypeParamDecl>,
        params: &'a [TsFnParam],
        result: Option<&'a TsTypeAnn>,
        from: usize,
    ) -> Doc<'a> {
        let from = types.map_or(from, end);
        let types = self.type_params(types);
        let params = self.params(params.iter().map(Arg::Type).collect(), from);
        cat(vec![types, params, self.type_ann(result)])
    }

    /// A member of an interface or of an object type, without what separates it from the next one.
    pub fn type_element(&mut self, element: &'a TsTypeElement) -> Doc<'a> {
        let optional = |holds: bool| if holds { Doc::Text("?") } else { Doc::Nil };
        match element {
            TsTypeElement::TsCallSignatureDecl(call) => {
                self.call_type(call.type_params.as_deref(), &call.params, call.type_ann.as_deref(), start(call))
            }
            TsTypeElement::TsConstructSignatureDecl(new) => {
                let from = start(new) + "new".len();
                let rest = self.call_type(new.type_params.as_deref(), &new.params, new.type_ann.as_deref(), from);
                cat(vec![Doc::Text("new "), rest])
            }
            TsTypeElement::TsPropertySignature(prop) => {
                let readonly = if prop.readonly { Doc::Text("readonly ") } else { Doc::Nil };
                let key = self.type_key(&prop.key, prop.computed);
                cat(vec![readonly, key, optional(prop.optional), self.type_ann(prop.type_ann.as_deref())])
            }
            TsTypeElement::TsGetterSignature(getter) => {
                let key = self.type_key(&getter.key, getter.computed);
                let from = self.after_key(&getter.key, getter.computed);
                cat(vec![Doc::Text("get "), key, self.call_type(None, &[], getter.type_ann.as_deref(), from)])
            }
            TsTypeElement::TsSetterSignature(setter) => {
                let key = self.type_key(&setter.key, setter.computed);
                let from = self.after_key(&setter.key, setter.computed);
                let params = std::slice::from_ref(&setter.param);
                cat(vec![Doc::Text("set "), key, self.call_type(None, params, None, from)])
            }
            TsTypeElement::TsMethodSignature(method) => {
                let key = self.type_key(&method.key, method.computed);
                let from = self.after_key(&method.key, method.computed);
                let types = method.type_params.as_deref();
                let rest = self.call_type(types, &method.params, method.type_ann.as_deref(), from);
                cat(vec![key, optional(method.optional), rest])
            }
            TsTypeElement::TsIndexSignature(signature) => self.index_signature(signature),
        }
    }

    fn after_key(&self, key: &rtc_swc::ast::Expr, computed: bool) -> usize {
        if computed { self.source.token(end(key)) + 1 } else { end(key) }
    }
}
