/// Function-body grammar and lexical-scope behavior. Arrows cannot be
/// generators and inherit the enclosing non-arrow function scope.
#[derive(Clone, Copy)]
pub(super) enum FunctionKind {
    Function { is_async: bool, is_generator: bool },
    Arrow { is_async: bool },
}

impl FunctionKind {
    pub(super) fn is_async(self) -> bool {
        match self {
            Self::Function { is_async, .. } | Self::Arrow { is_async } => is_async,
        }
    }

    pub(super) fn is_generator(self) -> bool {
        matches!(
            self,
            Self::Function {
                is_generator: true,
                ..
            }
        )
    }

    pub(super) fn is_arrow(self) -> bool {
        matches!(self, Self::Arrow { .. })
    }
}

/// The grammar production accepted at a statement entry point.
/// Unlike `StatementContext`, this is local to the production, not inherited
/// control-flow permission. Import/export handling remains with the caller.
#[derive(Clone, Copy)]
pub(super) enum StatementGrammar {
    Statement,
    StatementListItem,
    ModuleItem,
}

impl StatementGrammar {
    pub(super) fn permits_declaration(self) -> bool {
        matches!(self, Self::StatementListItem | Self::ModuleItem)
    }
}

/// A block item's AST type selects its production before entering the body
/// loop. The loop does not carry a runtime grammar selector for every item.
pub(super) trait BlockBodyItem: From<crate::ast::Stmt> {
    const GRAMMAR: StatementGrammar;
}

impl BlockBodyItem for crate::ast::Stmt {
    const GRAMMAR: StatementGrammar = StatementGrammar::StatementListItem;
}

impl BlockBodyItem for crate::ast::ModuleItem {
    const GRAMMAR: StatementGrammar = StatementGrammar::ModuleItem;
}

bitflags! {
    /// The active values of ECMAScript grammatical parameters.
    ///
    /// These flags model the specification's `[In]`, `[Yield]`, `[Await]`, and `[Return]`
    /// parameters. They belong to the parser rather than the lexer because
    /// productions derive and restore them independently of tokenization.
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct GrammarContext: u8 {
        /// The grammar's `[In]` parameter.
        const IN = 1 << 0;
        /// The grammar's `[Yield]` parameter.
        const YIELD = 1 << 1;
        /// The grammar's `[Await]` parameter.
        const AWAIT = 1 << 2;
        /// The grammar's `[Return]` parameter.
        const RETURN = 1 << 3;
    }
}

bitflags! {
    /// State inherited across function, class, and program boundaries.
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct BoundaryContext: u8 {
        const CAN_BE_MODULE = 1 << 0;
        const TOP_LEVEL = 1 << 1;
        const INSIDE_NON_ARROW_FUNCTION_SCOPE = 1 << 2;
        const IN_PARAMETERS = 1 << 3;
        const IN_CLASS = 1 << 4;
        const IN_CLASS_FIELD = 1 << 5;
        const IN_STATIC_BLOCK = 1 << 6;
        const ALLOW_DIRECT_SUPER = 1 << 7;
    }
}

/// The nearest syntactic region relevant to parser early errors.
///
/// Unlike grammatical parameters, this records where an expression occurs.
/// A nested function body replaces a parameter or class-initializer region;
/// ordinary expressions and statements inherit it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum SyntaxContext {
    #[default]
    Program,
    Parameters,
    FunctionBody,
    /// A class initializer, static block, or TypeScript module body. These
    /// regions neither classify the program nor use function/parameter errors.
    Nested,
}

bitflags! {
    /// State derived from the enclosing statement grammar.
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct StatementContext: u8 {
        const IS_CONTINUE_ALLOWED = 1 << 0;
        const IS_BREAK_ALLOWED = 1 << 1;
        const IGNORE_ELSE_CLAUSE = 1 << 2;
        const ALLOW_USING_DECL = 1 << 3;
    }
}

bitflags! {
    /// Parser-only TypeScript, Flow, and cover-grammar state.
    #[derive(Debug, Clone, Copy, Default)]
    pub(super) struct TypeContext: u8 {
        const IN_DECLARE = 1 << 0;
        /// A typed arrow must leave a colon for the enclosing conditional
        /// consequent before its speculative parse can commit.
        const WILL_EXPECT_COLON_FOR_COND = 1 << 1;
        const DISALLOW_CONDITIONAL_TYPES = 1 << 2;
        const TS_MODULE_BLOCK = 1 << 3;
        const DISALLOW_FLOW_ANON_FN_TYPE = 1 << 4;
        /// Type grammar, independent of how angle operators are tokenized.
        const IN_TYPE = 1 << 5;
        /// A TypeScript declaration container has its own `await` identifier
        /// scope even when the enclosing source file is an ECMAScript module.
        const TS_CONTAINER_BODY = 1 << 6;
    }
}
