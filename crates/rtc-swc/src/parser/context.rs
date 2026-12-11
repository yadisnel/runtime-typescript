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

impl Context {}
