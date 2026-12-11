use crate::ast::*;
use crate::common::Spanned;

use crate::codegen::{ExprPrecedence, util::type_starts_with_lt};

impl crate::codegen::Node for ParamOrTsParamProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ParamOrTsParamProp::Param(n) => emit_node_inner!(emitter, true, n),
            ParamOrTsParamProp::TsParamProp(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for TsArrayType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.elem_type);
        punct!(emitter, "[");
        punct!(emitter, "]");
        Ok(())
    }
}

impl crate::codegen::Node for TsAsExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.expr);

        space!(emitter);
        keyword!(emitter, "as");
        space!(emitter);

        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsSatisfiesExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.expr);

        space!(emitter);
        keyword!(emitter, "satisfies");
        space!(emitter);

        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsCallSignatureDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.type_params);

        punct!(emitter, "(");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        if let Some(type_ann) = &self.type_ann {
            space!(emitter);
            punct!(emitter, ":");
            space!(emitter);

            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsConditionalType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.check_type);
        space!(emitter);

        keyword!(emitter, "extends");
        space!(emitter);

        emit_node_inner!(emitter, true, self.extends_type);
        space!(emitter);
        punct!(emitter, "?");

        space!(emitter);
        emit_node_inner!(emitter, true, self.true_type);
        space!(emitter);

        punct!(emitter, ":");

        space!(emitter);
        emit_node_inner!(emitter, true, self.false_type);
        Ok(())
    }
}

impl crate::codegen::Node for TsConstructSignatureDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "new");
        if let Some(type_params) = &self.type_params {
            space!(emitter);
            emit_node_inner!(emitter, true, type_params);
        }

        punct!(emitter, "(");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsConstructorType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.is_abstract {
            keyword!(emitter, "abstract");
            space!(emitter);
        }

        keyword!(emitter, "new");
        if let Some(type_params) = &self.type_params {
            space!(emitter);
            emit_node_inner!(emitter, true, type_params);
        }

        punct!(emitter, "(");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        formatting_space!(emitter);
        punct!(emitter, "=>");
        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsEntityName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            TsEntityName::TsQualifiedName(n) => {
                emit_node_inner!(emitter, true, n);
            }
            TsEntityName::Ident(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsEnumDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        if self.is_const {
            keyword!(emitter, "const");
            space!(emitter);
        }

        keyword!(emitter, "enum");
        space!(emitter);

        emit_node_inner!(emitter, true, self.id);
        formatting_space!(emitter);

        punct!(emitter, "{");

        emitter.emit_list(self.span, Some(&self.members), ListFormat::ENUM_MEMBERS)?;

        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsEnumMember {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.id);

        if let Some(init) = &self.init {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, init);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsEnumMemberId {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsEnumMemberId::Ident(n) => emit_node_inner!(emitter, true, n),
            TsEnumMemberId::Str(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsExportAssignment {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "export");
        formatting_space!(emitter);
        punct!(emitter, "=");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.expr);
        Ok(())
    }
}

impl crate::codegen::Node for TsExprWithTypeArgs {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.expr);

        emit_node_inner!(emitter, true, self.type_args);
        Ok(())
    }
}

impl crate::codegen::Node for TsExternalModuleRef {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "require");
        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.expr);
        punct!(emitter, ")");
        Ok(())
    }
}

impl crate::codegen::Node for TsFnOrConstructorType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            TsFnOrConstructorType::TsFnType(n) => emit_node_inner!(emitter, true, n),
            TsFnOrConstructorType::TsConstructorType(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsFnParam {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsFnParam::Ident(n) => emit_node_inner!(emitter, true, n),
            TsFnParam::Array(n) => emit_node_inner!(emitter, true, n),
            TsFnParam::Rest(n) => emit_node_inner!(emitter, true, n),
            TsFnParam::Object(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsThisParam {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self.this_span, true);
        keyword!(emitter, "this");

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        srcmap!(emitter, self, false);

        if emitter.comments.is_some() {
            emitter.emit_trailing_comments_of_pos(self.span.hi, true, true)?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for TsFnType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.type_params);

        punct!(emitter, "(");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        formatting_space!(emitter);
        punct!(emitter, "=>");
        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsImportEqualsDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.is_export {
            keyword!(emitter, "export");
            space!(emitter);
        }

        keyword!(emitter, "import");
        space!(emitter);

        if self.is_type_only {
            keyword!(emitter, "type");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.id);

        formatting_space!(emitter);

        punct!(emitter, "=");
        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.module_ref);
        formatting_semi!(emitter);
        Ok(())
    }
}

