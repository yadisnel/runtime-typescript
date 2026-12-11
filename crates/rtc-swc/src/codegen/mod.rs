use crate::macros::BitFlags;
use std::{borrow::Cow, fmt::Write, io, ops::Deref, str};

use crate::ast::*;
use crate::atoms::Atom;
use crate::common::{
    BytePos, DUMMY_SP, SourceMap, SourceMapper, Span, Spanned,
    comments::{CommentKind, Comments},
    sync::Lrc,
};

pub use self::config::Config;
use self::{
    text_writer::{BindingStorage, ScopeKind, WriteJs},
    util::StartsWithAlphaNum,
};
use crate::codegen::{
    scope_helpers::{for_each_param_binding, for_each_pat_binding},
    util::{
        EndsWithAlphaNum, EndsWithTypeScriptToken, TrailingToken, leading_regex, starts_with_lt,
        starts_with_regex, type_starts_with_lt,
    },
};

#[macro_use]
pub mod macros;
mod class;
mod comments;
mod config;
mod decl;
mod expr;
mod jsx;
mod lit;
mod module_decls;
pub mod number;
mod object;
mod pat;
mod scope_helpers;
mod stmt;
mod template;
pub mod text_writer;
mod typescript;
pub mod util;

pub type Result = io::Result<()>;

/// Generate a code from a syntax node using default options.
pub fn to_code_default(
    cm: Lrc<SourceMap>,
    comments: Option<&dyn Comments>,
    node: &impl Node,
) -> String {
    let mut buf = std::vec::Vec::new();
    {
        let mut emitter = Emitter {
            cfg: Default::default(),
            cm: cm.clone(),
            comments,
            wr: text_writer::JsWriter::new(cm, "\n", &mut buf, None),
        };
        node.emit_with(&mut emitter).unwrap();
    }

    String::from_utf8(buf).expect("codegen generated non-utf8 output")
}

/// Generate a code from a syntax node using default options.
pub fn to_code_with_comments(comments: Option<&dyn Comments>, node: &impl Node) -> String {
    to_code_default(Default::default(), comments, node)
}

/// Generate a code from a syntax node using default options.
pub fn to_code(node: &impl Node) -> String {
    to_code_with_comments(None, node)
}

pub trait Node: Spanned {
    fn emit_with<W, S>(&self, e: &mut Emitter<'_, W, S>) -> Result
    where
        W: WriteJs,
        S: SourceMapper + SourceMapperExt;
}
impl<N: Node> Node for Box<N> {
    #[inline]
    fn emit_with<W, S>(&self, e: &mut Emitter<'_, W, S>) -> Result
    where
        W: WriteJs,
        S: SourceMapper + SourceMapperExt,
    {
        (**self).emit_with(e)
    }
}
impl<N: Node> Node for &N {
    #[inline]
    fn emit_with<W, S>(&self, e: &mut Emitter<'_, W, S>) -> Result
    where
        W: WriteJs,
        S: SourceMapper + SourceMapperExt,
    {
        (**self).emit_with(e)
    }
}

pub struct Emitter<'a, W, S: SourceMapper>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    pub cfg: config::Config,
    pub cm: Lrc<S>,
    pub comments: Option<&'a dyn Comments>,
    pub wr: W,
}

/// The minimum precedence required by an expression's parent.
///
/// Most expressions are already parenthesized by the fixer, but non-finite
/// numeric literals can expand into division expressions while being emitted.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ExprPrecedence(u8);

impl ExprPrecedence {
    const EXPONENTIATION: Self = Self(11);
    const LOWEST: Self = Self(0);
    const MULTIPLICATIVE: Self = Self(10);
    const POSTFIX: Self = Self(13);
    const PREFIX: Self = Self(12);

    #[inline]
    fn for_binary_left(op: BinaryOp) -> Self {
        if op == op!("**") {
            // Exponentiation cannot have an unparenthesized unary expression on
            // the left-hand side.
            Self::PREFIX
        } else {
            Self(op.precedence() - 1)
        }
    }

    #[inline]
    fn for_binary_right(op: BinaryOp) -> Self {
        if op == op!("**") {
            Self::MULTIPLICATIVE
        } else {
            Self(op.precedence())
        }
    }
}

enum CowStr<'a> {
    Borrowed(&'a str),
    Owned(String),
}

impl Deref for CowStr<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            CowStr::Borrowed(s) => s,
            CowStr::Owned(s) => s.as_str(),
        }
    }
}

