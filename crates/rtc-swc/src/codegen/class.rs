use crate::ast::*;
use crate::common::{SourceMapper, Spanned};

use crate::codegen::{
    Emitter, ExprPrecedence, ListFormat, Result, SourceMapperExt,
    scope_helpers::{for_each_constructor_param_binding, for_each_param_binding},
    text_writer::{BindingStorage, ScopeKind, WriteJs},
    util::StartsWithAlphaNum,
};

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    pub(crate) fn emit_class_trailing(&mut self, node: &Class) -> Result {
        if let Some(super_class) = &node.super_class {
            space!(self);
            keyword!(self, "extends");

            if self.expr_starts_with_alpha_num_after_codegen(super_class, ExprPrecedence::POSTFIX) {
                space!(self);
            } else {
                formatting_space!(self)
            }

            self.emit_expr_with_precedence(super_class, ExprPrecedence::POSTFIX)?;
            emit!(self, node.super_type_params);
        }

        if !node.implements.is_empty() {
            space!(self);
            keyword!(self, "implements");

            space!(self);

            self.emit_list(
                node.span,
                Some(&node.implements),
                ListFormat::CLASS_HERITAGE_CLAUSES,
            )?;
        }

        formatting_space!(self);

        punct!(self, "{");

        self.emit_list(node.span, Some(&node.body), ListFormat::CLASS_MEMBERS)?;

        srcmap!(self, node, false, true);
        punct!(self, "}");

        Ok(())
    }
}

impl crate::codegen::Node for ClassExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        for dec in &self.class.decorators {
            emit_node_inner!(emitter, true, dec);
        }

        if self.class.is_abstract {
            keyword!(emitter, "abstract");
            space!(emitter);
        }

        keyword!(emitter, "class");

        if let Some(ref i) = self.ident {
            space!(emitter);
            emit_node_inner!(emitter, true, i);
            emit_node_inner!(emitter, true, self.class.type_params);
        }

        emitter.emit_class_trailing(&self.class)?;

        Ok(())
    }
}

impl crate::codegen::Node for Class {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        if let Some(super_class) = &self.super_class {
            space!(emitter);
            keyword!(emitter, "extends");

            if emitter
                .expr_starts_with_alpha_num_after_codegen(super_class, ExprPrecedence::POSTFIX)
            {
                space!(emitter);
            } else {
                formatting_space!(emitter)
            }

            emitter.emit_expr_with_precedence(super_class, ExprPrecedence::POSTFIX)?;
            emit_node_inner!(emitter, true, self.super_type_params);
        }

        if !self.implements.is_empty() {
            space!(emitter);
            keyword!(emitter, "implements");

            space!(emitter);

            emitter.emit_list(
                self.span,
                Some(&self.implements),
                ListFormat::CLASS_HERITAGE_CLAUSES,
            )?;
        }

        formatting_space!(emitter);

        punct!(emitter, "{");

        emitter.emit_list(self.span, Some(&self.body), ListFormat::CLASS_MEMBERS)?;

        srcmap!(emitter, self, false, true);
        punct!(emitter, "}");

        Ok(())
    }
}

