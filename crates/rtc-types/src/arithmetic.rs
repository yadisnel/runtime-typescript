//! The operands of arithmetic: each must be a number, a bigint or a member of a numeric enum (TS2362 on
//! the left, TS2363 on the right, TS2356 for `++` and `--`), both of one kind, and `+` joins two of them or makes a
//! string (TS2365). `&`, `|` and `^` between booleans are TS2447, at the operator.

use rtc_swc::ast::{AssignOp, BinExpr, BinaryOp};
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::{Checker, offset};
use crate::intern::{Type, TypeId, well_known};
use crate::native_values::BIGINT_MIX;

/// An operand: its type, without `null` and `undefined`, and where it is written.
#[derive(Clone, Copy)]
pub(crate) struct Operand {
    /// Its type.
    pub ty: TypeId,
    /// Its place.
    pub at: Span,
}

/// An arithmetic operation, of a binary expression or of a compound assignment.
#[derive(Clone, Copy)]
pub(crate) struct Operation {
    /// The operator, without the `=` of an assignment.
    pub op: BinaryOp,
    /// Whether it assigns its result.
    pub assigns: bool,
    /// The whole expression.
    pub at: Span,
}

/// The kinds of values arithmetic tells apart.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Number,
    BigInt,
    Text,
    Boolean,
}

impl Checker {
    /// The type of `left op right`; the error type when an operand does not fit, which is reported.
    pub(crate) fn operate(&mut self, operation: Operation, left: Operand, right: Operand) -> TypeId {
        if let Some(ty) = self.operate_native(operation, left, right) {
            return ty;
        }
        self.operate_numbers(operation, left, right)
    }

    /// The same between operands that are not of a native type.
    fn operate_numbers(&mut self, operation: Operation, left: Operand, right: Operand) -> TypeId {
        let unchecked = |ty: TypeId| ty == well_known::ERROR;
        if operation.op == BinaryOp::Add {
            return self.addition(operation, left, right);
        }
        if self.is_kind(left.ty, Kind::Boolean) && self.is_kind(right.ty, Kind::Boolean) {
            let suggestion = match operation.op {
                BinaryOp::BitOr => Some("||"),
                BinaryOp::BitAnd => Some("&&"),
                BinaryOp::BitXor => Some("!=="),
                _ => None,
            };
            if let Some(suggestion) = suggestion {
                let shown = written(operation);
                let message = format!(
                    "The '{shown}' operator is not allowed for boolean types. Consider using '{suggestion}' instead."
                );
                let at = self.operator_place(&shown, left.at, right.at);
                self.report_official(2447, at, message);
                return well_known::NUMBER;
            }
        }
        let fits = [(left, 2362, "left"), (right, 2363, "right")].map(|(operand, official, side)| {
            let fits = unchecked(operand.ty) || self.is_arithmetic(operand.ty);
            if !fits {
                let message = format!(
                    "The {side}-hand side of an arithmetic operation must be of type 'any', 'number', 'bigint' or an enum type."
                );
                self.report_official(official, operand.at, message);
            }
            fits
        });
        let bigint = [left.ty, right.ty].map(|ty| self.holds(ty, Kind::BigInt, true));
        if unchecked(left.ty) && unchecked(right.ty) {
            return well_known::ERROR;
        }
        if bigint == [false, false] {
            return if fits == [true, true] { well_known::NUMBER } else { well_known::ERROR };
        }
        if unchecked(left.ty) || unchecked(right.ty) {
            return well_known::ERROR;
        }
        let both = self.is_kind(left.ty, Kind::BigInt) && self.is_kind(right.ty, Kind::BigInt);
        if both && operation.op != BinaryOp::ZeroFillRShift {
            return well_known::BIGINT;
        }
        // Two values of one kind that the operator does not take are shown as they are.
        let shown = |c: &mut Self, ty: TypeId| if both { ty } else { c.types.widen(ty) };
        let (left, right) = (shown(self, left.ty), shown(self, right.ty));
        self.report_operands(operation, left, right);
        if both { well_known::BIGINT } else { well_known::ERROR }
    }