/// The ranges of `raw` that the regular expression `(\\(?:n|x0[aA]|u000[aA]|u\{0*[aA]\}|\n)|\n)|\\.` of SWC captures
/// in its first group, matched left to right: an escaped line feed or a line feed. Other escapes are consumed too,
/// so an escaped backslash cannot start a newline.
fn newline_escapes(raw: &str) -> Vec<(usize, usize)> {
    let bytes = raw.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            let rest = &raw[i + 1..];
            let escape = if rest.starts_with('n') || rest.starts_with('\n') {
                Some(1)
            } else if rest.starts_with("x0a") || rest.starts_with("x0A") {
                Some(3)
            } else if rest.starts_with("u000a") || rest.starts_with("u000A") {
                Some(5)
            } else if let Some(braced) = rest.strip_prefix("u{") {
                let zeros = braced.len() - braced.trim_start_matches('0').len();
                let tail = &braced[zeros..];
                (tail.starts_with("a}") || tail.starts_with("A}")).then_some(2 + zeros + 2)
            } else {
                None
            };
            if let Some(len) = escape {
                found.push((i, i + 1 + len));
                i += 1 + len;
            } else {
                // `\\.`: a backslash and the character after it, unless that is a line feed or the end.
                i += 1 + rest
                    .chars()
                    .next()
                    .filter(|&c| c != '\n')
                    .map_or(0, char::len_utf8);
            }
        } else if bytes[i] == b'\n' {
            found.push((i, i + 1));
            i += 1;
        } else {
            i += raw[i..].chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    pub fn emit_program(&mut self, node: &Program) -> Result {
        node.emit_with(self)
    }

    pub fn emit_module(&mut self, node: &Module) -> Result {
        node.emit_with(self)
    }

    pub fn emit_script(&mut self, node: &Script) -> Result {
        node.emit_with(self)
    }

    /// Emits an expression with the precedence required by its parent.
    ///
    /// This only changes non-finite numeric literals. All other expressions
    /// continue through their existing emitters.
    #[inline]
    fn emit_expr_with_precedence(&mut self, expr: &Expr, precedence: ExprPrecedence) -> Result {
        if let Expr::Lit(Lit::Num(num)) = expr
            && !num.value.is_finite()
        {
            self.emit_num_lit_expr(num, precedence, false)?;

            if self.comments.is_some() {
                self.emit_trailing_comments_of_pos(expr.span().hi, true, true)?;
            }

            return Ok(());
        }

        expr.emit_with(self)
    }

    /// Returns whether an expression starts with an alphanumeric token after
    /// applying code-generation-only rewrites.
    #[inline]
    fn expr_starts_with_alpha_num_after_codegen(
        &self,
        expr: &Expr,
        precedence: ExprPrecedence,
    ) -> bool {
        match expr {
            Expr::Lit(Lit::Num(num)) if !num.value.is_finite() => {
                self.non_finite_expr_starts_with_alpha_num(num, precedence)
            }
            _ => expr.starts_with_alpha_num(),
        }
    }

    #[inline(always)]
    fn scope_tracking_enabled(&self) -> bool {
        self.wr.has_scope_tracking()
    }

    #[inline(always)]
    fn start_scope(
        &mut self,
        name: Option<&str>,
        kind: ScopeKind,
        is_stack_frame: bool,
        is_hidden: bool,
        original_span: Option<Span>,
    ) -> Result {
        if self.scope_tracking_enabled() {
            self.wr
                .start_scope(name, kind, is_stack_frame, is_hidden, original_span)?;
        }

        Ok(())
    }

    #[inline(always)]
    fn end_scope(&mut self) -> Result {
        if self.scope_tracking_enabled() {
            self.wr.end_scope()?;
        }

        Ok(())
    }

    #[inline(always)]
    fn add_scope_variable(
        &mut self,
        name: &str,
        expression: Option<&str>,
        storage: BindingStorage,
    ) -> Result {
        if self.scope_tracking_enabled() {
            self.wr.add_scope_variable(name, expression, storage)?;
        }

        Ok(())
    }

    fn emit_new(&mut self, node: &NewExpr, should_ignore_empty_args: bool) -> Result {
        self.wr.commit_pending_semi()?;

        self.emit_leading_comments_of_span(node.span(), false)?;

        srcmap!(self, node, true);

        keyword!(self, "new");

        let starts_with_alpha_num =
            self.expr_starts_with_alpha_num_after_codegen(&node.callee, ExprPrecedence::POSTFIX);

        if starts_with_alpha_num {
            space!(self);
        } else {
            formatting_space!(self);
        }
        let args = node.args.as_deref().unwrap_or_default();
        // A caller that passes `should_ignore_empty_args: false` prints this
        // expression where `new F` without `()` would change the meaning, such
        // as a callee, so `()` is printed even if the AST has no argument list.
        //
        // A generic constructor needs `()` to keep its type arguments
        // distinct from following relational, shift, or unary operators.
        let emits_args = !should_ignore_empty_args
            || (node.args.is_some()
                && !(self.cfg.minify && args.is_empty() && node.type_args.is_none()));

        match &*node.callee {
            // In `new new F()(x)`, `x` is passed to the constructed value, but
            // in `new new F(x)`, `x` is passed to `F`.
            Expr::New(callee) if emits_args => {
                self.emit_new(callee, false)?;
            }
            _ => self.emit_expr_with_precedence(&node.callee, ExprPrecedence::POSTFIX)?,
        }

        if let Some(type_args) = &node.type_args {
            emit!(self, type_args);
        }

        if emits_args {
            self.emit_arguments(node.span(), args, ListFormat::NEW_EXPRESSION_ARGUMENTS)?;
        }

        // srcmap!(self, node, false);

        // if it's false, it means it doesn't come from emit_expr,
        // we need to compensate that
        if !should_ignore_empty_args && self.comments.is_some() {
            self.emit_trailing_comments_of_pos(node.span().hi, true, true)?;
        }

        Ok(())
    }

    fn emit_template_for_tagged_template(&mut self, node: &Tpl) -> Result {
        debug_assert!(node.quasis.len() == node.exprs.len() + 1);

        self.emit_leading_comments_of_span(node.span(), false)?;

        srcmap!(self, node, true);

        punct!(self, "`");

        for i in 0..(node.quasis.len() + node.exprs.len()) {
            if i % 2 == 0 {
                self.emit_template_element_for_tagged_template(&node.quasis[i / 2])?;
            } else {
                punct!(self, "${");
                emit!(self, node.exprs[i / 2]);
                punct!(self, "}");
            }
        }

        punct!(self, "`");

        srcmap!(self, node, false);

        Ok(())
    }

    fn emit_atom(&mut self, span: Span, value: &Atom) -> Result {
        self.wr.write_str_lit(span, value)?;

        Ok(())
    }

    /// Prints operator and right node of a binary expression.
    #[inline(never)]
    fn emit_bin_expr_trailing(&mut self, node: &BinExpr) -> Result {
        // let indent_before_op = needs_indention(node, &node.left, node.op);
        // let indent_after_op = needs_indention(node, node.op, &node.right);
        let is_kwd_op = matches!(node.op, op!("in") | op!("instanceof"));

        let need_pre_space = if self.cfg.minify {
            if is_kwd_op {
                node.left.ends_with_alpha_num()
            } else if matches!(node.op, op!("==") | op!("===")) {
                // Keep postfix `!` and type argument `>` from becoming `!=` or
                // `>=`.
                node.left.trailing_token().is_some()
            } else if matches!(node.op, op!(">") | op!(">>") | op!(">>>") | op!(">=")) {
                // Inspect the suffix only when the operator can merge with it.
                // space is mandatory to avoid outputting -->
                match *node.left {
                    Expr::Update(UpdateExpr {
                        prefix: false, op, ..
                    }) => op == op!("--"),
                    _ => matches!(
                        node.left.trailing_token(),
                        Some(TrailingToken::TypeArgumentClose)
                    ),
                }
            } else {
                false
            }
        } else {
            is_kwd_op || matches!(*node.left, Expr::Update(UpdateExpr { prefix: false, .. }))
        };
        if need_pre_space {
            space!(self);
        } else {
            formatting_space!(self);
        }
        operator!(self, node.op.as_str());

        let need_post_space = if self.cfg.minify {
            if is_kwd_op {
                node.right.starts_with_alpha_num()
            } else if node.op == op!("/") {
                let span = node.right.span();

                // A leading comment or a regular expression literal right after
                // `/` would start a comment.
                span.is_pure()
                    || self
                        .comments
                        .is_some_and(|comments| comments.has_leading(span.lo))
                    || starts_with_regex(&node.right)
            } else if self.cfg.inline_script
                && matches!(node.op, op!("<") | op!("<<"))
                && leading_regex(&node.right).is_some_and(|regex| {
                    regex
                        .exp
                        .as_bytes()
                        .get(..6)
                        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"script"))
                })
            {
                // The operator and the opening slash must not form `</script`.
                true
            } else {
                require_space_before_rhs(&node.right, &node.op)
            }
        } else {
            is_kwd_op
                || matches!(
                    *node.right,
                    Expr::Unary(..) | Expr::Update(UpdateExpr { prefix: true, .. })
                )
        };
        if need_post_space {
            space!(self);
        } else {
            formatting_space!(self);
        }
        self.emit_expr_with_precedence(&node.right, ExprPrecedence::for_binary_right(node.op))?;

        Ok(())
    }

    /// Emits a type parameter declaration with the caller's comma rules.
    fn emit_ts_type_param_decl(&mut self, node: &TsTypeParamDecl, format: ListFormat) -> Result {
        self.emit_leading_comments_of_span(node.span(), false)?;
        punct!(self, "<");
        self.emit_list(node.span, Some(&node.params), format)?;
        punct!(self, ">");
        Ok(())
    }

    /// Keep adjacent type argument and generic function openers from becoming
    /// `<<`.
    #[inline]
    fn emit_ts_type_arguments(
        &mut self,
        node: &TsTypeParamInstantiation,
        format: ListFormat,
    ) -> Result {
        punct!(self, "<");
        if node
            .params
            .first()
            .is_some_and(|ty| type_starts_with_lt(ty))
        {
            space!(self);
        }
        self.emit_list(node.span, Some(&node.params), format)?;
        punct!(self, ">");
        Ok(())
    }

    fn emit_fn_params(&mut self, node: &Function) -> Result {
        punct!(self, "(");
        if let Some(this_param) = &node.this_param {
            emit!(self, this_param);
            if !node.params.is_empty() {
                punct!(self, ",");
                formatting_space!(self);
            }
        }
        self.emit_list(
            node.span,
            Some(&node.params),
            ListFormat::COMMA_LIST_ELEMENTS,
        )?;
        punct!(self, ")");

        Ok(())
    }

    /// prints `(b){}` from `function a(b){}`
    fn emit_fn_trailing(&mut self, node: &Function) -> Result {
        if let Some(type_params) = &node.type_params {
            emit!(self, type_params);
        }

        self.emit_fn_params(node)?;

        if let Some(ty) = &node.return_type {
            punct!(self, ":");
            formatting_space!(self);
            emit!(self, ty);
        }

        if let Some(body) = &node.body {
            formatting_space!(self);
            self.emit_function_body_inner(body, true)?;
        } else {
            semi!(self);
        }

        Ok(())

        // srcmap!(emitter,node, false);
    }

    fn emit_template_element_for_tagged_template(&mut self, node: &TplElement) -> Result {
        srcmap!(self, node, true);

        self.wr.write_str_lit(DUMMY_SP, &node.raw)?;

        srcmap!(self, node, false);

        Ok(())
    }

    /// Emits a parenthesized argument list, batching an empty pair without
    /// invoking the list printer.
    #[inline]
    fn emit_arguments(
        &mut self,
        parent_node: Span,
        nodes: &[ExprOrSpread],
        format: ListFormat,
    ) -> Result {
        if nodes.is_empty() {
            // The opening parenthesis commits pending semicolons for the pair.
            self.wr.write_punct(None, "()", true)?;
            return Ok(());
        }

        punct!(self, "(");
        self.emit_list(parent_node, Some(nodes), format)?;
        punct!(self, ")");
        Ok(())
    }

    fn emit_ident_like(&mut self, span: Span, sym: &Atom, optional: bool) -> Result {
        // TODO: Use write_symbol when ident is a symbol.
        self.emit_leading_comments_of_span(span, false)?;

        // Source map
        self.wr.commit_pending_semi()?;

        srcmap!(self, span, true);
        // TODO: span

        if self.cfg.ascii_only {
            if self.wr.can_ignore_invalid_unicodes() {
                self.wr
                    .write_symbol(DUMMY_SP, &get_ascii_only_ident(sym, false, self.cfg.target))?;
            } else {
                self.wr.write_symbol(
                    DUMMY_SP,
                    &get_ascii_only_ident(&handle_invalid_unicodes(sym), false, self.cfg.target),
                )?;
            }
        } else if self.wr.can_ignore_invalid_unicodes() {
            self.wr.write_symbol(DUMMY_SP, sym)?;
        } else {
            self.wr
                .write_symbol(DUMMY_SP, &handle_invalid_unicodes(sym))?;
        }

        if optional {
            punct!(self, "?");
        }

        // Call emitList directly since it could be an array of
        // TypeParameterDeclarations _or_ type arguments

        // emitList(node, node.typeArguments, ListFormat::TYPE_PARAMETERS);

        Ok(())
    }

    fn emit_list<N: Node>(
        &mut self,
        parent_node: Span,
        children: Option<&[N]>,
        format: ListFormat,
    ) -> Result {
        self.emit_list5(
            parent_node,
            children,
            format,
            0,
            children.map(|c| c.len()).unwrap_or(0),
        )
    }

    /// This method exists to reduce compile time.
    #[inline(never)]
    fn emit_first_of_list5(
        &mut self,
        parent_node: Span,
        children: Option<usize>,
        format: ListFormat,
        start: usize,
        count: usize,
    ) -> Option<Result> {
        if children.is_none() && format.contains(ListFormat::OPTIONAL_IF_UNDEFINED) {
            return Some(Ok(()));
        }

        let is_empty = children.is_none() || start > children.unwrap() || count == 0;
        if is_empty && format.contains(ListFormat::OPTIONAL_IF_EMPTY) {
            return Some(Ok(()));
        }

        if format.contains(ListFormat::BRACKETS_MASK) {
            if let Err(err) = self.wr.write_punct(
                None,
                format.opening_bracket(),
                format.opening_bracket_requires_semi_commit(),
            ) {
                return Some(Err(err));
            }

            if is_empty
                && let Err(err) = self.emit_trailing_comments_of_pos(
                    {
                        // TODO: children.lo()

                        parent_node.lo()
                    },
                    true,
                    false,
                )
            {
                return Some(Err(err));
            }
        }

        None
    }

    /// This method exists to reduce compile time.
    #[inline(never)]
    fn emit_pre_child_for_list5(
        &mut self,
        parent_node: Span,
        format: ListFormat,
        previous_sibling: Option<Span>,
        child: Span,
        should_decrease_indent_after_emit: &mut bool,
        should_emit_intervening_comments: &mut bool,
    ) -> Result {
        // Write the delimiter if this is not the first node.
        if let Some(previous_sibling) = previous_sibling {
            // i.e
            //      function commentedParameters(
            //          /* Parameter a */
            //          a
            // /* End of parameter a */
            // -> this comment isn't considered to be trailing comment of
            // parameter "a" due to newline ,
            if format.contains(ListFormat::DELIMITERS_MASK)
                && previous_sibling.hi != parent_node.hi()
                && self.comments.is_some()
            {
                self.emit_leading_comments(previous_sibling.hi(), true)?;
            }

            self.write_delim(format)?;

            // Write either a line terminator or whitespace to separate the
            // elements.

            if self.cm.should_write_separating_line_terminator(
                Some(previous_sibling),
                Some(child),
                format,
            ) {
                // If a synthesized node in a single-line list starts on a new
                // line, we should increase the indent.
                if (format & (ListFormat::LINES_MASK | ListFormat::INDENTED))
                    == ListFormat::SINGLE_LINE
                    && !self.cfg.minify
                {
                    self.wr.increase_indent()?;
                    *should_decrease_indent_after_emit = true;
                }

                if !self.cfg.minify {
                    self.wr.write_line()?;
                }
                *should_emit_intervening_comments = false;
            } else if format.contains(ListFormat::SPACE_BETWEEN_SIBLINGS) {
                formatting_space!(self);
            }
        }

        Ok(())
    }

    /// This method exists to reduce compile time.
    #[inline(never)]
    fn emit_list_finisher_of_list5(
        &mut self,
        parent_node: Span,
        format: ListFormat,
        previous_sibling: Option<Span>,
        last_child: Option<Span>,
    ) -> Result {
        // Write a trailing comma, if requested.
        let has_trailing_comma = format.contains(ListFormat::FORCE_TRAILING_COMMA)
            || format.contains(ListFormat::ALLOW_TRAILING_COMMA) && {
                if parent_node.is_dummy() {
                    false
                } else {
                    match self.cm.span_to_snippet(parent_node) {
                        Ok(snippet) => {
                            if snippet.len() < 3 {
                                false
                            } else {
                                let last_char = snippet.chars().last().unwrap();
                                snippet[..snippet.len() - last_char.len_utf8()]
                                    .trim()
                                    .ends_with(',')
                            }
                        }
                        _ => false,
                    }
                }
            };

        if has_trailing_comma
            && format.contains(ListFormat::COMMA_DELIMITED)
            && (!self.cfg.minify || !format.contains(ListFormat::CAN_SKIP_TRAILING_COMMA))
        {
            punct!(self, ",");
            formatting_space!(self);
        }

        {
            // Emit any trailing comment of the last element in the list
            // i.e
            //       var array = [...
            //          2
            //          /* end of element 2 */
            //       ];

            let emit_trailing_comments = {
                // TODO:
                //
                // !(getEmitFlags(previousSibling).
                // contains(EmitFlags::NoTrailingComments))

                true
            };

            if let Some(previous_sibling) = previous_sibling
                && format.contains(ListFormat::DELIMITERS_MASK)
                && previous_sibling.hi() != parent_node.hi()
                && emit_trailing_comments
                && self.comments.is_some()
            {
                self.emit_leading_comments(previous_sibling.hi(), true)?;
            }
        }

        // Decrease the indent, if requested.
        if format.contains(ListFormat::INDENTED) && !self.cfg.minify {
            self.wr.decrease_indent()?;
        }

        // Write the closing line terminator or closing whitespace.
        if self
            .cm
            .should_write_closing_line_terminator(parent_node, last_child, format)
        {
            if !self.cfg.minify {
                self.wr.write_line()?;
            }
        } else if format.contains(ListFormat::SPACE_BETWEEN_BRACES) && !self.cfg.minify {
            self.wr.write_space()?;
        }

        Ok(())
    }

    /// This method exists to reduce compile time.
    #[inline(never)]
    fn emit_last_of_list5(
        &mut self,
        parent_node: Span,
        is_empty: bool,
        format: ListFormat,
        _start: usize,
        _count: usize,
    ) -> Result {
        if format.contains(ListFormat::BRACKETS_MASK) {
            if is_empty {
                self.emit_leading_comments(
                    {
                        //TODO: children.hi()

                        parent_node.hi()
                    },
                    true,
                )?; // Emit leading comments within empty lists
            }
            // Closing brackets never require committing pending semi
            self.wr.write_punct(None, format.closing_bracket(), false)?;
        }

        Ok(())
    }

    fn emit_list5<N: Node>(
        &mut self,
        parent_node: Span,
        children: Option<&[N]>,
        format: ListFormat,
        start: usize,
        count: usize,
    ) -> Result {
        if let Some(result) =
            self.emit_first_of_list5(parent_node, children.map(|v| v.len()), format, start, count)
        {
            return result;
        }

        let is_empty = children.is_none() || start > children.unwrap().len() || count == 0;

        if is_empty {
            // Write a line terminator if the parent node was multi-line

            if format.contains(ListFormat::MULTI_LINE) {
                if !self.cfg.minify {
                    self.wr.write_line()?;
                }
            } else if format.contains(ListFormat::SPACE_BETWEEN_BRACES)
                && !(format.contains(ListFormat::NO_SPACE_IF_EMPTY))
                && !self.cfg.minify
            {
                self.wr.write_space()?;
            }
        } else {
            let children = children.unwrap();

            // Write the opening line terminator or leading whitespace.
            let may_emit_intervening_comments =
                !format.intersects(ListFormat::NO_INTERVENING_COMMENTS);
            let mut should_emit_intervening_comments = may_emit_intervening_comments;
            if self.cm.should_write_leading_line_terminator(
                parent_node,
                children.first().map(|v| v.span()),
                format,
            ) {
                if !self.cfg.minify {
                    self.wr.write_line()?;
                }
                should_emit_intervening_comments = false;
            } else if format.contains(ListFormat::SPACE_BETWEEN_BRACES) && !self.cfg.minify {
                self.wr.write_space()?;
            }

            // Increase the indent, if requested.
            if format.contains(ListFormat::INDENTED) && !self.cfg.minify {
                self.wr.increase_indent()?;
            }

            // Emit each child.
            let mut previous_sibling: Option<Span> = None;
            let mut should_decrease_indent_after_emit = false;
            for i in 0..count {
                let child = &children[start + i];

                self.emit_pre_child_for_list5(
                    parent_node,
                    format,
                    previous_sibling,
                    child.span(),
                    &mut should_decrease_indent_after_emit,
                    &mut should_emit_intervening_comments,
                )?;

                child.emit_with(self)?;

                // Emit this child.
                if should_emit_intervening_comments {
                    if self.comments.is_some() {
                        let comment_range = child.comment_range();
                        self.emit_trailing_comments_of_pos(comment_range.hi(), false, true)?;
                    }
                } else {
                    should_emit_intervening_comments = may_emit_intervening_comments;
                }

                if should_decrease_indent_after_emit {
                    self.wr.decrease_indent()?;
                    should_decrease_indent_after_emit = false;
                }

                previous_sibling = Some(child.span());
            }

            self.emit_list_finisher_of_list5(
                parent_node,
                format,
                previous_sibling,
                children.last().map(|v| v.span()),
            )?;
        }

        // self.handlers.onAfterEmitNodeArray(children);

        self.emit_last_of_list5(parent_node, is_empty, format, start, count)?;
        Ok(())
    }
}