impl crate::codegen::Node for ClassMember {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ClassMember::Constructor(n) => emit_node_inner!(emitter, true, n),
            ClassMember::ClassProp(n) => emit_node_inner!(emitter, true, n),
            ClassMember::Method(n) => emit_node_inner!(emitter, true, n),
            ClassMember::PrivateMethod(n) => emit_node_inner!(emitter, true, n),
            ClassMember::PrivateProp(n) => emit_node_inner!(emitter, true, n),
            ClassMember::TsIndexSignature(n) => emit_node_inner!(emitter, true, n),
            ClassMember::Empty(n) => emit_node_inner!(emitter, true, n),
            ClassMember::StaticBlock(n) => emit_node_inner!(emitter, true, n),
            ClassMember::AutoAccessor(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for AutoAccessor {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_list(self.span, Some(&self.decorators), ListFormat::DECORATORS)?;

        emitter.emit_accessibility(self.accessibility)?;

        if self.is_static {
            keyword!(emitter, "static");
            space!(emitter);
        }

        if self.is_abstract {
            keyword!(emitter, "abstract");
            space!(emitter);
        }

        if self.is_override {
            keyword!(emitter, "override");
            space!(emitter);
        }

        keyword!(emitter, "accessor");
        space!(emitter);

        emit_node_inner!(emitter, true, self.key);

        if let Some(type_ann) = &self.type_ann {
            if self.definite {
                punct!(emitter, "!");
            }
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        if let Some(init) = &self.value {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, init);
        }

        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for Key {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Key::Private(n) => emit_node_inner!(emitter, true, n),
            Key::Public(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for PrivateMethod {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);
        emitter.start_scope(
            None,
            ScopeKind::Function,
            true,
            false,
            Some(self.function.span),
        )?;
        if emitter.scope_tracking_enabled() {
            let mut names = vec![];
            for_each_param_binding(&self.function.params, &mut |name| {
                names.push(name.to_string())
            });
            for name in names {
                emitter.add_scope_variable(&name, Some(&name), BindingStorage::Lexical)?;
            }
        }

        if self.is_static {
            keyword!(emitter, "static");
            space!(emitter);
        }
        match self.kind {
            MethodKind::Method => {
                if self.function.is_async {
                    keyword!(emitter, "async");
                    space!(emitter);
                }
                if self.function.is_generator {
                    punct!(emitter, "*");
                }

                emit_node_inner!(emitter, true, self.key);
            }
            MethodKind::Getter => {
                keyword!(emitter, "get");
                space!(emitter);

                emit_node_inner!(emitter, true, self.key);
            }
            MethodKind::Setter => {
                keyword!(emitter, "set");
                space!(emitter);

                emit_node_inner!(emitter, true, self.key);
            }
        }

        emitter.emit_fn_trailing(&self.function)?;
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for ClassMethod {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_leading_comments_of_span(self.key.span(), false)?;

        srcmap!(emitter, self, true);
        emitter.start_scope(
            None,
            ScopeKind::Function,
            true,
            false,
            Some(self.function.span),
        )?;
        if emitter.scope_tracking_enabled() {
            let mut names = vec![];
            for_each_param_binding(&self.function.params, &mut |name| {
                names.push(name.to_string())
            });
            for name in names {
                emitter.add_scope_variable(&name, Some(&name), BindingStorage::Lexical)?;
            }
        }

        for d in &self.function.decorators {
            emit_node_inner!(emitter, true, d);
        }

        emitter.emit_accessibility(self.accessibility)?;

        if self.is_static {
            keyword!(emitter, "static");

            let starts_with_alpha_num = match self.kind {
                MethodKind::Method => {
                    if self.function.is_async {
                        true
                    } else if self.function.is_generator {
                        false
                    } else {
                        self.key.starts_with_alpha_num()
                    }
                }
                MethodKind::Getter => true,
                MethodKind::Setter => true,
            };

            if starts_with_alpha_num {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }
        }

        if self.is_abstract {
            keyword!(emitter, "abstract");
            space!(emitter)
        }

        if self.is_override {
            keyword!(emitter, "override");
            space!(emitter)
        }

        match self.kind {
            MethodKind::Method => {
                if self.function.is_async {
                    keyword!(emitter, "async");
                    space!(emitter);
                }
                if self.function.is_generator {
                    punct!(emitter, "*");
                }

                emit_node_inner!(emitter, true, self.key);
            }
            MethodKind::Getter => {
                keyword!(emitter, "get");

                if self.key.starts_with_alpha_num() {
                    space!(emitter);
                } else {
                    formatting_space!(emitter)
                }

                emit_node_inner!(emitter, true, self.key);
            }
            MethodKind::Setter => {
                keyword!(emitter, "set");

                if self.key.starts_with_alpha_num() {
                    space!(emitter);
                } else {
                    formatting_space!(emitter)
                }

                emit_node_inner!(emitter, true, self.key);
            }
        }

        if self.is_optional {
            punct!(emitter, "?");
        }

        if let Some(type_params) = &self.function.type_params {
            emit_node_inner!(emitter, true, type_params);
        }

        emitter.emit_fn_params(&self.function)?;

        if let Some(ty) = &self.function.return_type {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, ty);
        }

        if let Some(body) = &self.function.body {
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, body);
        } else {
            formatting_semi!(emitter)
        }
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for PrivateProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        emitter.emit_list(self.span, Some(&self.decorators), ListFormat::DECORATORS)?;

        emitter.emit_accessibility(self.accessibility)?;

        if self.is_static {
            keyword!(emitter, "static");
            space!(emitter);
        }

        if self.is_override {
            keyword!(emitter, "override");
            space!(emitter)
        }

        if self.readonly {
            keyword!(emitter, "readonly");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.key);

        if self.is_optional {
            punct!(emitter, "?");
        }

        if let Some(type_ann) = &self.type_ann {
            if self.definite {
                punct!(emitter, "!");
            }
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        if let Some(value) = &self.value {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);

            if value.is_seq() {
                punct!(emitter, "(");
                emit_node_inner!(emitter, true, value);
                punct!(emitter, ")");
            } else {
                emit_node_inner!(emitter, true, value);
            }
        }

        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ClassProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;
        srcmap!(emitter, self, true);

        for dec in &self.decorators {
            emit_node_inner!(emitter, true, dec)
        }

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        emitter.emit_accessibility(self.accessibility)?;

        if self.is_static {
            keyword!(emitter, "static");
            space!(emitter);
        }

        if self.is_abstract {
            keyword!(emitter, "abstract");
            space!(emitter)
        }

        if self.is_override {
            keyword!(emitter, "override");
            space!(emitter)
        }

        if self.readonly {
            keyword!(emitter, "readonly");
            space!(emitter)
        }

        emit_node_inner!(emitter, true, self.key);

        if self.is_optional {
            punct!(emitter, "?");
        }

        if let Some(ty) = &self.type_ann {
            if self.definite {
                punct!(emitter, "!");
            }
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, ty);
        }

        if let Some(v) = &self.value {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);

            if v.is_seq() {
                punct!(emitter, "(");
                emit_node_inner!(emitter, true, v);
                punct!(emitter, ")");
            } else {
                emit_node_inner!(emitter, true, v);
            }
        }

        semi!(emitter);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for Constructor {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);
        emitter.start_scope(
            Some("constructor"),
            ScopeKind::Function,
            true,
            false,
            Some(self.span()),
        )?;
        if emitter.scope_tracking_enabled() {
            let mut names = vec![];
            for_each_constructor_param_binding(&self.params, &mut |name| {
                names.push(name.to_string())
            });
            for name in names {
                emitter.add_scope_variable(&name, Some(&name), BindingStorage::Lexical)?;
            }
        }

        emitter.emit_accessibility(self.accessibility)?;

        keyword!(emitter, "constructor");
        punct!(emitter, "(");
        emitter.emit_list(self.span(), Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        if let Some(body) = &self.body {
            emit_node_inner!(emitter, true, body);
        } else {
            formatting_semi!(emitter);
        }
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for StaticBlock {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "static");
        emit_node_inner!(emitter, true, self.body);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    pub(crate) fn emit_accessibility(&mut self, n: Option<Accessibility>) -> Result {
        if let Some(a) = n {
            match a {
                Accessibility::Public => keyword!(self, "public"),
                Accessibility::Protected => keyword!(self, "protected"),
                Accessibility::Private => keyword!(self, "private"),
            }
            space!(self);
        }

        Ok(())
    }
}
