use crate::ast::*;
use crate::common::Spanned;

use crate::codegen::{
    scope_helpers::for_each_pat_binding,
    text_writer::{BindingStorage, ScopeKind},
    util::{EndsWithAlphaNum, StartsWithAlphaNum},
};

impl crate::codegen::Node for Stmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Stmt::Expr(e) => emit_node_inner!(emitter, true, e),
            Stmt::Block(e) => {
                emit_node_inner!(emitter, true, e);
                return Ok(());
            }
            Stmt::Empty(e) => emit_node_inner!(emitter, true, e),
            Stmt::Debugger(e) => emit_node_inner!(emitter, true, e),
            Stmt::With(e) => emit_node_inner!(emitter, true, e),
            Stmt::Return(e) => emit_node_inner!(emitter, true, e),
            Stmt::Labeled(e) => emit_node_inner!(emitter, true, e),
            Stmt::Break(e) => emit_node_inner!(emitter, true, e),
            Stmt::Continue(e) => emit_node_inner!(emitter, true, e),
            Stmt::If(e) => emit_node_inner!(emitter, true, e),
            Stmt::Switch(e) => emit_node_inner!(emitter, true, e),
            Stmt::Throw(e) => emit_node_inner!(emitter, true, e),
            Stmt::Try(e) => emit_node_inner!(emitter, true, e),
            Stmt::While(e) => emit_node_inner!(emitter, true, e),
            Stmt::DoWhile(e) => emit_node_inner!(emitter, true, e),
            Stmt::For(e) => emit_node_inner!(emitter, true, e),
            Stmt::ForIn(e) => emit_node_inner!(emitter, true, e),
            Stmt::ForOf(e) => emit_node_inner!(emitter, true, e),
            Stmt::Decl(Decl::Var(e)) => {
                emit_node_inner!(emitter, true, e);
                semi!(emitter);
            }
            Stmt::Decl(e @ Decl::Using(..)) => {
                emit_node_inner!(emitter, true, e);
                semi!(emitter);
            }
            Stmt::Decl(e) => emit_node_inner!(emitter, true, e),
        }
        if emitter.comments.is_some() {
            emitter.emit_trailing_comments_of_pos(self.span().hi(), true, true)?;
        }

        if !emitter.cfg.minify {
            emitter.wr.write_line()?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for EmptyStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        emitter.wr.write_punct(None, ";", false)?;

        Ok(())
    }
}

impl crate::codegen::Node for BlockStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_block_stmt_inner(self, false)?;

        Ok(())
    }
}

impl crate::codegen::Node for FunctionBody {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_function_body_inner(self, false)?;

        Ok(())
    }
}

impl crate::codegen::Node for ExprStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span, false)?;

        emitter.emit_trailing_comments_of_pos_with(self.span.hi, true, |emitter| {
            emit_node_inner!(emitter, true, self.expr);

            semi!(emitter);

            Ok(())
        })?;

        Ok(())
    }
}

impl crate::codegen::Node for DebuggerStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        keyword!(emitter, self.span, "debugger");
        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for WithStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "with");
        formatting_space!(emitter);

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.obj);
        punct!(emitter, ")");

        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for ReturnStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span, false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "return");

        if let Some(arg) = self.arg.as_deref() {
            let need_paren = self
                .arg
                .as_deref()
                .map(|expr| emitter.has_leading_comment(expr))
                .unwrap_or(false);
            if need_paren {
                punct!(emitter, "(");
            } else if arg.starts_with_alpha_num() {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }

            emit_node_inner!(emitter, true, arg);
            if need_paren {
                punct!(emitter, ")");
            }
        }

        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for LabeledStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emit_node_inner!(emitter, true, self.label);

        // TODO: Comment
        punct!(emitter, ":");
        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for SwitchStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "switch");

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.discriminant);
        punct!(emitter, ")");

        punct!(emitter, "{");
        emitter.emit_list(
            self.span(),
            Some(&self.cases),
            ListFormat::CASE_BLOCK_CLAUSES,
        )?;

        srcmap!(emitter, self, false, true);
        punct!(emitter, "}");

        Ok(())
    }
}

impl crate::codegen::Node for CatchClause {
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
        emitter.start_scope(None, ScopeKind::Catch, false, false, Some(self.span()))?;

        keyword!(emitter, "catch");

        formatting_space!(emitter);

        if let Some(param) = &self.param {
            if emitter.scope_tracking_enabled() {
                let mut names = vec![];
                for_each_pat_binding(param, &mut |name| names.push(name.to_string()));
                for name in names {
                    emitter.add_scope_variable(&name, Some(&name), BindingStorage::Lexical)?;
                }
            }

            punct!(emitter, "(");
            emit_node_inner!(emitter, true, param);
            punct!(emitter, ")");
        }

        formatting_space!(emitter);