impl crate::codegen::Node for TsIndexSignature {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.readonly {
            keyword!(emitter, "readonly");
            formatting_space!(emitter);
        }

        punct!(emitter, "[");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, "]");

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsIndexedAccessType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.obj_type);

        punct!(emitter, "[");
        emit_node_inner!(emitter, true, self.index_type);
        punct!(emitter, "]");
        Ok(())
    }
}

impl crate::codegen::Node for TsInferType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "infer");
        space!(emitter);
        emit_node_inner!(emitter, true, self.type_param);
        Ok(())
    }
}

impl crate::codegen::Node for TsInterfaceBody {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "{");

        emitter.emit_list(self.span, Some(&self.body), ListFormat::INTERFACE_MEMBERS)?;

        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsInterfaceDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        keyword!(emitter, "interface");
        space!(emitter);

        emit_node_inner!(emitter, true, self.id);

        if let Some(type_params) = &self.type_params {
            emit_node_inner!(emitter, true, type_params);
        }

        if !self.extends.is_empty() {
            space!(emitter);

            keyword!(emitter, "extends");

            space!(emitter);

            emitter.emit_list(
                self.span,
                Some(&self.extends),
                ListFormat::HERITAGE_CLAUSE_TYPES,
            )?;
        }

        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.body);
        Ok(())
    }
}

impl crate::codegen::Node for TsIntersectionType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_list(
            self.span,
            Some(&self.types),
            ListFormat::INTERSECTION_TYPE_CONSTITUENTS,
        )?;
        Ok(())
    }
}

impl crate::codegen::Node for TsKeywordType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self.kind {
            TsKeywordTypeKind::TsAnyKeyword => keyword!(emitter, self.span, "any"),
            TsKeywordTypeKind::TsUnknownKeyword => keyword!(emitter, self.span, "unknown"),
            TsKeywordTypeKind::TsNumberKeyword => keyword!(emitter, self.span, "number"),
            TsKeywordTypeKind::TsObjectKeyword => keyword!(emitter, self.span, "object"),
            TsKeywordTypeKind::TsBooleanKeyword => keyword!(emitter, self.span, "boolean"),
            TsKeywordTypeKind::TsBigIntKeyword => keyword!(emitter, self.span, "bigint"),
            TsKeywordTypeKind::TsStringKeyword => keyword!(emitter, self.span, "string"),
            TsKeywordTypeKind::TsSymbolKeyword => keyword!(emitter, self.span, "symbol"),
            TsKeywordTypeKind::TsVoidKeyword => keyword!(emitter, self.span, "void"),
            TsKeywordTypeKind::TsUndefinedKeyword => keyword!(emitter, self.span, "undefined"),
            TsKeywordTypeKind::TsNullKeyword => keyword!(emitter, self.span, "null"),
            TsKeywordTypeKind::TsNeverKeyword => keyword!(emitter, self.span, "never"),
            TsKeywordTypeKind::TsIntrinsicKeyword => keyword!(emitter, self.span, "intrinsic"),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsLit {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsLit::BigInt(n) => emit_node_inner!(emitter, true, n),
            TsLit::Number(n) => emit_node_inner!(emitter, true, n),
            TsLit::Str(n) => emit_node_inner!(emitter, true, n),
            TsLit::Bool(n) => emit_node_inner!(emitter, true, n),
            TsLit::Tpl(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsTplLitType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "`");

        for i in 0..(self.quasis.len() + self.types.len()) {
            if i % 2 == 0 {
                emit_node_inner!(emitter, true, self.quasis[i / 2]);
            } else {
                punct!(emitter, "${");
                emit_node_inner!(emitter, true, self.types[i / 2]);
                punct!(emitter, "}");
            }
        }

        punct!(emitter, "`");
        Ok(())
    }
}

impl crate::codegen::Node for TsLitType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.lit);
        Ok(())
    }
}