/// Statements
impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    fn emit_block_stmt_inner(&mut self, node: &BlockStmt, skip_first_src_map: bool) -> Result {
        self.emit_leading_comments_of_span(node.span(), false)?;

        self.start_scope(None, ScopeKind::Block, false, false, Some(node.span))?;
        self.emit_braced_stmts(node.span, &node.stmts, skip_first_src_map)?;
        self.end_scope()?;

        Ok(())
    }

    fn emit_function_body_inner(
        &mut self,
        node: &FunctionBody,
        skip_first_src_map: bool,
    ) -> Result {
        self.emit_leading_comments_of_span(node.span(), false)?;
        self.emit_braced_stmts(node.span, &node.stmts, skip_first_src_map)
    }

    fn emit_braced_stmts(
        &mut self,
        span: Span,
        stmts: &[Stmt],
        skip_first_src_map: bool,
    ) -> Result {
        if !skip_first_src_map {
            srcmap!(self, span, true);
        }
        punct!(self, "{");

        let emit_new_line =
            !self.cfg.minify && !(stmts.is_empty() && is_empty_comments(&span, &self.comments));

        let mut list_format = ListFormat::MULTI_LINE_BLOCK_STATEMENTS;

        if !emit_new_line {
            list_format -= ListFormat::MULTI_LINE | ListFormat::INDENTED;
        }

        self.emit_list(span, Some(stmts), list_format)?;

        self.emit_leading_comments_of_span(span, true)?;

        // A block from the parser ends with `}` after all of its statements,
        // so `span.hi - 1` is its `}`. Some passes create a block that reuses
        // the span of a statement in it: `fixer` wraps an `if` consequent or a
        // function declaration, and the minifier creates a fake block that
        // can also hold statements before and after that statement. Then
        // `span.hi - 1` is a byte of that statement, and it can point into a
        // multi-byte char. Map `}` of those blocks to `span.hi`, which is
        // always a char boundary.
        //
        // This is a heuristic on spans only. Statements with dummy spans give
        // no information, so a block that holds only those is treated as a
        // parsed one. Transforms often fill parsed blocks with such
        // statements, so this keeps their `}` exact. The cost is that a
        // synthesized block whose own statements were all replaced by ones
        // with dummy spans (for example, a minifier fake block whose original
        // statement was dropped) still maps `}` to `span.hi - 1`. A parsed
        // block that receives a statement moved from later in the file is
        // treated as synthesized, so its `}` maps one char after the source
        // `}`.
        //
        // The scan is skipped when no source map is generated, because
        // `add_srcmap` does nothing then.
        let ends_after_stmts = !self.wr.care_about_srcmap()
            || !stmts.iter().any(|stmt| {
                let stmt = stmt.span();
                !stmt.is_dummy() && stmt.hi >= span.hi
            });
        if ends_after_stmts {
            srcmap!(self, span, false, true);
        } else {
            srcmap!(self, span, false);
        }
        punct!(self, "}");

        Ok(())
    }

    fn has_trailing_comment(&self, span: Span) -> bool {
        if let Some(cmt) = self.comments {
            let hi = span.hi;

            if cmt.has_trailing(hi) {
                return true;
            }
        }

        false
    }

    fn simple_assign_target_has_leading_comment(&self, arg: &SimpleAssignTarget) -> bool {
        match arg {
            SimpleAssignTarget::Ident(i) => {
                span_has_leading_comment(self.comments.as_ref().unwrap(), i.span)
            }
            SimpleAssignTarget::Member(m) => self.has_leading_comment(&m.obj),

            SimpleAssignTarget::SuperProp(m) => {
                span_has_leading_comment(self.comments.as_ref().unwrap(), m.span)
            }

            _ => false,
        }
    }

    fn has_leading_comment(&self, arg: &Expr) -> bool {
        let cmt = if let Some(cmt) = self.comments {
            if span_has_leading_comment(cmt, arg.span()) {
                return true;
            }

            cmt
        } else {
            return false;
        };

        match arg {
            Expr::Call(c) => {
                let has_leading = match &c.callee {
                    Callee::Super(callee) => span_has_leading_comment(cmt, callee.span),
                    Callee::Import(callee) => span_has_leading_comment(cmt, callee.span),
                    Callee::Expr(callee) => self.has_leading_comment(callee),
                };

                if has_leading {
                    return true;
                }
            }

            Expr::Member(m) if self.has_leading_comment(&m.obj) => {
                return true;
            }

            Expr::SuperProp(m) if span_has_leading_comment(cmt, m.span) => {
                return true;
            }

            Expr::Bin(e) if self.has_leading_comment(&e.left) => {
                return true;
            }

            Expr::Cond(e) if self.has_leading_comment(&e.test) => {
                return true;
            }

            Expr::Seq(e) => {
                if let Some(e) = e.exprs.first()
                    && self.has_leading_comment(e)
                {
                    return true;
                }
            }

            Expr::Assign(e) => {
                let lo = e.span.lo;

                if cmt.has_leading(lo) {
                    return true;
                }

                let has_leading = match &e.left {
                    AssignTarget::Simple(e) => self.simple_assign_target_has_leading_comment(e),

                    AssignTarget::Pat(p) => match p {
                        AssignTargetPat::Array(a) => span_has_leading_comment(cmt, a.span),
                        AssignTargetPat::Object(o) => span_has_leading_comment(cmt, o.span),
                        AssignTargetPat::Invalid(..) => false,
                    },
                };

                if has_leading {
                    return true;
                }
            }

            Expr::OptChain(e) => match &*e.base {
                OptChainBase::Member(m) => {
                    if self.has_leading_comment(&m.obj) {
                        return true;
                    }
                }
                OptChainBase::Call(c) => {
                    if self.has_leading_comment(&c.callee) {
                        return true;
                    }
                }
            },

            _ => {}
        }

        false
    }
}

