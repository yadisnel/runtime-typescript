use crate::ast::*;
use crate::common::{DUMMY_SP, Spanned};

use crate::codegen::{
    ListFormat, is_empty_comments,
    scope_helpers::for_each_param_binding,
    text_writer::{BindingStorage, ScopeKind},
};

impl crate::codegen::Node for ObjectLit {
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

        punct!(emitter, "{");

        let emit_new_line = !emitter.cfg.minify
            && !(self.props.is_empty() && is_empty_comments(&self.span(), &emitter.comments));

        if emit_new_line {
            emitter.wr.write_line()?;
        }

        let mut list_format =
            ListFormat::OBJECT_LITERAL_EXPRESSION_PROPERTIES | ListFormat::CAN_SKIP_TRAILING_COMMA;

        if !emit_new_line {
            list_format -= ListFormat::MULTI_LINE | ListFormat::INDENTED;
        }

        emitter.emit_list(self.span(), Some(&self.props), list_format)?;

        if emit_new_line {
            emitter.wr.write_line()?;
        }

        srcmap!(emitter, self, false, true);
        punct!(emitter, "}");

        Ok(())
    }
}

impl crate::codegen::Node for Prop {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Prop::Shorthand(n) => emit_node_inner!(emitter, true, n),
            Prop::KeyValue(n) => emit_node_inner!(emitter, true, n),
            Prop::Assign(n) => emit_node_inner!(emitter, true, n),
            Prop::Getter(n) => emit_node_inner!(emitter, true, n),
            Prop::Setter(n) => emit_node_inner!(emitter, true, n),
            Prop::Method(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for KeyValueProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;
        let key_span = self.key.span();
        let value_span = self.value.span();
        if !key_span.is_dummy() {
            emitter.wr.add_srcmap(key_span.lo)?;
        }
        emit_node_inner!(emitter, true, self.key);
        if !key_span.is_dummy() && value_span.is_dummy() {
            emitter.wr.add_srcmap(key_span.hi)?;
        }
        punct!(emitter, ":");
        formatting_space!(emitter);
        if key_span.is_dummy() && !value_span.is_dummy() {
            emitter.wr.add_srcmap(value_span.lo)?;
        }
        emit_node_inner!(emitter, true, self.value);

        Ok(())
    }
}

impl crate::codegen::Node for AssignProp {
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

        emit_node_inner!(emitter, true, self.key);
        punct!(emitter, "=");
        emit_node_inner!(emitter, true, self.value);

        Ok(())
    }
}

impl crate::codegen::Node for GetterProp {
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

        keyword!(emitter, "get");

        let starts_with_alpha_num = !matches!(self.key, PropName::Str(_) | PropName::Computed(_));
        if starts_with_alpha_num {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }
        emit_node_inner!(emitter, true, self.key);
        formatting_space!(emitter);
        emitter.emit_fn_trailing(&self.function)?;
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for SetterProp {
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

        keyword!(emitter, "set");

        let starts_with_alpha_num = !matches!(self.key, PropName::Str(_) | PropName::Computed(_));

        if starts_with_alpha_num {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }

        emit_node_inner!(emitter, true, self.key);
        formatting_space!(emitter);

        if let Some(type_params) = &self.function.type_params {
            emit_node_inner!(emitter, true, type_params);
        }

        emitter.emit_fn_params(&self.function)?;

        if let Some(return_type) = &self.function.return_type {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, return_type);
        }

        if let Some(body) = &self.function.body {
            emit_node_inner!(emitter, true, body);
        } else {
            semi!(emitter);
        }
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for MethodProp {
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

        if self.function.is_async {
            keyword!(emitter, "async");
            space!(emitter);
        }

        if self.function.is_generator {
            punct!(emitter, "*");
        }

        emit_node_inner!(emitter, true, self.key);
        formatting_space!(emitter);
        // TODO
        emitter.emit_fn_trailing(&self.function)?;
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for PropName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            PropName::Ident(ident) => {
                // TODO: Use write_symbol when ident is a symbol.
                emitter.emit_leading_comments_of_span(ident.span, false)?;

                // Source map
                emitter.wr.commit_pending_semi()?;

                srcmap!(emitter, ident, true);

                if emitter.cfg.ascii_only {
                    if emitter.wr.can_ignore_invalid_unicodes() {
                        emitter.wr.write_symbol(
                            DUMMY_SP,
                            &crate::codegen::get_ascii_only_ident(
                                &ident.sym,
                                true,
                                emitter.cfg.target,
                            ),
                        )?;
                    } else {
                        emitter.wr.write_symbol(
                            DUMMY_SP,
                            &crate::codegen::get_ascii_only_ident(
                                &crate::codegen::handle_invalid_unicodes(&ident.sym),
                                true,
                                emitter.cfg.target,
                            ),
                        )?;
                    }
                } else {
                    emit_node_inner!(emitter, true, ident);
                }
            }
            PropName::Str(n) => emit_node_inner!(emitter, true, n),
            PropName::Num(n) => emit_node_inner!(emitter, true, n),
            PropName::BigInt(n) => emit_node_inner!(emitter, true, n),
            PropName::Computed(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for ComputedPropName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        srcmap!(emitter, self, true);

        punct!(emitter, "[");
        emit_node_inner!(emitter, true, self.expr);
        punct!(emitter, "]");

        srcmap!(emitter, self, false);

        Ok(())
    }
}
