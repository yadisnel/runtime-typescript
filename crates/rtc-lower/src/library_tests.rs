//! `value instanceof C` for the constructors of the library that are no class of `std/` (007 FR-003): `Array`, `Promise`,
//! `Object` and the ones of the primitives. The language has no `Function` (`strict::function-constructor`).

use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;

use crate::context::{FunctionCx, Lower};

/// A constructor of the library whose instances the representation of a value tells.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Library {
    Array,
    Promise,
    Object,
    /// `String` and the others: no value of rt is the object of a primitive.
    Wrapper,
}

fn library(name: &str) -> Option<Library> {
    Some(match name {
        "Array" => Library::Array,
        "Promise" => Library::Promise,
        "Object" => Library::Object,
        "BigInt" | "Boolean" | "Number" | "String" | "Symbol" => Library::Wrapper,
        _ => return None,
    })
}

fn is_primitive(ty: &Type) -> bool {
    !matches!(ty, Type::Ptr | Type::Struct(_) | Type::Array(_) | Type::Closure(_) | Type::Promise(_))
}

impl FunctionCx<'_, '_> {
    /// Whether `value`, the one of `left`, is an instance of `class`, a constructor of the library.
    pub fn instance_of_library(&mut self, value: Value, left: &Expr, class: &Expr) -> Lower<Value> {
        let named = match crate::exprs::bare(class) {
            Expr::Ident(name) if self.cx.named(class).is_none() => library(&name.sym),
            _ => None,
        };
        match named {
            Some(Library::Array) => {
                let types = self.cx.program().type_of(self.cx.file, left).map(|ty| self.cx.concrete(ty));
                self.is_list(value, types.as_slice(), false)
            }
            Some(Library::Promise) => self.is_promise(value),
            Some(Library::Object) => Ok(self.holds(value, |ty| !is_primitive(ty))),
            Some(Library::Wrapper) => Ok(self.boolean(false)),
            None => self.fail(class.span(), "an `instanceof` of this value"),
        }
    }

    pub fn is_promise(&mut self, value: Value) -> Lower<Value> {
        let ty = self.ty(value);
        if let Type::Union(_) = ty {
            return self.per_member(value, &Type::I1, |f, inner, _| f.is_promise(inner).map(Some));
        }
        if self.cx.is_view(&ty) {
            let whole = self.seen_through(value);
            return self.is_promise(whole);
        }
        if ty == Type::Ptr {
            let shown = Type::promise(self.cx.unknown());
            let promise = self.cast(value, &shown);
            return Ok(self.body.emit(Op::PromiseOf { promise, value: None }, Type::I1));
        }
        Ok(self.boolean(matches!(ty, Type::Promise(_))))
    }
}