impl<W, S: SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    fn write_delim(&mut self, f: ListFormat) -> Result {
        match f & ListFormat::DELIMITERS_MASK {
            ListFormat::NONE => {}
            // Delimiters (`,`, `|`, `&`) never require committing pending semi
            ListFormat::COMMA_DELIMITED => self.wr.write_punct(None, ",", false)?,
            ListFormat::BAR_DELIMITED => {
                if !self.cfg.minify {
                    self.wr.write_space()?;
                }
                self.wr.write_punct(None, "|", false)?;
            }
            ListFormat::AMPERSAND_DELIMITED => {
                if !self.cfg.minify {
                    self.wr.write_space()?;
                }
                self.wr.write_punct(None, "&", false)?;
            }
            _ => unreachable!(),
        }

        Ok(())
    }
}

/// In some cases, we need to emit a space between the operator and the operand.
/// One obvious case is when the operator is an identifier, like delete or
/// typeof. We also need to do this for plus and minus expressions in certain
/// cases. Specifically, consider the following two cases (parens are just for
/// clarity of exposition, and not part of the source code):
///
///  (+(+1))
///  (+(++1))
///
/// We need to emit a space in both cases. In the first case, the absence of a
/// space will make the resulting expression a prefix increment operation. And
/// in the second, it will make the resulting expression a prefix increment
/// whose operand is a plus expression - (++(+x)) The same is true of minus of
/// course.
fn should_emit_whitespace_before_operand(node: &UnaryExpr) -> bool {
    match *node {
        UnaryExpr {
            op: op!("void"), ..
        }
        | UnaryExpr {
            op: op!("typeof"), ..
        }
        | UnaryExpr {
            op: op!("delete"), ..
        } => return node.arg.starts_with_alpha_num(),
        _ => {}
    }

    match &*node.arg {
        Expr::Update(UpdateExpr {
            op: op!("++"),
            prefix: true,
            ..
        })
        | Expr::Unary(UnaryExpr {
            op: op!(unary, "+"),
            ..
        }) if node.op == op!(unary, "+") => true,
        Expr::Update(UpdateExpr {
            op: op!("--"),
            prefix: true,
            ..
        })
        | Expr::Unary(UnaryExpr {
            op: op!(unary, "-"),
            ..
        }) if node.op == op!(unary, "-") => true,

        Expr::Lit(Lit::Num(v)) if v.value.is_sign_negative() && node.op == op!(unary, "-") => true,

        _ => false,
    }
}