impl crate::codegen::Node for TsMappedType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "{");
        emitter.wr.write_line()?;
        emitter.wr.increase_indent()?;

        match &self.readonly {
            None => {}
            Some(tpm) => match tpm {
                TruePlusMinus::True => {
                    keyword!(emitter, "readonly");
                    space!(emitter);
                }
                TruePlusMinus::Plus => {
                    punct!(emitter, "+");
                    keyword!(emitter, "readonly");
                    space!(emitter);
                }
                TruePlusMinus::Minus => {
                    punct!(emitter, "-");
                    keyword!(emitter, "readonly");
                    space!(emitter);
                }
            },
        }

        punct!(emitter, "[");

        emit_node_inner!(emitter, true, self.type_param.name);

        if let Some(constraints) = &self.type_param.constraint {
            space!(emitter);
            keyword!(emitter, "in");
            space!(emitter);
            emit_node_inner!(emitter, true, constraints);
        }

        if let Some(default) = &self.type_param.default {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, default);
        }

        if let Some(name_type) = &self.name_type {
            space!(emitter);
            keyword!(emitter, "as");
            space!(emitter);
            emit_node_inner!(emitter, true, name_type);
        }

        punct!(emitter, "]");

        match self.optional {
            None => {}
            Some(tpm) => match tpm {
                TruePlusMinus::True => {
                    punct!(emitter, "?");
                }
                TruePlusMinus::Plus => {
                    punct!(emitter, "+");
                    punct!(emitter, "?");
                }
                TruePlusMinus::Minus => {
                    punct!(emitter, "-");
                    punct!(emitter, "?");
                }
            },
        }

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }

        formatting_semi!(emitter);

        emitter.wr.write_line()?;
        emitter.wr.decrease_indent()?;
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsMethodSignature {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.computed {
            punct!(emitter, "[");
            emit_node_inner!(emitter, true, self.key);
            punct!(emitter, "]");
        } else {
            emit_node_inner!(emitter, true, self.key)
        }

        if self.optional {
            punct!(emitter, "?");
        }

        if let Some(type_params) = &self.type_params {
            emit_node_inner!(emitter, true, type_params);
        }

        punct!(emitter, "(");
        emitter.emit_list(self.span, Some(&self.params), ListFormat::PARAMETERS)?;
        punct!(emitter, ")");

        if let Some(ref type_ann) = self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsModuleBlock {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_list(
            self.span,
            Some(&self.body),
            ListFormat::SOURCE_FILE_STATEMENTS,
        )?;
        emitter.emit_leading_comments_of_span(self.span(), false)?;
        Ok(())
    }
}

impl crate::codegen::Node for TsModuleDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        if self.global {
            keyword!(emitter, "global");
        } else {
            match &self.id {
                // prefer namespace keyword because TS might
                // deprecate the module keyword in this context
                TsModuleName::Ident(_) => keyword!(emitter, "namespace"),
                TsModuleName::Str(_) => keyword!(emitter, "module"),
            }
            space!(emitter);
            emit_node_inner!(emitter, true, self.id);
        }

        if let Some(mut body) = self.body.as_ref() {
            while let TsNamespaceBody::TsNamespaceDecl(decl) = body {
                punct!(emitter, ".");
                emit_node_inner!(emitter, true, decl.id);
                body = &*decl.body;
            }
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, body);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsModuleName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsModuleName::Ident(n) => emit_node_inner!(emitter, true, n),
            TsModuleName::Str(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsModuleRef {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            TsModuleRef::TsEntityName(n) => emit_node_inner!(emitter, true, n),
            TsModuleRef::TsExternalModuleRef(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsNamespaceBody {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "{");
        emitter.wr.increase_indent()?;
        match self {
            TsNamespaceBody::TsModuleBlock(n) => emit_node_inner!(emitter, true, n),
            TsNamespaceBody::TsNamespaceDecl(n) => emit_node_inner!(emitter, true, n),
        }
        emitter.wr.decrease_indent()?;
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsNamespaceDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        keyword!(emitter, "namespace");
        space!(emitter);
        emit_node_inner!(emitter, true, self.id);
        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.body);
        Ok(())
    }
}

impl crate::codegen::Node for TsNamespaceExportDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "export");
        space!(emitter);
        keyword!(emitter, "as");
        space!(emitter);
        keyword!(emitter, "namespace");
        space!(emitter);
        emit_node_inner!(emitter, true, self.id);
        formatting_semi!(emitter);
        Ok(())
    }
}

impl crate::codegen::Node for TsNonNullExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_expr_with_precedence(&self.expr, ExprPrecedence::POSTFIX)?;
        punct!(emitter, "!");
        Ok(())
    }
}

impl crate::codegen::Node for TsOptionalType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.type_ann);
        punct!(emitter, "?");
        Ok(())
    }
}

impl crate::codegen::Node for TsParamProp {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_list(self.span, Some(&self.decorators), ListFormat::DECORATORS)?;

        if let Some(accessibility) = &self.accessibility {
            match accessibility {
                Accessibility::Public => keyword!(emitter, "public"),
                Accessibility::Protected => keyword!(emitter, "protected"),
                Accessibility::Private => keyword!(emitter, "private"),
            }
            space!(emitter);
        }

