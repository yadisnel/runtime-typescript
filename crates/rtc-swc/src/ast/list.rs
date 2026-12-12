bitflags! {
    /// Represents the formatting rule for a list of nodes.
    #[derive(PartialEq, Eq, Copy, Clone)]
    pub struct ListFormat: u32 {
        /// Default value.
        const NONE = 0;

        // Line separators
        /// Prints the list on a single line (default).
        const SINGLE_LINE = 0;
        /// Prints the list on multiple lines.
        const MULTI_LINE = 1 << 0;
        /// Prints the list using line preservation if possible.
        const PRESERVE_LINES = 1 << 1;
        const LINES_MASK = Self::MULTI_LINE.0 | Self::PRESERVE_LINES.0;

        // Delimiters
        /// There is no delimiter between list items (default).
        const NOT_DELIMITED = 0;
        /// Each list item is space-and-bar (" |") delimited.
        const BAR_DELIMITED = 1 << 2;
        /// Each list item is space-and-ampersand (" &") delimited.
        const AMPERSAND_DELIMITED = 1 << 3;
        /// Each list item is comma (";") delimited.
        const COMMA_DELIMITED = 1 << 4;
        const DELIMITERS_MASK = Self::BAR_DELIMITED.0
            | Self::AMPERSAND_DELIMITED.0
            | Self::COMMA_DELIMITED.0;

        // Write a trailing comma (";") if present.
        const ALLOW_TRAILING_COMMA = 1 << 5;

        // Whitespace
        /// The list should be indented.
        const INDENTED = 1 << 6;
        /// Inserts a space after the opening brace and before the closing
        /// brace.
        const SPACE_BETWEEN_BRACES = 1 << 7;
        /// Inserts a space between each sibling node.
        const SPACE_BETWEEN_SIBLINGS = 1 << 8;

        // Brackets/Braces
        /// The list is surrounded by "{" and "}".
        const BRACES = 1 << 9;
        /// The list is surrounded by "(" and ")".
        const PARENTHESIS = 1 << 10;
        /// The list is surrounded by "<" and ">".
        const ANGLE_BRACKETS = 1 << 11;
        /// The list is surrounded by "[" and "]".
        const SQUARE_BRACKETS = 1 << 12;
        const BRACKETS_MASK = Self::BRACES.0
            | Self::PARENTHESIS.0
            | Self::ANGLE_BRACKETS.0
            | Self::SQUARE_BRACKETS.0;

        /// Do not emit brackets if the list is undefined.
        const OPTIONAL_IF_UNDEFINED = 1 << 13;
        /// Do not emit brackets if the list is empty.
        const OPTIONAL_IF_EMPTY = 1 << 14;
        const OPTIONAL = Self::OPTIONAL_IF_UNDEFINED.0 | Self::OPTIONAL_IF_EMPTY.0;

        // Others
        /// Prefer adding a LineTerminator between synthesized nodes.
        const PREFER_NEW_LINE = 1 << 15;
        /// Do not emit a trailing NewLine for a MultiLine list.
        const NO_TRAILING_NEW_LINE = 1 << 16;
        /// Do not emit comments between each node
        const NO_INTERVENING_COMMENTS = 1 << 17;
        /// If the literal is empty; do not add spaces between braces.
        const NO_SPACE_IF_EMPTY = 1 << 18;
        const SINGLE_ELEMENT = 1 << 19;
        const FORCE_TRAILING_COMMA = 1 << 20;

        // Optimization.
        const CAN_SKIP_TRAILING_COMMA = 1 << 21;

        // Precomputed Formats
        const MODIFIERS = Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::NO_INTERVENING_COMMENTS.0;
        const HERITAGE_CLAUSES = Self::SINGLE_LINE.0 | Self::SPACE_BETWEEN_SIBLINGS.0;
        const SINGLE_LINE_TYPE_LITERAL_MEMBERS = Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_BRACES.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::INDENTED.0;
        const MULTI_LINE_TYPE_LITERAL_MEMBERS = Self::MULTI_LINE.0 | Self::INDENTED.0;
        const TUPLE_TYPE_ELEMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::INDENTED.0;
        const UNION_TYPE_CONSTITUENTS = Self::BAR_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const INTERSECTION_TYPE_CONSTITUENTS = Self::AMPERSAND_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const OBJECT_BINDING_PATTERN_ELEMENTS = Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_BRACES.0
            | Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::NO_SPACE_IF_EMPTY.0;
        const ARRAY_BINDING_PATTERN_ELEMENTS = Self::SINGLE_LINE.0
            | Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::NO_SPACE_IF_EMPTY.0;
        const OBJECT_LITERAL_EXPRESSION_PROPERTIES = Self::MULTI_LINE.0
            | Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SPACE_BETWEEN_BRACES.0
            | Self::INDENTED.0
            | Self::BRACES.0
            | Self::NO_SPACE_IF_EMPTY.0;
        const ARRAY_LITERAL_EXPRESSION_ELEMENTS = Self::PRESERVE_LINES.0
            | Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::INDENTED.0
            | Self::SQUARE_BRACKETS.0;
        const COMMA_LIST_ELEMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const CALL_EXPRESSION_ARGUMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::PARENTHESIS.0;
        const NEW_EXPRESSION_ARGUMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::PARENTHESIS.0
            | Self::OPTIONAL_IF_UNDEFINED.0;
        const TEMPLATE_EXPRESSION_SPANS = Self::SINGLE_LINE.0 | Self::NO_INTERVENING_COMMENTS.0;
        const SINGLE_LINE_BLOCK_STATEMENTS = Self::SPACE_BETWEEN_BRACES.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const MULTI_LINE_BLOCK_STATEMENTS = Self::INDENTED.0 | Self::MULTI_LINE.0;
        const VARIABLE_DECLARATION_LIST = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const SINGLE_LINE_FUNCTION_BODY_STATEMENTS = Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SPACE_BETWEEN_BRACES.0;
        const MULTI_LINE_FUNCTION_BODY_STATEMENTS = Self::MULTI_LINE.0;
        const CLASS_HERITAGE_CLAUSES = Self::COMMA_DELIMITED.0 | Self::SINGLE_LINE.0 | Self::SPACE_BETWEEN_SIBLINGS.0;
        const CLASS_MEMBERS = Self::INDENTED.0 | Self::MULTI_LINE.0;
        const INTERFACE_MEMBERS = Self::INDENTED.0 | Self::MULTI_LINE.0;
        const ENUM_MEMBERS = Self::COMMA_DELIMITED.0 | Self::INDENTED.0 | Self::MULTI_LINE.0;
        const CASE_BLOCK_CLAUSES = Self::INDENTED.0 | Self::MULTI_LINE.0;
        const NAMED_IMPORTS_OR_EXPORTS_ELEMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::ALLOW_TRAILING_COMMA.0
            | Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_BRACES.0;
        const JSX_ELEMENT_OR_FRAGMENT_CHILDREN = Self::SINGLE_LINE.0 | Self::NO_INTERVENING_COMMENTS.0;
        const JSX_ELEMENT_ATTRIBUTES = Self::SINGLE_LINE.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::NO_INTERVENING_COMMENTS.0;
        const CASE_OR_DEFAULT_CLAUSE_STATEMENTS = Self::INDENTED.0
            | Self::MULTI_LINE.0
            | Self::NO_TRAILING_NEW_LINE.0
            | Self::OPTIONAL_IF_EMPTY.0;
        const HERITAGE_CLAUSE_TYPES = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0;
        const SOURCE_FILE_STATEMENTS = Self::MULTI_LINE.0 | Self::NO_TRAILING_NEW_LINE.0;
        const DECORATORS = Self::MULTI_LINE.0 | Self::OPTIONAL.0;
        const TYPE_ARGUMENTS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::ANGLE_BRACKETS.0
            | Self::OPTIONAL.0;
        const TYPE_PARAMETERS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::ANGLE_BRACKETS.0
            | Self::OPTIONAL.0;
        const PARAMETERS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::PARENTHESIS.0;
        const INDEX_SIGNATURE_PARAMETERS = Self::COMMA_DELIMITED.0
            | Self::SPACE_BETWEEN_SIBLINGS.0
            | Self::SINGLE_LINE.0
            | Self::INDENTED.0
            | Self::SQUARE_BRACKETS.0;
    }
}

impl ListFormat {
    pub(crate) fn opening_bracket(self) -> &'static str {
        match self & ListFormat::BRACKETS_MASK {
            ListFormat::BRACES => "{",
            ListFormat::PARENTHESIS => "(",
            ListFormat::ANGLE_BRACKETS => "<",
            ListFormat::SQUARE_BRACKETS => "[",
            _ => unreachable!(),
        }
    }

    pub(crate) fn closing_bracket(self) -> &'static str {
        match self & ListFormat::BRACKETS_MASK {
            ListFormat::BRACES => "}",
            ListFormat::PARENTHESIS => ")",
            ListFormat::ANGLE_BRACKETS => ">",
            ListFormat::SQUARE_BRACKETS => "]",
            _ => unreachable!(),
        }
    }

    /// Returns `true` if the opening bracket requires committing a pending
    /// semicolon before it (to avoid ASI issues). This is true for `{`,
    /// `(`, and `[`, but not for `<`.
    #[inline]
    pub(crate) fn opening_bracket_requires_semi_commit(self) -> bool {
        // `<` is the only opening bracket that doesn't require committing a
        // pending semicolon
        !matches!(self & ListFormat::BRACKETS_MASK, ListFormat::ANGLE_BRACKETS)
    }
}