impl<N> Node for Option<N>
where
    N: Node,
{
    fn emit_with<W, S>(&self, e: &mut Emitter<'_, W, S>) -> Result
    where
        W: WriteJs,
        S: SourceMapper + SourceMapperExt,
    {
        match *self {
            Some(ref n) => n.emit_with(e),
            None => Ok(()),
        }
    }
}

fn get_template_element_from_raw(
    s: &str,
    ascii_only: bool,
    reduce_escaped_newline: bool,
) -> String {
    let mut buf = String::with_capacity(s.len());
    let mut iter = s.chars().peekable();
    let mut null_escape_end = None;

    while let Some(c) = iter.next() {
        let unescape = match c {
            '\\' => match iter.next() {
                Some(c) => match c {
                    'n' => {
                        if reduce_escaped_newline {
                            Some('\n')
                        } else {
                            buf.push('\\');
                            buf.push('n');

                            None
                        }
                    }
                    't' => Some('\t'),
                    'x' | 'u' => match if c == 'x' {
                        template::decode_hex_escape(&mut iter)
                    } else {
                        template::decode_unicode_escape(&mut iter, ascii_only)
                    } {
                        Some(c @ ('\\' | '`')) => {
                            // Decoded delimiters must not become template
                            // syntax or escapes.
                            buf.push('\\');
                            Some(c)
                        }
                        Some('\n') if !reduce_escaped_newline => {
                            buf.push_str("\\n");
                            None
                        }
                        Some(c) => Some(c),
                        None => {
                            buf.push('\\');
                            buf.push(c);
                            None
                        }
                    },
                    // Source - https://github.com/eslint/eslint/blob/main/lib/rules/no-useless-escape.js
                    '\u{2028}' | '\u{2029}' => None,
                    '0' => Some('\0'),
                    '\\' | 'r' | 'v' | 'b' | 'f' | '\r' | '\n' | '`' | '1'..='7' => {
                        buf.push('\\');
                        buf.push(c);

                        None
                    }
                    _ => Some(c),
                },
                None => Some('\\'),
            },
            _ => Some(c),
        };

        match unescape {
            Some('{') if buf.ends_with('$') => {
                // Adjacent decoded characters must not introduce an
                // interpolation.
                buf.push_str("\\{");
            }
            Some('\x00') => {
                buf.push_str("\\0");
                null_escape_end = Some(buf.len());
            }
            Some(c @ '0'..='9') if null_escape_end == Some(buf.len()) => {
                // Decide after decoding the next character: an escaped digit or
                // a removed line continuation can otherwise turn \0 into an
                // octal escape.
                buf.truncate(buf.len() - 2);
                buf.push_str("\\x00");
                buf.push(c);
            }
            // Octal doesn't supported in template literals, except in tagged
            // templates, but we don't use this for tagged templates, they are
            // printing as is
            Some('\u{0008}') => buf.push_str("\\b"),
            Some('\u{000c}') => buf.push_str("\\f"),
            Some('\n') => buf.push('\n'),
            // A decoded carriage return must not be normalized to a line feed.
            Some('\r') => buf.push_str("\\r"),
            Some('\u{000b}') => buf.push_str("\\v"),
            Some('\t') => buf.push('\t'),
            Some(c @ '\x01'..='\x1f') => {
                let _ = write!(buf, "\\x{:02x}", c as u8);
            }
            // Print `"` and `'` without quotes
            Some(c @ '\x20'..='\x7e') => {
                buf.push(c);
            }
            Some(c @ '\u{7f}'..='\u{ff}') => {
                let _ = write!(buf, "\\x{:x}", c as u8);
            }
            Some('\u{2028}') => {
                buf.push_str("\\u2028");
            }
            Some('\u{2029}') => {
                buf.push_str("\\u2029");
            }
            Some('\u{FEFF}') => {
                buf.push_str("\\uFEFF");
            }
            Some(c) => {
                if !ascii_only || c.is_ascii() {
                    buf.push(c);
                } else {
                    buf.extend(
                        c.escape_unicode().map(
                            |c| {
                                if c == 'u' { c } else { c.to_ascii_uppercase() }
                            },
                        ),
                    );
                }
            }
            None => {}
        }
    }

    buf
}

fn get_ascii_only_ident(sym: &str, may_need_quote: bool, target: EsVersion) -> CowStr<'_> {
    if sym.is_ascii() {
        return CowStr::Borrowed(sym);
    }

    let mut first = true;
    let mut buf = String::with_capacity(sym.len() + 8);
    let mut iter = sym.chars().peekable();
    let mut need_quote = false;

    while let Some(c) = iter.next() {
        match c {
            '\x00' => {
                if may_need_quote {
                    need_quote = true;
                    let _ = write!(buf, "\\x00");
                } else {
                    let _ = write!(buf, "\\u0000");
                }
            }
            '\u{0008}' => buf.push_str("\\b"),
            '\u{000c}' => buf.push_str("\\f"),
            '\n' => buf.push_str("\\n"),
            '\r' => buf.push_str("\\r"),
            '\u{000b}' => buf.push_str("\\v"),
            '\t' => buf.push('\t'),
            '\\' => {
                let next = iter.peek();

                match next {
                    // TODO fix me - workaround for surrogate pairs
                    Some('u') => {
                        let mut inner_iter = iter.clone();

                        inner_iter.next();

                        let mut is_curly = false;
                        let mut next = inner_iter.peek();

                        if next == Some(&'{') {
                            is_curly = true;

                            inner_iter.next();
                            next = inner_iter.peek();
                        }

                        if let Some(c @ 'D' | c @ 'd') = next {
                            let mut inner_buf = String::new();

                            inner_buf.push('\\');
                            inner_buf.push('u');

                            if is_curly {
                                inner_buf.push('{');
                            }

                            inner_buf.push(*c);

                            inner_iter.next();

                            let mut is_valid = true;

                            for _ in 0..3 {
                                let c = inner_iter.next();

                                match c {
                                    Some('0'..='9') | Some('a'..='f') | Some('A'..='F') => {
                                        inner_buf.push(c.unwrap());
                                    }
                                    _ => {
                                        is_valid = false;

                                        break;
                                    }
                                }
                            }

                            if is_curly {
                                inner_buf.push('}');
                            }

                            if is_valid {
                                buf.push_str(&inner_buf);

                                let end = if is_curly { 7 } else { 5 };

                                for _ in 0..end {
                                    iter.next();
                                }
                            }
                        } else {
                            buf.push_str("\\\\");
                        }
                    }
                    _ => {
                        buf.push_str("\\\\");
                    }
                }
            }
            '\'' => {
                buf.push('\'');
            }
            '"' => {
                buf.push('"');
            }
            '\x01'..='\x0f' if !first => {
                if may_need_quote {
                    need_quote = true;
                    let _ = write!(buf, "\\x{:x}", c as u8);
                } else {
                    let _ = write!(buf, "\\u00{:x}", c as u8);
                }
            }
            '\x10'..='\x1f' if !first => {
                if may_need_quote {
                    need_quote = true;
                    let _ = write!(buf, "\\x{:x}", c as u8);
                } else {
                    let _ = write!(buf, "\\u00{:x}", c as u8);
                }
            }
            '\x20'..='\x7e' => {
                buf.push(c);
            }
            '\u{7f}'..='\u{ff}' => {
                if may_need_quote {
                    need_quote = true;
                    let _ = write!(buf, "\\x{:x}", c as u8);
                } else {
                    let _ = write!(buf, "\\u00{:x}", c as u8);
                }
            }
            '\u{2028}' => {
                buf.push_str("\\u2028");
            }
            '\u{2029}' => {
                buf.push_str("\\u2029");
            }
            '\u{FEFF}' => {
                buf.push_str("\\uFEFF");
            }
            _ => {
                if c.is_ascii() {
                    buf.push(c);
                } else if c > '\u{FFFF}' {
                    // if we've got this far the char isn't reserved and if the
                    // callee has specified we should output unicode for
                    // non-ascii chars then we have to make sure we output
                    // unicode that is safe for the target Es5 does not support
                    // code point escapes and so surrograte formula must be used
                    if target <= EsVersion::Es5 {
                        // https://mathiasbynens.be/notes/javascript-encoding#surrogate-formulae
                        let h = ((c as u32 - 0x10000) / 0x400) + 0xd800;
                        let l = (c as u32 - 0x10000) % 0x400 + 0xdc00;

                        let _ = write!(buf, r#""\u{h:04X}\u{l:04X}""#);
                    } else {
                        let _ = write!(buf, "\\u{{{:04X}}}", c as u32);
                    }
                } else {
                    let _ = write!(buf, "\\u{:04X}", c as u16);
                }
            }
        }
        first = false;
    }

    if need_quote {
        CowStr::Owned(format!("\"{}\"", buf))
    } else {
        CowStr::Owned(buf)
    }
}

fn handle_invalid_unicodes(s: &str) -> Cow<'_, str> {
    if !s.contains("\\\0") {
        return Cow::Borrowed(s);
    }

    Cow::Owned(s.replace("\\\0", "\\"))
}