        if self.is_override {
            keyword!(emitter, "override");
            space!(emitter);
        }

        if self.readonly {
            keyword!(emitter, "readonly");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.param);
        Ok(())
    }
}

impl crate::codegen::Node for TsParamPropParam {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            TsParamPropParam::Ident(n) => emit_node_inner!(emitter, true, n),
            TsParamPropParam::Assign(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsParenthesizedType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.type_ann);
        punct!(emitter, ")");
        Ok(())
    }
}

impl crate::codegen::Node for TsPropertySignature {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.readonly {
            keyword!(emitter, "readonly");
            space!(emitter);
        }

        if self.computed {
            punct!(emitter, "[");
            emit_node_inner!(emitter, true, self.key);
            punct!(emitter, "]");
        } else {
            emit_node_inner!(emitter, true, self.key);
        }

        if self.optional {
            punct!(emitter, "?");
        }

        if let Some(type_ann) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsQualifiedName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.left);
        punct!(emitter, ".");
        emit_node_inner!(emitter, true, self.right);
        Ok(())
    }
}

impl crate::codegen::Node for TsRestType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "...");
        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsThisType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, self.span, "this");
        Ok(())
    }
}

impl crate::codegen::Node for TsThisTypeOrIdent {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self {
            TsThisTypeOrIdent::TsThisType(n) => emit_node_inner!(emitter, true, n),
            TsThisTypeOrIdent::Ident(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsTupleType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "[");
        emitter.emit_list(
            self.span,
            Some(&self.elem_types),
            ListFormat::TUPLE_TYPE_ELEMENTS,
        )?;
        punct!(emitter, "]");
        Ok(())
    }
}

impl crate::codegen::Node for TsTupleElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if let Some(label) = &self.label {
            emit_node_inner!(emitter, true, label);
            punct!(emitter, ":");
            formatting_space!(emitter);
        }

        emit_node_inner!(emitter, true, self.ty);
        Ok(())
    }
}

impl crate::codegen::Node for TsType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsType::TsKeywordType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsThisType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsFnOrConstructorType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTypeRef(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTypeQuery(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTypeLit(n) => emit_node_inner!(emitter, true, n),
            TsType::TsArrayType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTupleType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsOptionalType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsRestType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsUnionOrIntersectionType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsConditionalType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsInferType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsParenthesizedType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTypeOperator(n) => emit_node_inner!(emitter, true, n),
            TsType::TsIndexedAccessType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsMappedType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsLitType(n) => emit_node_inner!(emitter, true, n),
            TsType::TsTypePredicate(n) => emit_node_inner!(emitter, true, n),
            TsType::TsImportType(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsImportType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "import");
        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.arg);
        if let Some(attributes) = &self.attributes {
            punct!(emitter, ",");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, attributes);
        }
        punct!(emitter, ")");

        if let Some(n) = &self.qualifier {
            punct!(emitter, ".");
            emit_node_inner!(emitter, true, n);
        }

        emit_node_inner!(emitter, true, self.type_args);
        Ok(())
    }
}

impl crate::codegen::Node for TsImportCallOptions {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "{");
        if !emitter.cfg.minify {
            emitter.wr.write_line()?;
            emitter.wr.increase_indent()?;
        }

        keyword!(emitter, "with");
        punct!(emitter, ":");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.with);

        if !emitter.cfg.minify {
            emitter.wr.decrease_indent()?;
            emitter.wr.write_line()?;
        }
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeAliasDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.declare {
            keyword!(emitter, "declare");
            space!(emitter);
        }

        keyword!(emitter, "type");

        space!(emitter);

        emit_node_inner!(emitter, true, self.id);
        if let Some(type_params) = &self.type_params {
            emit_node_inner!(emitter, true, type_params);
        }
        formatting_space!(emitter);

        punct!(emitter, "=");

        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.type_ann);

        formatting_semi!(emitter);
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeAnn {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeAssertion {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "<");
        if type_starts_with_lt(&self.type_ann) {
            // Keep the assertion and generic parameter openers from becoming
            // `<<`.
            space!(emitter);
        }
        emit_node_inner!(emitter, true, self.type_ann);
        punct!(emitter, ">");
        emitter.emit_expr_with_precedence(&self.expr, ExprPrecedence::EXPONENTIATION)?;
        Ok(())
    }
}

