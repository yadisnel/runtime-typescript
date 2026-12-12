use crate::common::{LineCol, Span};

pub use self::basic_impl::JsWriter;
use super::*;

mod basic_impl;

/// TODO
pub type Symbol = Str;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    Global,
    Module,
    Function,
    Block,
    Catch,
}

impl ScopeKind {
    #[inline]
    pub(crate) const fn is_hoist_target(self) -> bool {
        matches!(self, Self::Global | Self::Module | Self::Function)
    }

    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            ScopeKind::Global => "global",
            ScopeKind::Module => "module",
            ScopeKind::Function => "function",
            ScopeKind::Block => "block",
            ScopeKind::Catch => "catch",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingStorage {
    Hoisted,
    Lexical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeBindingRecord {
    pub name: String,
    pub expression: Option<String>,
    pub storage: BindingStorage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeRecord {
    pub parent: Option<u32>,
    pub generated_start: LineCol,
    pub generated_end: Option<LineCol>,
    pub original_span: Option<Span>,
    pub kind: ScopeKind,
    pub is_stack_frame: bool,
    pub is_hidden: bool,
    pub name: Option<String>,
    pub bindings: Vec<ScopeBindingRecord>,
}

/// Ecmascript writer.
///
/// Ported from `EmitWriteJs`.
pub trait WriteJs {
    fn increase_indent(&mut self) -> Result;
    fn decrease_indent(&mut self) -> Result;

    /// This *may* write semicolon.
    fn write_semi(&mut self, span: Option<Span>) -> Result;

    fn write_space(&mut self) -> Result;
    fn write_keyword(&mut self, span: Option<Span>, s: &'static str) -> Result;
    fn write_operator(&mut self, span: Option<Span>, s: &str) -> Result;

    fn write_line(&mut self) -> Result;

    fn write_lit(&mut self, span: Span, s: &str) -> Result;
    fn write_comment(&mut self, s: &str) -> Result;

    fn write_str_lit(&mut self, span: Span, s: &str) -> Result;
    fn write_str(&mut self, s: &str) -> Result;

    fn write_symbol(&mut self, span: Span, s: &str) -> Result;

    /// `commit_pending_semi` should be `true` if the punctuation requires a
    /// preceding semicolon to be committed before writing. This is typically
    /// needed for punctuation like `"`, `'`, `[`, `!`, `/`, `{`, `(`, `~`,
    /// `-`, `+`, `#`, `` ` ``, `*` where ASI (Automatic Semicolon Insertion)
    /// could cause issues.
    fn write_punct(
        &mut self,
        span: Option<Span>,
        s: &'static str,
        commit_pending_semi: bool,
    ) -> Result;

    fn care_about_srcmap(&self) -> bool;

    fn add_srcmap(&mut self, pos: BytePos) -> Result;

    fn commit_pending_semi(&mut self) -> Result;

    /// If true, the code generator will skip **modification** of invalid
    /// unicode characters.
    ///
    /// Defaults to `false``
    fn can_ignore_invalid_unicodes(&mut self) -> bool {
        false
    }

    /// Returns true if scope tracking hooks should be emitted.
    ///
    /// This is used to avoid scope-tracking overhead on the hot codegen path
    /// when source map scopes are disabled.
    fn has_scope_tracking(&self) -> bool {
        false
    }

    /// Starts a new scope in the generated output.
    ///
    /// This is used for source map scope tracking (ECMA-426).
    fn start_scope(
        &mut self,
        _name: Option<&str>,
        _kind: ScopeKind,
        _is_stack_frame: bool,
        _is_hidden: bool,
        _original_span: Option<Span>,
    ) -> Result {
        Ok(())
    }

    /// Ends the current scope.
    ///
    /// This is used for source map scope tracking (ECMA-426).
    fn end_scope(&mut self) -> Result {
        Ok(())
    }

    /// Adds a variable binding to the current scope or its hoist target.
    ///
    /// This is used for source map scope tracking (ECMA-426).
    fn add_scope_variable(
        &mut self,
        _name: &str,
        _expression: Option<&str>,
        _storage: BindingStorage,
    ) -> Result {
        Ok(())
    }
}