fn require_space_before_rhs(mut rhs: &Expr, op: &BinaryOp) -> bool {
    // A word token cannot merge with a symbolic operator.
    if matches!(rhs, Expr::Ident(..)) {
        return false;
    }

    // Only these operators can merge with an expression's first token. Avoid
    // walking the left edge when the operator already provides a boundary.
    if !matches!(*op, op!(bin, "+") | op!(bin, "-") | op!("<") | op!("<<")) {
        return false;
    }

    while let Expr::Bin(BinExpr { left, .. }) = rhs {
        rhs = left;
    }

    // `<` followed by a type assertion or JSX would become a shift operator.
    if *op == op!("<") && starts_with_lt(rhs) {
        return true;
    }

    match rhs {
        Expr::Lit(Lit::Num(v)) if v.value.is_sign_negative() && *op == op!(bin, "-") => true,

        Expr::Update(UpdateExpr {
            prefix: true,
            op: update,
            ..
        }) => matches!(
            (op, update),
            (op!(bin, "-"), op!("--")) | (op!(bin, "+"), op!("++"))
        ),

        // space is mandatory to avoid outputting <!--
        Expr::Unary(UnaryExpr {
            op: op!("!"), arg, ..
        }) if *op == op!("<") || *op == op!("<<") => {
            matches!(&**arg, Expr::Update(UpdateExpr { op: op!("--"), .. }))
        }

        Expr::Unary(UnaryExpr { op: unary, .. }) => matches!(
            (op, unary),
            (op!(bin, "-"), op!(unary, "-")) | (op!(bin, "+"), op!(unary, "+"))
        ),

        _ => false,
    }
}

fn is_empty_comments(span: &Span, comments: &Option<&dyn Comments>) -> bool {
    span.is_dummy() || comments.is_none_or(|c| !c.has_leading(span.span_hi() - BytePos(1)))
}

fn span_has_leading_comment(cmt: &dyn Comments, span: Span) -> bool {
    let lo = span.lo;

    if lo.is_dummy() {
        return false;
    }

    // see #415
    if let Some(cmt) = cmt.get_leading(lo)
        && cmt.iter().any(|cmt| {
            cmt.kind == CommentKind::Line
                || cmt
                    .text
                    .chars()
                    // https://tc39.es/ecma262/#table-line-terminator-code-points
                    .any(|c| c == '\n' || c == '\r' || c == '\u{2028}' || c == '\u{2029}')
        })
    {
        return true;
    }

    false
}

impl crate::codegen::Node for Program {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Program::Module(m) => emit_node_inner!(emitter, true, m),
            Program::Script(s) => emit_node_inner!(emitter, true, s),
            // TODO: reenable once experimental_metadata breaking change is merged
            // _ => unreachable!(),
        }

        Ok(())
    }
}

impl crate::codegen::Node for Module {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        let should_skip_leading_comments = self.body.iter().any(|s| s.span().lo == self.span.lo);

        emitter.start_scope(None, ScopeKind::Module, false, false, Some(self.span))?;

        if !should_skip_leading_comments {
            emitter.emit_leading_comments_of_span(self.span(), false)?;
        }

        if self.body.is_empty() {
            srcmap!(emitter, self, true);
        }

        if let Some(ref shebang) = self.shebang {
            punct!(emitter, "#!");
            emitter.wr.write_str_lit(DUMMY_SP, shebang)?;
            emitter.wr.write_line()?;
        }
        for stmt in &self.body {
            emit_node_inner!(emitter, true, stmt);
        }

        emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;
        if !emitter.cfg.omit_last_semi {
            emitter.wr.commit_pending_semi()?;
        }
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for Script {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        let should_skip_leading_comments = self.body.iter().any(|s| s.span().lo == self.span.lo);

        emitter.start_scope(None, ScopeKind::Global, false, false, Some(self.span))?;

        if !should_skip_leading_comments {
            emitter.emit_leading_comments_of_span(self.span(), false)?;
        }

        if self.body.is_empty() {
            srcmap!(emitter, self, true);
        }

        if let Some(ref shebang) = self.shebang {
            punct!(emitter, "#!");
            emitter.wr.write_str_lit(DUMMY_SP, shebang)?;
            emitter.wr.write_line()?;
        }
        for stmt in &self.body {
            emit_node_inner!(emitter, true, stmt);
        }

        emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;
        if !emitter.cfg.omit_last_semi {
            emitter.wr.commit_pending_semi()?;
        }
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for ModuleItem {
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
            ModuleItem::Stmt(stmt) => emit_node_inner!(emitter, true, stmt),
            ModuleItem::ModuleDecl(decl) => emit_node_inner!(emitter, true, decl),
        }
        emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;

        Ok(())
    }
}

impl crate::codegen::Node for Callee {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Callee::Expr(e) => {
                if let Expr::New(new) = &**e {
                    emitter.emit_new(new, false)?;
                } else {
                    emitter.emit_expr_with_precedence(e, ExprPrecedence::POSTFIX)?;
                }
            }
            Callee::Super(n) => emit_node_inner!(emitter, true, n),
            Callee::Import(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for Super {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        keyword!(emitter, self.span, "super");

        Ok(())
    }
}

impl crate::codegen::Node for Import {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        keyword!(emitter, self.span, "import");
        match self.phase {
            ImportPhase::Source => {
                punct!(emitter, ".");
                keyword!(emitter, "source")
            }
            ImportPhase::Defer => {
                punct!(emitter, ".");
                keyword!(emitter, "defer")
            }
            _ => {}
        }

        Ok(())
    }
}

impl crate::codegen::Node for Expr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            Expr::Array(n) => emit_node_inner!(emitter, true, n),
            Expr::Arrow(n) => emit_node_inner!(emitter, true, n),
            Expr::Assign(n) => emit_node_inner!(emitter, true, n),
            Expr::Await(n) => emit_node_inner!(emitter, true, n),
            Expr::Bin(n) => emit_node_inner!(emitter, true, n),
            Expr::Call(n) => emit_node_inner!(emitter, true, n),
            Expr::Class(n) => emit_node_inner!(emitter, true, n),
            Expr::Cond(n) => emit_node_inner!(emitter, true, n),
            Expr::Fn(n) => emit_node_inner!(emitter, true, n),
            Expr::Ident(n) => emit_node_inner!(emitter, true, n),
            Expr::Lit(n) => emit_node_inner!(emitter, true, n),
            Expr::Member(n) => emit_node_inner!(emitter, true, n),
            Expr::SuperProp(n) => emit_node_inner!(emitter, true, n),
            Expr::MetaProp(n) => emit_node_inner!(emitter, true, n),
            Expr::New(n) => emit_node_inner!(emitter, true, n),
            Expr::Object(n) => emit_node_inner!(emitter, true, n),
            Expr::Paren(n) => emit_node_inner!(emitter, true, n),
            Expr::Seq(n) => emit_node_inner!(emitter, true, n),
            Expr::TaggedTpl(n) => emit_node_inner!(emitter, true, n),
            Expr::This(n) => emit_node_inner!(emitter, true, n),
            Expr::Tpl(n) => emit_node_inner!(emitter, true, n),
            Expr::Unary(n) => emit_node_inner!(emitter, true, n),
            Expr::Update(n) => emit_node_inner!(emitter, true, n),
            Expr::Yield(n) => emit_node_inner!(emitter, true, n),
            Expr::PrivateName(n) => emit_node_inner!(emitter, true, n),

            Expr::JSXMember(n) => emit_node_inner!(emitter, true, n),
            Expr::JSXNamespacedName(n) => emit_node_inner!(emitter, true, n),
            Expr::JSXEmpty(n) => emit_node_inner!(emitter, true, n),
            Expr::JSXElement(n) => emit_node_inner!(emitter, true, n),
            Expr::JSXFragment(n) => emit_node_inner!(emitter, true, n),

            Expr::TsAs(n) => emit_node_inner!(emitter, true, n),
            Expr::TsNonNull(n) => emit_node_inner!(emitter, true, n),
            Expr::TsTypeAssertion(n) => emit_node_inner!(emitter, true, n),
            Expr::TsConstAssertion(n) => emit_node_inner!(emitter, true, n),
            Expr::TsInstantiation(n) => emit_node_inner!(emitter, true, n),
            Expr::OptChain(n) => emit_node_inner!(emitter, true, n),
            Expr::Invalid(n) => emit_node_inner!(emitter, true, n),
            Expr::TsSatisfies(n) => {
                emit_node_inner!(emitter, true, n)
            }
        }

        if emitter.comments.is_some() {
            emitter.emit_trailing_comments_of_pos(self.span().hi, true, true)?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for OptChainExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        match &*self.base {
            OptChainBase::Member(e) => {
                if let Expr::New(new) = &*e.obj {
                    emitter.emit_new(new, false)?;
                } else {
                    emitter.emit_expr_with_precedence(&e.obj, ExprPrecedence::POSTFIX)?;
                }
                if self.optional {
                    punct!(emitter, "?.");
                } else if !e.prop.is_computed() {
                    punct!(emitter, ".");
                }

                match &e.prop {
                    MemberProp::Computed(computed) => emit_node_inner!(emitter, true, computed),
                    MemberProp::Ident(i) => emit_node_inner!(emitter, true, i),
                    MemberProp::PrivateName(p) => emit_node_inner!(emitter, true, p),
                }
            }
            OptChainBase::Call(e) => {
                // Keep the `()` of `new F()` in minified output, because
                // `new F?.()` is a syntax error. The fixer wraps a `new`
                // callee without arguments in parentheses.
                if let Expr::New(new) = &*e.callee {
                    emitter.emit_new(new, false)?;
                } else {
                    emitter.emit_expr_with_precedence(&e.callee, ExprPrecedence::POSTFIX)?;
                }

                if self.optional {
                    punct!(emitter, "?.");
                }

                if let Some(type_args) = &e.type_args {
                    emit_node_inner!(emitter, true, type_args);
                }

                emitter.emit_arguments(
                    self.span(),
                    &e.args,
                    ListFormat::CALL_EXPRESSION_ARGUMENTS,
                )?;
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for Invalid {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span, false)?;

        emitter.wr.write_str_lit(self.span, "<invalid>")?;

        Ok(())
    }
}

impl crate::codegen::Node for CallExpr {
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

        emit_node_inner!(emitter, true, self.callee);

        if let Some(type_args) = &self.type_args {
            emit_node_inner!(emitter, true, type_args);
        }

        emitter.emit_arguments(
            self.span(),
            &self.args,
            ListFormat::CALL_EXPRESSION_ARGUMENTS,
        )?;

        // srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for NewExpr {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_new(self, true)?;

        Ok(())
    }
}