    /// `left + right`: two numbers, two bigints, or a string with anything.
    fn addition(&mut self, operation: Operation, left: Operand, right: Operand) -> TypeId {
        let read = |operand: Operand| Operand { ty: self.read_as(operand.ty), ..operand };
        let (left, right) = (read(left), read(right));
        for (kind, sum) in [(Kind::Number, well_known::NUMBER), (Kind::BigInt, well_known::BIGINT)] {
            if self.is_kind(left.ty, kind) && self.is_kind(right.ty, kind) {
                return sum;
            }
        }
        if [left.ty, right.ty].iter().any(|ty| self.is_kind(*ty, Kind::Text)) {
            return well_known::STRING;
        }
        if [left.ty, right.ty].contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        // A literal is shown as such only beside another operand that `+` could take.
        let taken =
            |ty: TypeId| [Kind::Number, Kind::BigInt, Kind::Text].into_iter().any(|kind| self.is_kind(ty, kind));
        let (left, right) = if taken(left.ty) && taken(right.ty) {
            (left.ty, right.ty)
        } else {
            (self.types.widen(left.ty), self.types.widen(right.ty))
        };
        self.report_operands(operation, left, right);
        well_known::ERROR
    }

    /// TS2365 for operands no form of the operator takes together.
    fn report_operands(&mut self, operation: Operation, left: TypeId, right: TypeId) {
        let (a, b) = (self.types.display(left), self.types.display(right));
        let message = format!("Operator '{}' cannot be applied to types '{a}' and '{b}'.", written(operation));
        let mixes = |c: &Self, big: TypeId, number: TypeId| {
            c.holds(big, Kind::BigInt, true) && c.holds(number, Kind::Number, true)
        };
        let is_mix = mixes(self, left, right) || mixes(self, right, left);
        let code = if is_mix { BIGINT_MIX } else { crate::codes::for_official(2365) };
        self.report_numbered(code, 2365, operation.at, message);
    }

    /// The operand of `++` or `--`, which gives a number or a bigint: TS2356 for any other.
    pub(crate) fn stepped(&mut self, operand: Operand) -> TypeId {
        let given = operand.ty;
        let operand = Operand { ty: self.read_as(operand.ty), ..operand };
        if let Some(native) = self.native_unary(None, operand.ty) {
            return native;
        }
        let unchecked = operand.ty == well_known::ERROR;
        if !unchecked && !self.is_arithmetic(operand.ty) {
            let message = "An arithmetic operand must be of type 'any', 'number', 'bigint' or an enum type.".to_owned();
            self.report_official(2356, operand.at, message);
        }
        self.signed(given)
    }

    /// What `-`, `~`, `++` and `--` give for a value of type `ty`: a `bigint` for one, and either for one that may be
    /// either. The official compiler does not look at the constraint of a type parameter, which gives a `number`.
    pub(crate) fn signed(&mut self, ty: TypeId) -> TypeId {
        match (self.holds(ty, Kind::BigInt, false), self.holds(ty, Kind::Number, false)) {
            (false, _) => well_known::NUMBER,
            (true, false) => well_known::BIGINT,
            (true, true) => self.types.union(&[well_known::NUMBER, well_known::BIGINT]),
        }
    }

    /// TS2736 for `+` before a value that may be a `bigint`, which has no conversion to a number.
    pub(crate) fn check_plus(&mut self, ty: TypeId, at: Span) {
        if self.holds(ty, Kind::BigInt, true) {
            let wide = self.types.widen(ty);
            let message = format!("Operator '+' cannot be applied to type '{}'.", self.types.display(wide));
            self.report_official(2736, at, message);
        }
    }

    /// Whether arithmetic takes a value of type `ty`.
    fn is_arithmetic(&mut self, ty: TypeId) -> bool {
        let numeric = self.types.union(&[well_known::NUMBER, well_known::BIGINT]);
        self.is_kind(ty, Kind::Number) || self.assignable(ty, numeric)
    }

