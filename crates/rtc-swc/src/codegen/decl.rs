use crate::ast::*;
use crate::common::{SourceMapper, Spanned};

use super::{Emitter, Result};
use crate::codegen::{
    scope_helpers::{for_each_param_binding, for_each_var_decl_binding},
    text_writer::{BindingStorage, ScopeKind, WriteJs},
};

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    pub(super) fn emit_class_decl_inner(
        &mut self,
        node: &ClassDecl,
        skip_decorators: bool,
    ) -> Result {
        self.emit_leading_comments_of_span(node.span(), false)?;

        srcmap!(self, node, true);

        if node.declare {
            keyword!(self, "declare");
            space!(self);
        }

        if !skip_decorators {
            for dec in &node.class.decorators {
                emit!(self, dec);
            }
        }

        if node.class.is_abstract {
            keyword!(self, "abstract");
            space!(self);
        }

        keyword!(self, "class");
        space!(self);
        emit!(self, node.ident);
        emit!(self, node.class.type_params);

        self.emit_class_trailing(&node.class)?;

        Ok(())
    }

    fn emit_var_decl_inner(&mut self, node: &VarDecl) -> Result {
        self.emit_leading_comments_of_span(node.span, false)?;

        self.wr.commit_pending_semi()?;

        srcmap!(self, node, true);

        if self.scope_tracking_enabled() {
            let storage = if matches!(node.kind, VarDeclKind::Var) {
                BindingStorage::Hoisted
            } else {
                BindingStorage::Lexical
            };
            let mut names = vec![];
            for_each_var_decl_binding(node, &mut |name| names.push(name.to_string()));
            for name in names {
                self.add_scope_variable(&name, Some(&name), storage)?;
            }
        }

        if node.declare {
            keyword!(self, "declare");
            space!(self);
        }

        keyword!(self, node.kind.as_str());

        let starts_with_ident = !matches!(
            node.decls.first(),
            Some(VarDeclarator {
                name: Pat::Array(..) | Pat::Rest(..) | Pat::Object(..),
                ..
            })
        );
        if starts_with_ident {
            space!(self);
        } else {
            formatting_space!(self);
        }

        self.emit_list(
            node.span(),
            Some(&node.decls),
            ListFormat::VARIABLE_DECLARATION_LIST,
        )?;

        Ok(())
    }
}

impl crate::codegen::Node for Decl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Decl::Class(n) => emit_node_inner!(emitter, true, n),
            Decl::Fn(n) => emit_node_inner!(emitter, true, n),
            Decl::Var(n) => {
                emitter.emit_var_decl_inner(n)?;
                formatting_semi!(emitter);
                srcmap!(emitter, self, false);
            }
            Decl::Using(n) => emit_node_inner!(emitter, true, n),
            Decl::TsEnum(n) => emit_node_inner!(emitter, true, n),
            Decl::TsInterface(n) => emit_node_inner!(emitter, true, n),
            Decl::TsModule(n) => emit_node_inner!(emitter, true, n),
            Decl::TsTypeAlias(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for ClassDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        let name = self.ident.sym.as_ref();
        emitter.add_scope_variable(name, Some(name), BindingStorage::Lexical)?;
        emitter.emit_class_decl_inner(self, false)?;
        Ok(())
    }
}

impl crate::codegen::Node for UsingDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.is_await {
            keyword!(emitter, "await");
            space!(emitter);
        }

        keyword!(emitter, "using");
        space!(emitter);

        emitter.emit_list(
            self.span,
            Some(&self.decls),
            ListFormat::VARIABLE_DECLARATION_LIST,
        )?;

        Ok(())
    }
}

impl crate::codegen::Node for FnDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.wr.commit_pending_semi()?;

        srcmap!(emitter, self, true);
        let fn_name = self.ident.sym.as_ref();
        emitter.add_scope_variable(fn_name, Some(fn_name), BindingStorage::Hoisted)?;
        emitter.start_scope(
            Some(fn_name),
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

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        if self.function.is_async {
            keyword!(emitter, "async");
            space!(emitter);
        }

        keyword!(emitter, "function");
        if self.function.is_generator {
            punct!(emitter, "*");
            formatting_space!(emitter);
        } else {
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.ident);

        emitter.emit_fn_trailing(&self.function)?;
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for VarDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_var_decl_inner(self)?;
        Ok(())
    }
}

impl crate::codegen::Node for VarDeclarator {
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

        emit_node_inner!(emitter, true, self.name);

        if let Some(ref init) = self.init {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, init);
        }

        Ok(())
    }
}