impl crate::codegen::Node for MemberExpr {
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

        let mut needs_2dots_for_property_access = false;

        match &*self.obj {
            Expr::New(new) => {
                emitter.emit_new(new, false)?;
            }
            Expr::Lit(Lit::Num(num)) => {
                needs_2dots_for_property_access =
                    emitter.emit_num_lit_expr(num, ExprPrecedence::POSTFIX, true)?;
            }
            _ => {
                emit_node_inner!(emitter, true, self.obj);
            }
        }

        match &self.prop {
            MemberProp::Computed(computed) => emit_node_inner!(emitter, true, computed),
            MemberProp::Ident(ident) => {
                if needs_2dots_for_property_access {
                    if self.prop.span().lo() >= BytePos(2) {
                        emitter.emit_leading_comments(self.prop.span().lo() - BytePos(2), false)?;
                    }
                    punct!(emitter, ".");
                }
                if self.prop.span().lo() >= BytePos(1) {
                    emitter.emit_leading_comments(self.prop.span().lo() - BytePos(1), false)?;
                }
                punct!(emitter, ".");
                emit_node_inner!(emitter, true, ident);
            }
            MemberProp::PrivateName(private) => {
                if needs_2dots_for_property_access {
                    if self.prop.span().lo() >= BytePos(2) {
                        emitter.emit_leading_comments(self.prop.span().lo() - BytePos(2), false)?;
                    }
                    punct!(emitter, ".");
                }
                if self.prop.span().lo() >= BytePos(1) {
                    emitter.emit_leading_comments(self.prop.span().lo() - BytePos(1), false)?;
                }
                punct!(emitter, ".");
                emit_node_inner!(emitter, true, private);
            }
        }

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for SuperPropExpr {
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

        emit_node_inner!(emitter, true, self.obj);

        match &self.prop {
            SuperProp::Computed(computed) => emit_node_inner!(emitter, true, computed),
            SuperProp::Ident(i) => {
                if self.prop.span().lo() >= BytePos(1) {
                    emitter.emit_leading_comments(self.prop.span().lo() - BytePos(1), false)?;
                }
                punct!(emitter, ".");
                emit_node_inner!(emitter, true, i);
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for ArrowExpr {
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

        emitter.start_scope(None, ScopeKind::Function, true, false, Some(self.span()))?;
        if emitter.scope_tracking_enabled() {
            let mut names = vec![];
            for pat in &self.params {
                for_each_pat_binding(pat, &mut |name| names.push(name.to_string()));
            }
            for name in names {
                emitter.add_scope_variable(&name, Some(&name), BindingStorage::Lexical)?;
            }
        }

        let space = !emitter.cfg.minify || matches!(self.params.as_slice(), [Pat::Ident(_)]);

        if self.is_async {
            keyword!(emitter, "async");
            if space {
                space!(emitter);
            } else {
                formatting_space!(emitter);
            }
        }
        if self.is_generator {
            punct!(emitter, "*")
        }

        // TypeScript annotations, optional parameters, and generic arrows
        // require a parenthesized parameter list even with a single identifier.
        let parens = !emitter.cfg.minify
            || self.type_params.is_some()
            || self.return_type.is_some()
            || match self.params.as_slice() {
                [Pat::Ident(i)] => {
                    i.type_ann.is_some() || i.id.optional || emitter.has_trailing_comment(i.span)
                }
                _ => true,
            };

        if let Some(type_params) = &self.type_params {
            // The emitter has no TSX mode. Disambiguate single unconstrained
            // generic arrows in both TypeScript and TSX instead of emitting
            // JSX.
            let needs_comma = matches!(
                type_params.params.as_slice(),
                [param] if param.constraint.is_none() && param.default.is_none()
            );
            let format = if needs_comma {
                ListFormat::TYPE_PARAMETERS | ListFormat::FORCE_TRAILING_COMMA
            } else {
                ListFormat::TYPE_PARAMETERS
            };
            emitter.emit_ts_type_param_decl(type_params, format)?;
        }

        if parens {
            punct!(emitter, "(");
        }

        emitter.emit_list(
            self.span,
            Some(&self.params),
            ListFormat::COMMA_LIST_ELEMENTS,
        )?;
        if parens {
            punct!(emitter, ")");
        }

        if let Some(ty) = &self.return_type {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, ty);
            formatting_space!(emitter);
        }

        punct!(emitter, "=>");
        emit_node_inner!(emitter, true, self.body);
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for MetaPropExpr {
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

        match self.kind {
            MetaPropKind::ImportMeta => keyword!(emitter, "import.meta"),

            MetaPropKind::NewTarget => keyword!(emitter, "new.target"),
        }

        Ok(())
    }
}

impl crate::codegen::Node for SeqExpr {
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

        let mut first = true;
        //TODO: Indention
        for e in &self.exprs {
            if first {
                first = false
            } else {
                punct!(emitter, ",");
                formatting_space!(emitter);
            }

            emit_node_inner!(emitter, true, e);
        }

        Ok(())
    }
}

impl crate::codegen::Node for AssignExpr {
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
        if emitter.cfg.minify && self.op == op!("=") && self.left.trailing_token().is_some() {
            // Keep postfix `!` and type argument `>` from becoming `!=` or
            // `>=`.
            space!(emitter);
        } else {
            formatting_space!(emitter);
        }
        operator!(emitter, self.op.as_str());
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.right);

        Ok(())
    }
}

impl crate::codegen::Node for BinExpr {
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

        {
            let mut left = Some(self);
            let mut lefts = Vec::new();
            while let Some(l) = left {
                lefts.push(l);

                match &*l.left {
                    Expr::Bin(b) => {
                        left = Some(b);
                    }
                    _ => break,
                }
            }

            let len = lefts.len();

            for (i, left) in lefts.into_iter().rev().enumerate() {
                if i == 0 {
                    emitter.emit_expr_with_precedence(
                        &left.left,
                        ExprPrecedence::for_binary_left(left.op),
                    )?;
                }
                // Check if it's last
                if i + 1 != len {
                    emitter.emit_bin_expr_trailing(left)?;
                }
            }
        }

        emitter.emit_bin_expr_trailing(self)?;

        Ok(())
    }
}

impl crate::codegen::Node for Decorator {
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

