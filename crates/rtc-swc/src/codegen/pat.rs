use crate::ast::*;
use crate::common::Spanned;

use crate::codegen::util::EndsWithTypeScriptToken;

impl crate::codegen::Node for Param {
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

        emit_node_inner!(emitter, true, self.pat);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for Pat {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Pat::Array(n) => emit_node_inner!(emitter, true, n),
            Pat::Assign(n) => emit_node_inner!(emitter, true, n),
            Pat::Expr(n) => emit_node_inner!(emitter, true, n),
            Pat::Ident(n) => emit_node_inner!(emitter, true, n),
            Pat::Object(n) => emit_node_inner!(emitter, true, n),
            Pat::Rest(n) => emit_node_inner!(emitter, true, n),
            Pat::Invalid(n) => emit_node_inner!(emitter, true, n),
        }

        if emitter.comments.is_some() {
            emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for RestPat {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, self.dot3_token, "...");
        emit_node_inner!(emitter, true, self.arg);

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        Ok(())
    }
}

impl crate::codegen::Node for PropOrSpread {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            PropOrSpread::Prop(n) => emit_node_inner!(emitter, true, n),
            PropOrSpread::Spread(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for SpreadElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        if emitter.comments.is_some() {
            emitter.emit_leading_comments_of_span(self.span(), false)?;
        }

        srcmap!(emitter, self, true);

        punct!(emitter, "...");
        emit_node_inner!(emitter, true, self.expr);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for AssignTarget {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            AssignTarget::Simple(n) => emit_node_inner!(emitter, true, n),
            AssignTarget::Pat(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for SimpleAssignTarget {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            SimpleAssignTarget::Ident(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::Member(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::Invalid(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::SuperProp(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::Paren(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::OptChain(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::TsAs(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::TsNonNull(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::TsSatisfies(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::TsTypeAssertion(n) => emit_node_inner!(emitter, true, n),
            SimpleAssignTarget::TsInstantiation(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for AssignTargetPat {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            AssignTargetPat::Array(n) => emit_node_inner!(emitter, true, n),
            AssignTargetPat::Object(n) => emit_node_inner!(emitter, true, n),
            AssignTargetPat::Invalid(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for ArrayPat {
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

        punct!(emitter, "[");

        let mut format = ListFormat::ARRAY_BINDING_PATTERN_ELEMENTS;

        if let Some(None) = self.elems.last() {
            format |= ListFormat::FORCE_TRAILING_COMMA;
        }

        emitter.emit_list(self.span(), Some(&self.elems), format)?;
        punct!(emitter, "]");
        if self.optional {
            punct!(emitter, "?");
        }

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for AssignPat {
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

        emit_node_inner!(emitter, true, self.left);
        if emitter.cfg.minify && self.left.trailing_token().is_some() {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }
        punct!(emitter, "=");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.right);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ObjectPat {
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

        emitter.emit_list(
            self.span(),
            Some(&self.props),
            ListFormat::OBJECT_BINDING_PATTERN_ELEMENTS | ListFormat::CAN_SKIP_TRAILING_COMMA,
        )?;

        punct!(emitter, "}");

        if self.optional {
            punct!(emitter, "?");
        }

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ObjectPatProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ObjectPatProp::KeyValue(node) => emit_node_inner!(emitter, true, node),
            ObjectPatProp::Assign(node) => emit_node_inner!(emitter, true, node),
            ObjectPatProp::Rest(node) => emit_node_inner!(emitter, true, node),
        }

        Ok(())
    }
}

impl crate::codegen::Node for KeyValuePatProp {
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
        punct!(emitter, ":");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.value);

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for AssignPatProp {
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
        if let Some(value) = &self.value {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, value);
        }

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ForHead {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ForHead::Pat(n) => emit_node_inner!(emitter, true, n),
            ForHead::VarDecl(n) => emit_node_inner!(emitter, true, n),
            ForHead::UsingDecl(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}