impl crate::codegen::Node for TsConstAssertion {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.expr);

        space!(emitter);
        keyword!(emitter, "as");
        space!(emitter);
        keyword!(emitter, "const");
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsTypeElement::TsCallSignatureDecl(n) => emit_node_inner!(emitter, true, n),
            TsTypeElement::TsConstructSignatureDecl(n) => emit_node_inner!(emitter, true, n),
            TsTypeElement::TsPropertySignature(n) => emit_node_inner!(emitter, true, n),
            TsTypeElement::TsMethodSignature(n) => emit_node_inner!(emitter, true, n),
            TsTypeElement::TsIndexSignature(n) => emit_node_inner!(emitter, true, n),
            TsTypeElement::TsGetterSignature(n) => {
                emit_node_inner!(emitter, true, n)
            }
            TsTypeElement::TsSetterSignature(n) => {
                emit_node_inner!(emitter, true, n)
            }
        }
        formatting_semi!(emitter);
        Ok(())
    }
}

impl crate::codegen::Node for TsGetterSignature {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        keyword!(emitter, "get");
        space!(emitter);

        if self.computed {
            punct!(emitter, "[");
            emit_node_inner!(emitter, true, self.key);
            punct!(emitter, "]");
        } else {
            emit_node_inner!(emitter, true, self.key)
        }

        punct!(emitter, "(");
        punct!(emitter, ")");

        if let Some(ty) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);

            emit_node_inner!(emitter, true, ty.type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsSetterSignature {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        keyword!(emitter, "set");
        space!(emitter);

        if self.computed {
            punct!(emitter, "[");
            emit_node_inner!(emitter, true, self.key);
            punct!(emitter, "]");
        } else {
            emit_node_inner!(emitter, true, self.key)
        }

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.param);
        punct!(emitter, ")");
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeLit {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        punct!(emitter, "{");
        emitter.emit_list(
            self.span,
            Some(&self.members),
            ListFormat::MULTI_LINE_TYPE_LITERAL_MEMBERS,
        )?;
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeOperator {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match self.op {
            TsTypeOperatorOp::KeyOf => keyword!(emitter, "keyof"),
            TsTypeOperatorOp::Unique => keyword!(emitter, "unique"),
            TsTypeOperatorOp::ReadOnly => keyword!(emitter, "readonly"),
        }
        space!(emitter);
        emit_node_inner!(emitter, true, self.type_ann);
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeParam {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.is_const {
            keyword!(emitter, "const");
            space!(emitter);
        }

        if self.is_in {
            keyword!(emitter, "in");
            space!(emitter);
        }

        if self.is_out {
            keyword!(emitter, "out");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.name);

        if let Some(constraints) = &self.constraint {
            space!(emitter);
            keyword!(emitter, "extends");
            space!(emitter);
            emit_node_inner!(emitter, true, constraints);
        }

        if let Some(default) = &self.default {
            formatting_space!(emitter);
            punct!(emitter, "=");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, default);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeParamDecl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_ts_type_param_decl(self, ListFormat::TYPE_PARAMETERS)
    }
}

impl crate::codegen::Node for TsTypeParamInstantiation {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_ts_type_arguments(self, ListFormat::TYPE_PARAMETERS)
    }
}

impl crate::codegen::Node for TsTypePredicate {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.asserts {
            keyword!(emitter, "asserts");
            space!(emitter);
        }

        emit_node_inner!(emitter, true, self.param_name);

        if let Some(type_ann) = &self.type_ann {
            space!(emitter);
            keyword!(emitter, "is");
            space!(emitter);
            emit_node_inner!(emitter, true, type_ann);
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeQuery {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, "typeof");
        space!(emitter);
        emit_node_inner!(emitter, true, self.expr_name);
        emit_node_inner!(emitter, true, self.type_args);
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeQueryExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsTypeQueryExpr::TsEntityName(n) => emit_node_inner!(emitter, true, n),
            TsTypeQueryExpr::Import(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsTypeRef {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emit_node_inner!(emitter, true, self.type_name);

        if let Some(n) = &self.type_params {
            emitter.emit_ts_type_arguments(n, ListFormat::TYPE_ARGUMENTS)?;
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsUnionOrIntersectionType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            TsUnionOrIntersectionType::TsUnionType(n) => emit_node_inner!(emitter, true, n),
            TsUnionOrIntersectionType::TsIntersectionType(n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for TsUnionType {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_list(
            self.span,
            Some(&self.types),
            ListFormat::UNION_TYPE_CONSTITUENTS,
        )?;
        Ok(())
    }
}

impl crate::codegen::Node for TsInstantiation {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.emit_expr_with_precedence(&self.expr, ExprPrecedence::POSTFIX)?;

        emit_node_inner!(emitter, true, self.type_args);
        Ok(())
    }
}