        punct!(emitter, "@");
        emit_node_inner!(emitter, true, self.expr);
        emitter.wr.write_line()?;

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for CondExpr {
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

        emit_node_inner!(emitter, true, self.test);
        formatting_space!(emitter);
        punct!(emitter, "?");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.cons);
        formatting_space!(emitter);
        punct!(emitter, ":");
        formatting_space!(emitter);
        emit_node_inner!(emitter, true, self.alt);

        Ok(())
    }
}

impl crate::codegen::Node for FnExpr {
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
        emitter.start_scope(
            self.ident.as_ref().map(|i| i.sym.as_ref()),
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
            keyword!(emitter, "function");
        } else {
            keyword!(emitter, "function");
        }

        if self.function.is_generator {
            punct!(emitter, "*");
        }
        if let Some(ref i) = self.ident {
            space!(emitter);
            emit_node_inner!(emitter, true, i);
        }

        emitter.emit_fn_trailing(&self.function)?;
        emitter.end_scope()?;

        Ok(())
    }
}

impl crate::codegen::Node for ArrowFunctionBody {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        match self {
            ArrowFunctionBody::FunctionBody(body) => {
                emitter.emit_function_body_inner(body, true)?;
            }
            ArrowFunctionBody::Expr(expr) => {
                emitter.wr.increase_indent()?;
                emit_node_inner!(emitter, true, expr);
                emitter.wr.decrease_indent()?;
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for ThisExpr {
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

impl crate::codegen::Node for Tpl {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        debug_assert!(self.quasis.len() == self.exprs.len() + 1);

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        punct!(emitter, "`");

        for i in 0..(self.quasis.len() + self.exprs.len()) {
            if i % 2 == 0 {
                emit_node_inner!(emitter, true, self.quasis[i / 2]);
            } else {
                punct!(emitter, "${");
                emit_node_inner!(emitter, true, self.exprs[i / 2]);
                punct!(emitter, "}");
            }
        }

        punct!(emitter, "`");

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for TplElement {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        let raw = self.raw.replace("\r\n", "\n").replace('\r', "\n");
        if emitter.cfg.minify || (emitter.cfg.ascii_only && !self.raw.is_ascii()) {
            let v = get_template_element_from_raw(
                &raw,
                emitter.cfg.ascii_only,
                emitter.cfg.reduce_escaped_newline,
            );
            // Decoding escapes can introduce HTML script terminators or comment
            // markers, so protect the emitted text after the transformation.
            let v = if emitter.cfg.inline_script {
                lit::escape_inline_script(&v)
            } else {
                CowStr::Borrowed(&v)
            };
            let span = self.span();

            let mut last_offset_gen = 0;
            let mut last_offset_origin = 0;
            let reduce_escaped_newline = emitter.cfg.reduce_escaped_newline;
            for ((offset_gen, _), mat) in
                v.match_indices('\n')
                    .zip(newline_escapes(&raw).into_iter().filter(|&(start, end)| {
                        reduce_escaped_newline || raw[start..end].ends_with('\n')
                    }))
            {
                // If the string starts with a newline char, then adding a mark
                // is redundant. This catches both "no newlines" and "newline
                // after several chars".
                if offset_gen != 0 {
                    emitter
                        .wr
                        .add_srcmap(span.lo + BytePos(last_offset_origin as u32))?;
                }

                emitter
                    .wr
                    .write_str_lit(DUMMY_SP, &v[last_offset_gen..=offset_gen])?;
                last_offset_gen = offset_gen + 1;
                last_offset_origin = mat.1;
            }
            emitter
                .wr
                .add_srcmap(span.lo + BytePos(last_offset_origin as u32))?;
            emitter.wr.write_str_lit(DUMMY_SP, &v[last_offset_gen..])?;
            emitter.wr.add_srcmap(span.hi)?;
        } else {
            emitter.wr.write_str_lit(self.span(), &raw)?;
        }

        Ok(())
    }
}

impl crate::codegen::Node for TaggedTpl {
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

        if let Expr::New(new) = &*self.tag {
            emitter.emit_new(new, false)?;
        } else {
            emitter.emit_expr_with_precedence(&self.tag, ExprPrecedence::POSTFIX)?;
        }

        emit_node_inner!(emitter, true, self.type_params);
        emitter.emit_template_for_tagged_template(&self.tpl)?;

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for UnaryExpr {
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

        let need_formatting_space = match self.op {
            op!("typeof") | op!("void") | op!("delete") => {
                keyword!(emitter, self.op.as_str());

                true
            }
            op!(unary, "+") | op!(unary, "-") | op!("!") | op!("~") => {
                punct!(emitter, self.op.as_str());
                false
            }
        };

        if should_emit_whitespace_before_operand(self) {
            space!(emitter);
        } else if need_formatting_space {
            formatting_space!(emitter);
        }

        emitter.emit_expr_with_precedence(&self.arg, ExprPrecedence::EXPONENTIATION)?;

        Ok(())
    }
}

impl crate::codegen::Node for UpdateExpr {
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

        if self.prefix {
            operator!(emitter, self.op.as_str());
            //TODO: Check if we should use
            // should_emit_whitespace_before_operand
            emit_node_inner!(emitter, true, self.arg);
        } else {
            emit_node_inner!(emitter, true, self.arg);
            operator!(emitter, self.op.as_str());
        }

        Ok(())
    }
}

impl crate::codegen::Node for YieldExpr {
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

        keyword!(emitter, "yield");
        if self.delegate {
            operator!(emitter, "*");
        }

        if let Some(ref arg) = self.arg {
            let need_paren = self
                .arg
                .as_deref()
                .map(|expr| emitter.has_leading_comment(expr))
                .unwrap_or(false);
            if need_paren {
                punct!(emitter, "(")
            } else if !self.delegate && arg.starts_with_alpha_num() {
                space!(emitter)
            } else {
                formatting_space!(emitter)
            }

            emit_node_inner!(emitter, true, self.arg);
            if need_paren {
                punct!(emitter, ")")
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for ExprOrSpread {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        if let Some(span) = self.spread {
            emitter.emit_leading_comments_of_span(span, false)?;

            punct!(emitter, "...");
        }

        emit_node_inner!(emitter, true, self.expr);

        Ok(())
    }
}

impl crate::codegen::Node for AwaitExpr {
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

        keyword!(emitter, "await");
        space!(emitter);

        emitter.emit_expr_with_precedence(&self.arg, ExprPrecedence::EXPONENTIATION)?;

        Ok(())
    }
}

impl crate::codegen::Node for ArrayLit {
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
        let mut format = ListFormat::ARRAY_LITERAL_EXPRESSION_ELEMENTS;
        if let Some(None) = self.elems.last() {
            format |= ListFormat::FORCE_TRAILING_COMMA;
        }

        emitter.emit_list(self.span(), Some(&self.elems), format)?;
        punct!(emitter, "]");

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for ParenExpr {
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

        punct!(emitter, "(");
        emit_node_inner!(emitter, true, self.expr);

        // A paren from the parser strictly encloses the wrapped expression, so
        // `span.hi - 1` is its `)`. Parens synthesized by passes such as
        // `fixer` or `wrap_with_paren` reuse the span of the wrapped
        // expression. Then `span.hi - 1` is a byte of that expression, and it
        // can point into a multi-byte char. Map `)` of those parens to
        // `span.hi`, which is always a char boundary and is the source `)`
        // when `paren_remover` removed the original parens.
        //
        // This is a heuristic on spans only. A wrapped expression with a dummy
        // span gives no information, so the paren is treated as synthesized,
        // and its `)` maps one char after the source `)` if it was parsed.
        // A synthesized paren whose wrapped expression was later replaced by
        // a node strictly inside the copied span is not detected.
        let expr_span = self.expr.span();
        if self.span.lo < expr_span.lo && expr_span.hi < self.span.hi {
            srcmap!(emitter, self, false, true);
        } else {
            srcmap!(emitter, self, false);
        }
        punct!(emitter, ")");

        Ok(())
    }
}

impl crate::codegen::Node for PrivateName {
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

        punct!(emitter, "#");
        emitter.emit_ident_like(self.span, &self.name, false)?;

        srcmap!(emitter, self, false);

        Ok(())
    }
}

impl crate::codegen::Node for BindingIdent {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_ident_like(self.span, &self.sym, self.optional)?;

        if let Some(ty) = &self.type_ann {
            punct!(emitter, ":");
            formatting_space!(emitter);
            emit_node_inner!(emitter, true, ty);
        }

        // Call emitList directly since it could be an array of
        // TypeParameterDeclarations _or_ type arguments

        // emitList(node, node.typeArguments, ListFormat::TYPE_PARAMETERS);

        Ok(())
    }
}

impl crate::codegen::Node for Ident {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_ident_like(self.span, &self.sym, self.optional)?;

        Ok(())
    }
}

impl crate::codegen::Node for IdentName {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_ident_like(self.span, &self.sym, false)?;

        Ok(())
    }
}