        emit_node_inner!(emitter, true, self.body);
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for SwitchCase {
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

        if let Some(ref test) = self.test {
            keyword!(emitter, "case");

            let starts_with_alpha_num = test.starts_with_alpha_num();

            if starts_with_alpha_num {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }

            emit_node_inner!(emitter, true, test);
        } else {
            keyword!(emitter, "default");
        }

        let emit_as_single_stmt = self.cons.len() == 1 && {
            // treat synthesized nodes as located on the same line for emit
            // purposes
            self.is_synthesized()
                || self.cons[0].is_synthesized()
                || emitter
                    .cm
                    .is_on_same_line(self.span().lo(), self.cons[0].span().lo())
        };

        let mut format = ListFormat::CASE_OR_DEFAULT_CLAUSE_STATEMENTS;
        if emit_as_single_stmt {
            punct!(emitter, ":");
            space!(emitter);
            format &= !(ListFormat::MULTI_LINE | ListFormat::INDENTED);
        } else {
            punct!(emitter, ":");
        }
        emitter.emit_list(self.span(), Some(&self.cons), format)?;

        Ok(())
    }
}

impl crate::codegen::Node for ThrowStmt {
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

        keyword!(emitter, "throw");

        {
            let need_paren = emitter.has_leading_comment(&self.arg);
            if need_paren {
                punct!(emitter, "(");
            } else if self.arg.starts_with_alpha_num() {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }

            emit_node_inner!(emitter, true, self.arg);
            if need_paren {
                punct!(emitter, ")");
            }
        }
        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for TryStmt {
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

        keyword!(emitter, "try");

        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.block);

        if let Some(ref catch) = self.handler {
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, catch);
        }

        if let Some(ref finally) = self.finalizer {
            formatting_space!(emitter);
            keyword!(emitter, "finally");
            // space!(emitter);
            emit_node_inner!(emitter, true, finally);
        }

        Ok(())
    }
}

impl crate::codegen::Node for WhileStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "while");

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.test);
        punct!(emitter, ")");

        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for DoWhileStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "do");
        if self.body.starts_with_alpha_num() {
            space!(emitter);
        } else {
            formatting_space!(emitter)
        }
        emit_node_inner!(emitter, true, self.body);

        keyword!(emitter, "while");

        formatting_space!(emitter);

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.test);
        punct!(emitter, ")");

        if emitter.cfg.target <= EsVersion::Es5 {
            semi!(emitter);
        }

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ForStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "for");

        punct!(emitter, "(");
        opt!(emitter, self.init);
        emitter.wr.write_punct(None, ";", false)?;
        opt_leading_space!(emitter, self.test);
        emitter.wr.write_punct(None, ";", false)?;
        opt_leading_space!(emitter, self.update);
        punct!(emitter, ")");

        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for ForInStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "for");

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.left);

        if self.left.ends_with_alpha_num() {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }
        keyword!(emitter, "in");

        {
            let starts_with_alpha_num = self.right.starts_with_alpha_num();

            if starts_with_alpha_num {
                space!(emitter);
            } else {
                formatting_space!(emitter)
            }
            emit_node_inner!(emitter, true, self.right);
        }

        punct!(emitter, ")");

        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for ForOfStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "for");

        if self.is_await {
            space!(emitter);
            keyword!(emitter, "await");
        }
        formatting_space!(emitter);
        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.left);
        if self.left.ends_with_alpha_num() {
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }
        keyword!(emitter, "of");

        {
            let starts_with_alpha_num = self.right.starts_with_alpha_num();

            if starts_with_alpha_num {
                space!(emitter);
            } else {
                formatting_space!(emitter)
            }
            emit_node_inner!(emitter, true, self.right);
        }
        punct!(emitter, ")");
        emit_node_inner!(emitter, true, self.body);

        Ok(())
    }
}

impl crate::codegen::Node for BreakStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "break");

        if let Some(ref label) = self.label {
            space!(emitter);
            emit_node_inner!(emitter, true, label);
        }

        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for ContinueStmt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        srcmap!(emitter, self, true);

        keyword!(emitter, "continue");

        if let Some(ref label) = self.label {
            space!(emitter);
            emit_node_inner!(emitter, true, label);
        }

        semi!(emitter);

        Ok(())
    }
}

impl crate::codegen::Node for IfStmt {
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

        keyword!(emitter, "if");

        formatting_space!(emitter);
        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.test);
        punct!(emitter, ")");
        formatting_space!(emitter);

        let is_cons_block = matches!(*self.cons, Stmt::Block(..));

        emit_node_inner!(emitter, true, self.cons);

        if let Some(ref alt) = self.alt {
            if is_cons_block {
                formatting_space!(emitter);
            }
            keyword!(emitter, "else");
            if alt.starts_with_alpha_num() {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }
            emit_node_inner!(emitter, true, alt);
        }

        Ok(())
    }
}

impl crate::codegen::Node for ModuleExportName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ModuleExportName::Ident(ident) => emit_node_inner!(emitter, true, ident),
            ModuleExportName::Str(s) => emit_node_inner!(emitter, true, s),
        }

        Ok(())
    }
}

impl crate::codegen::Node for VarDeclOrExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            VarDeclOrExpr::Expr(node) => emit_node_inner!(emitter, true, node),
            VarDeclOrExpr::VarDecl(node) => emit_node_inner!(emitter, true, node),
        }

        Ok(())
    }
}
