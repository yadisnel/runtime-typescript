use crate::atoms::Atom;

bitflags! {
  /// Lexical state shared with a [`crate::parser::input::Tokens`] implementation.
  ///
  /// Grammar and parser control-flow state are intentionally not exposed here;
  /// they are owned and restored by [`crate::parser::Parser`].
  #[derive(Debug, Clone, Copy, Default)]
  pub struct Context: u8 {

      /// `true` while backtracking
      const IGNORE_ERROR = 1 << 0;

      /// Is in module code?
      const MODULE = 1 << 1;
      const STRICT = 1 << 2;

  }
}

impl Context {
    #[inline(always)]
    pub fn is_reserved_word(self, word: &Atom) -> bool {
        if !false {
            return false;
        }

        match &**word {
            "let" => self.contains(Context::STRICT),
            // SyntaxError in the module only, not in the strict.
            // ```JavaScript
            // function foo() {
            //     "use strict";
            //     let await = 1;
            // }
            // ```
            "await" => self.contains(Context::MODULE),
            "yield" => self.contains(Context::STRICT),

            "null" | "true" | "false" | "break" | "case" | "catch" | "continue" | "debugger"
            | "default" | "do" | "export" | "else" | "finally" | "for" | "function" | "if"
            | "return" | "switch" | "throw" | "try" | "var" | "const" | "while" | "with"
            | "new" | "this" | "super" | "class" | "extends" | "import" | "in" | "instanceof"
            | "typeof" | "void" | "delete" => true,

            // Future reserved word
            "enum" => true,

            "implements" | "package" | "protected" | "interface" | "private" | "public"
                if self.contains(Context::STRICT) =>
            {
                true
            }

            _ => false,
        }
    }
}
