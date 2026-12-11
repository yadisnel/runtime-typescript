use crate::ast::*;
use crate::common::{BytePos, SourceMapper, Spanned};

use super::Emitter;
use crate::codegen::text_writer::WriteJs;

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
}

impl crate::codegen::Node for JSXElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;
        emit_node_inner!(emitter, true, self.opening);
        emitter.emit_list(
            self.span(),
            Some(&self.children),
            ListFormat::JSX_ELEMENT_OR_FRAGMENT_CHILDREN,
        )?;
        if let Some(ref closing) = self.closing {
            emit_node_inner!(emitter, true, closing)
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXOpeningElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "<");
        emit_node_inner!(emitter, true, self.name);

        if let Some(type_args) = &self.type_args {
            emit_node_inner!(emitter, true, type_args);
        }

        if !self.attrs.is_empty() {
            space!(emitter);

            emitter.emit_list(
                self.span(),
                Some(&self.attrs),
                ListFormat::JSX_ELEMENT_ATTRIBUTES,
            )?;
        }

        if self.self_closing {
            punct!(emitter, "/");
        }
        punct!(emitter, ">");
        Ok(())
    }
}

impl crate::codegen::Node for JSXElementName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXElementName::Ident(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementName::JSXMemberExpr(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementName::JSXNamespacedName(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXAttr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emit_node_inner!(emitter, true, self.name);

        if let Some(ref value) = self.value {
            punct!(emitter, "=");
            emit_node_inner!(emitter, true, value);
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXAttrValue {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXAttrValue::Str(ref n) => emit_node_inner!(emitter, true, n),
            JSXAttrValue::JSXExprContainer(ref n) => emit_node_inner!(emitter, true, n),
            JSXAttrValue::JSXElement(ref n) => emit_node_inner!(emitter, true, n),
            JSXAttrValue::JSXFragment(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXAttrName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXAttrName::Ident(ref n) => emit_node_inner!(emitter, true, n),
            JSXAttrName::JSXNamespacedName(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXAttrOrSpread {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXAttrOrSpread::JSXAttr(ref n) => emit_node_inner!(emitter, true, n),
            JSXAttrOrSpread::SpreadElement(ref n) => {
                punct!(emitter, "{");
                emit_node_inner!(emitter, true, n);
                punct!(emitter, "}");
            }
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXElementChild {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXElementChild::JSXElement(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementChild::JSXExprContainer(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementChild::JSXFragment(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementChild::JSXSpreadChild(ref n) => emit_node_inner!(emitter, true, n),
            JSXElementChild::JSXText(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXSpreadChild {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "{");
        punct!(emitter, "...");
        emit_node_inner!(emitter, true, self.expr);
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for JSXExprContainer {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "{");
        emitter.emit_trailing_comments_of_pos(self.span.lo + BytePos(1), true, false)?;
        emit_node_inner!(emitter, true, self.expr);
        punct!(emitter, "}");
        Ok(())
    }
}

impl crate::codegen::Node for JSXExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXExpr::Expr(ref n) => emit_node_inner!(emitter, true, n),
            JSXExpr::JSXEmptyExpr(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}

impl crate::codegen::Node for JSXClosingElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "</");
        emit_node_inner!(emitter, true, self.name);
        punct!(emitter, ">");
        Ok(())
    }
}

impl crate::codegen::Node for JSXFragment {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;
        emit_node_inner!(emitter, true, self.opening);

        emitter.emit_list(
            self.span(),
            Some(&self.children),
            ListFormat::JSX_ELEMENT_OR_FRAGMENT_CHILDREN,
        )?;

        emit_node_inner!(emitter, true, self.closing);
        Ok(())
    }
}

impl crate::codegen::Node for JSXOpeningFragment {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "<>");
        Ok(())
    }
}

impl crate::codegen::Node for JSXClosingFragment {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        punct!(emitter, "</>");
        Ok(())
    }
}

impl crate::codegen::Node for JSXNamespacedName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emit_node_inner!(emitter, true, self.ns);
        punct!(emitter, ":");
        emit_node_inner!(emitter, true, self.name);
        Ok(())
    }
}

impl crate::codegen::Node for JSXEmptyExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span, false)?;
        Ok(())
    }
}

impl crate::codegen::Node for JSXText {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_atom(self.span(), &self.raw)?;
        Ok(())
    }
}

impl crate::codegen::Node for JSXMemberExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emit_node_inner!(emitter, true, self.obj);
        punct!(emitter, ".");
        emit_node_inner!(emitter, true, self.prop);
        Ok(())
    }
}

impl crate::codegen::Node for JSXObject {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match *self {
            JSXObject::Ident(ref n) => emit_node_inner!(emitter, true, n),
            JSXObject::JSXMemberExpr(ref n) => emit_node_inner!(emitter, true, n),
        }
        Ok(())
    }
}