    /// Whether every value of type `ty` is known to be of one kind; a type parameter is what its constraint is.
    fn is_kind(&self, ty: TypeId, kind: Kind) -> bool {
        self.types.members(ty).into_iter().all(|member| match self.types.get(member) {
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => kind == Kind::Number,
            Type::BigInt | Type::BigIntLiteral(_) => kind == Kind::BigInt,
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => kind == Kind::Text,
            Type::Boolean | Type::BooleanLiteral(_) => kind == Kind::Boolean,
            Type::EnumMember { value, .. } => *value != member && self.is_kind(*value, kind),
            Type::Param(param) => self.types.constraint(*param).is_some_and(|c| c != member && self.is_kind(c, kind)),
            Type::Intersection(members) => members.iter().any(|part| self.is_kind(*part, kind)),
            Type::Never => true,
            Type::Utility { .. } => {
                self.types.bounds(member).is_some_and(|b| b.read != member && self.is_kind(b.read, kind))
            }
            _ => false,
        })
    }

    /// Whether every value of type `ty` is a text, which `+` joins with any other value.
    pub(crate) fn is_string_like(&self, ty: TypeId) -> bool {
        ty != well_known::NEVER && self.is_kind(self.read_as(ty), Kind::Text)
    }

    /// Whether some value of type `ty` is of kind `kind`; a type parameter counts as its constraint when `open`.
    fn holds(&self, ty: TypeId, kind: Kind, open: bool) -> bool {
        self.types.members(ty).into_iter().any(|member| match self.types.get(member) {
            Type::Never => false,
            Type::Intersection(parts) => parts.iter().any(|part| self.holds(*part, kind, open)),
            Type::Param(param) => {
                let bound = self.types.constraint(*param).filter(|bound| open && *bound != member);
                bound.is_some_and(|bound| self.holds(bound, kind, open))
            }
            Type::Utility { .. } => {
                let read = self.types.bounds(member).map(|bounds| bounds.read);
                read.is_some_and(|read| open && read != member && self.holds(read, kind, open))
            }
            _ => self.is_kind(member, kind),
        })
    }

    /// Where `operator` is written between two operands.
    fn operator_place(&self, operator: &str, left: Span, right: Span) -> Span {
        let text = self.modules.get(self.file).map_or("", |module| module.text.as_str());
        let between = text.get(offset(left.hi) as usize..offset(right.lo) as usize).unwrap_or_default();
        let lo = left.hi + BytePos(u32::try_from(position(between, operator)).unwrap_or(0));
        Span { lo, hi: lo + BytePos(u32::try_from(operator.len()).unwrap_or(0)) }
    }
}

/// The position of `operator` in `text`, its comments left out.
fn position(text: &str, operator: &str) -> usize {
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        let comment = [("/*", "*/"), ("//", "\n")].into_iter().find(|(open, _)| rest.starts_with(open));
        if let Some((_, close)) = comment {
            at += rest.find(close).map_or(rest.len(), |end| end + close.len());
        } else if rest.starts_with(operator) {
            return at;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    0
}

/// The operator as it is written.
fn written(operation: Operation) -> String {
    format!("{}{}", operation.op.as_str(), if operation.assigns { "=" } else { "" })
}

/// The binary operator a compound assignment applies; `None` for `=`.
pub(crate) fn of_assignment(op: AssignOp) -> Option<BinaryOp> {
    Some(match op {
        AssignOp::Assign => return None,
        AssignOp::AddAssign => BinaryOp::Add,
        AssignOp::SubAssign => BinaryOp::Sub,
        AssignOp::MulAssign => BinaryOp::Mul,
        AssignOp::DivAssign => BinaryOp::Div,
        AssignOp::ModAssign => BinaryOp::Mod,
        AssignOp::LShiftAssign => BinaryOp::LShift,
        AssignOp::RShiftAssign => BinaryOp::RShift,
        AssignOp::ZeroFillRShiftAssign => BinaryOp::ZeroFillRShift,
        AssignOp::BitOrAssign => BinaryOp::BitOr,
        AssignOp::BitXorAssign => BinaryOp::BitXor,
        AssignOp::BitAndAssign => BinaryOp::BitAnd,
        AssignOp::ExpAssign => BinaryOp::Exp,
        AssignOp::AndAssign => BinaryOp::LogicalAnd,
        AssignOp::OrAssign => BinaryOp::LogicalOr,
        AssignOp::NullishAssign => BinaryOp::NullishCoalescing,
    })
}

/// The operation a binary expression makes.
pub(crate) fn of_binary(binary: &BinExpr) -> Operation {
    Operation { op: binary.op, assigns: false, at: binary.span() }
}
