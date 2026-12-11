/// Creates a corresponding operator. This macro is used to make code more
/// readable.
///
/// This can used to represent [UnaryOp](crate::ast::UnaryOp),
/// [BinaryOp](crate::ast::BinaryOp), or [AssignOp](crate::ast::AssignOp).
///
/// Actual type is determined by the input.
///
/// # Note about `+` and `-`
///
/// As this macro is intended to be used in anywhere, including pattern
/// bindings, this macro cannot use trick to determine type for `+` and `-`.
///
/// So we have to use some special syntax for `+` and `-`:
///
///  - If you need [UnaryOp](crate::ast::UnaryOp), use `op!(unary, "+")` and
///    `op!(unary, "-")`.
///
///  - If you need [BinaryOp](crate::ast::BinaryOp), use `op!(bin, "+")` and
///    `op!(bin, "-")`.
#[macro_export]
macro_rules! op {
    (unary,"-") => {
        $crate::ast::UnaryOp::Minus
    };
    (unary,"+") => {
        $crate::ast::UnaryOp::Plus
    };
    ("!") => {
        $crate::ast::UnaryOp::Bang
    };
    ("~") => {
        $crate::ast::UnaryOp::Tilde
    };
    ("typeof") => {
        $crate::ast::UnaryOp::TypeOf
    };
    ("void") => {
        $crate::ast::UnaryOp::Void
    };
    ("delete") => {
        $crate::ast::UnaryOp::Delete
    };

    ("++") => {
        $crate::ast::UpdateOp::PlusPlus
    };
    ("--") => {
        $crate::ast::UpdateOp::MinusMinus
    };

    ("==") => {
        $crate::ast::BinaryOp::EqEq
    };
    ("!=") => {
        $crate::ast::BinaryOp::NotEq
    };
    ("===") => {
        $crate::ast::BinaryOp::EqEqEq
    };
    ("!==") => {
        $crate::ast::BinaryOp::NotEqEq
    };
    ("<") => {
        $crate::ast::BinaryOp::Lt
    };
    ("<=") => {
        $crate::ast::BinaryOp::LtEq
    };
    (">") => {
        $crate::ast::BinaryOp::Gt
    };
    (">=") => {
        $crate::ast::BinaryOp::GtEq
    };
    ("<<") => {
        $crate::ast::BinaryOp::LShift
    };
    (">>") => {
        $crate::ast::BinaryOp::RShift
    };
    (">>>") => {
        $crate::ast::BinaryOp::ZeroFillRShift
    };
    (bin,"+") => {
        $crate::ast::BinaryOp::Add
    };
    (bin,"-") => {
        $crate::ast::BinaryOp::Sub
    };
    ("*") => {
        $crate::ast::BinaryOp::Mul
    };
    ("/") => {
        $crate::ast::BinaryOp::Div
    };
    ("%") => {
        $crate::ast::BinaryOp::Mod
    };
    ("|") => {
        $crate::ast::BinaryOp::BitOr
    };
    ("^") => {
        $crate::ast::BinaryOp::BitXor
    };
    ("&") => {
        $crate::ast::BinaryOp::BitAnd
    };
    ("||") => {
        $crate::ast::BinaryOp::LogicalOr
    };
    ("&&") => {
        $crate::ast::BinaryOp::LogicalAnd
    };
    ("in") => {
        $crate::ast::BinaryOp::In
    };
    ("instanceof") => {
        $crate::ast::BinaryOp::InstanceOf
    };
    ("**") => {
        $crate::ast::BinaryOp::Exp
    };
    ("??") => {
        $crate::ast::BinaryOp::NullishCoalescing
    };

    ("=") => {
        $crate::ast::AssignOp::Assign
    };
    ("+=") => {
        $crate::ast::AssignOp::AddAssign
    };
    ("-=") => {
        $crate::ast::AssignOp::SubAssign
    };
    ("*=") => {
        $crate::ast::AssignOp::MulAssign
    };
    ("/=") => {
        $crate::ast::AssignOp::DivAssign
    };
    ("%=") => {
        $crate::ast::AssignOp::ModAssign
    };
    ("<<=") => {
        $crate::ast::AssignOp::LShiftAssign
    };
    (">>=") => {
        $crate::ast::AssignOp::RShiftAssign
    };
    (">>>=") => {
        $crate::ast::AssignOp::ZeroFillRShiftAssign
    };
    ("|=") => {
        $crate::ast::AssignOp::BitOrAssign
    };
    ("^=") => {
        $crate::ast::AssignOp::BitXorAssign
    };
    ("&=") => {
        $crate::ast::AssignOp::BitAndAssign
    };
    ("**=") => {
        $crate::ast::AssignOp::ExpAssign
    };
    ("&&=") => {
        $crate::ast::AssignOp::AndAssign
    };
    ("||=") => {
        $crate::ast::AssignOp::OrAssign
    };
    ("??=") => {
        $crate::ast::AssignOp::NullishAssign
    };
}

macro_rules! test_de {
    ($name:ident, $T:path, $s:literal) => {};
}

macro_rules! boxed {
    ($T:ty, [$($variant_ty:ty),*]) => {
        $(
            bridge_from!($T, Box<$variant_ty>, $variant_ty);
        )*
    };
}

/// Implement `From<$src>` for `$dst`, by using implementation of `From<$src>`
/// for `$bridge`.
///
/// - `$dst` must implement `From<$bridge>`.
/// - `$bridge` must implement `From<$src>`.
///
///
/// e.g. For `&str` -> `Box<Expr>`, we convert it by `&str` -> `Atom` -> `Str`
/// -> `Lit` -> `Expr` -> `Box<Expr>`.
macro_rules! bridge_from {
    ($dst:ty, $bridge:ty, $src:ty) => {
        impl From<$src> for $dst {
            #[cfg_attr(not(debug_assertions), inline(always))]
            fn from(src: $src) -> $dst {
                let src: $bridge = src.into();
                src.into()
            }
        }
    };
}

macro_rules! bridge_expr_from {
    ($bridge:ty, $src:ty) => {
        bridge_from!(crate::ast::Expr, $bridge, $src);
        bridge_from!(Box<crate::ast::Expr>, crate::ast::Expr, $src);
    };
}

macro_rules! bridge_pat_from {
    ($bridge:ty, $src:ty) => {
        bridge_from!(crate::ast::Pat, $bridge, $src);
        bridge_from!(crate::ast::Param, crate::ast::Pat, $src);
        bridge_from!(Box<crate::ast::Pat>, crate::ast::Pat, $src);
    };
}
