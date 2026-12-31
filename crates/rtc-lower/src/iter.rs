//! `for…of` and spreads: over an array it is an index loop that reads the length again at each step, as the
//! iterator of an array does, over a string a loop over its code points, over a collection of `std` a loop with its cursor,
//! and over any other object the iterator protocol.

use rtc_analysis::escape::Region;
use rtc_ir::{BlockId, Type, Value};
use rtc_swc::ast::{ForHead, ForOfStmt, Pat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{Type as Checked, TypeId, well_known};

use crate::captures::names;
use crate::context::{FunctionCx, Lower};
use crate::destructure::Mode;
use crate::list_walks::Walked;
use crate::ssa::index;

impl FunctionCx<'_, '_> {
    pub fn for_of(&mut self, labels: Vec<String>, stmt: &ForOfStmt) -> Lower<()> {
        let (pat, mode): (&Pat, Mode) = match &stmt.left {
            ForHead::VarDecl(vars) => (&vars.decls[0].name, Mode::Declare),
            ForHead::Pat(pat) => (pat, Mode::Assign),
            ForHead::UsingDecl(using) => (&using.decls[0].name, Mode::Declare),
        };
        let walk = self.list_walk(stmt)?;
        if let Some((list, Walked::Entries)) = walk {
            let types = [self.checked(list)?];
            let source = self.expr(list)?;
            return self.building(stmt.span, |f| f.each_pair(labels, stmt, source, &types));
        }
        let step = |f: &mut Self, value: Value, types: &[TypeId], next: BlockId, exit: BlockId| {
            if mode == Mode::Declare {
                // The names of each step are new variables, which the closures of that step keep.
                names(pat).into_iter().try_for_each(|ident| f.open(ident).map(|_| ()))?;
            }
            f.bind(pat, value, types, mode)?;
            let ForHead::UsingDecl(using) = &stmt.left else { return f.loop_body(labels, &stmt.body, next, exit) };
            f.using_each((using, value, types), (next, exit), |f, next, exit| {
                f.loop_body(labels, &stmt.body, next, exit)
            })
        };
        if stmt.is_await {
            return self.building(stmt.span, |f| f.each_awaited(stmt, step));
        }
        let right = walk.map_or(&*stmt.right, |(list, _)| list);
        let types = [self.checked(right)?];
        let source = self.expr(right)?;
        self.building(stmt.span, |f| match walk {
            Some((_, Walked::Keys)) => f.each_index(source, 0, |f, at, next, exit| {
                let number = f.whole_number(at);
                step(f, number, &[well_known::NUMBER], next, exit)
            }),
            _ => f.each(source, &types, right.span(), step),
        })
    }

    /// Runs `body` with each value of `source`, of one of the checker's types `types`, and the types of the value. `next`
    /// is where the body goes on with the following one, and `exit` where it stops.
    fn each(
        &mut self,
        source: Value,
        types: &[TypeId],
        span: Span,
        body: impl FnOnce(&mut Self, Value, &[TypeId], BlockId, BlockId) -> Lower<()>,
    ) -> Lower<()> {
        let ty = self.ty(source);
        match &ty {
            // The list of a `[]`: no value is of the type of its elements, and the body has nothing to run with.
            Type::Array(element)
                if **element == Type::Undefined && self.cx.element_types(types, 0) == [well_known::NEVER] =>
            {
                Ok(())
            }
            Type::Array(element) => self.each_index(source, 0, |f, at, next, exit| {
                let value = f.element(source, at, element);
                f.read_at(value, (source, at));
                let types = f.cx.element_types(types, 0);
                body(f, value, &types, next, exit)
            }),
            Type::Str => {
                self.each_symbol(source, |f, value, next, exit| body(f, value, &[well_known::STRING], next, exit))
            }
            Type::Struct(_) if self.cx.is_tuple(&ty) => {
                let (parts, types) = self.tuple_parts(source, types, span)?;
                self.each(parts, &types, span, body)
            }
            Type::Struct(_) | Type::Ptr => {
                if let Some(cursor) = self.cursor(source, types, span)? {
                    return self.each_entry(&cursor, body);
                }
                let iterator = self.iterator(source, types, span)?;
                let types = iterator.values().to_vec();
                self.each_value(&iterator, |f, value, next, exit| body(f, value, &types, next, exit))
            }
            Type::Union(_) => {
                let values = self.any_iterable(source, types, span)?;
                self.each(values, types, span, body)
            }
            _ => self.fail(span, "the values of this value"),
        }
    }

    /// An array with the elements of `tuple`, and the checker's type of the array.
    fn tuple_parts(&mut self, tuple: Value, types: &[TypeId], span: Span) -> Lower<(Value, Vec<TypeId>)> {
        let ty = self.ty(tuple);
        let size = self.cx.tuple_size(&ty).unwrap_or_default();
        let of: Vec<TypeId> = (0..size).flat_map(|position| self.cx.element_types(types, position)).collect();
        let fields: Vec<Type> = (0..size).map(|position| self.cx.field_of(&ty, position)).collect();
        let element = self.cx.union(&fields);
        let capacity = self.int(Type::I64, i64::from(index(size)));
        let parts = self.new_array(&element, capacity, Region::Both);
        for (position, ty) in fields.into_iter().enumerate() {
            let value = self.load_field(tuple, index(position), ty);
            self.append_value(parts, value, span)?;
        }
        let list = {
            let mut types = self.cx.shared.types.borrow_mut();
            let element = types.union(&of);
            types.intern(Checked::Array { element, readonly: false })
        };
        Ok((parts, vec![list]))
    }

    /// Appends to `target` the values of `source`, of one of the checker's types `types`.
    pub fn append(&mut self, target: Value, source: Value, types: &[TypeId], span: Span) -> Lower<()> {
        // The array of a `[]` without a type has no elements.
        if self.ty(source) == Type::array(Type::Undefined)
            && matches!(self.ty(target), Type::Array(element) if !self.cx.fits(&Type::Undefined, &element))
        {
            return Ok(());
        }
        self.each(source, types, span, |f, value, _, _, _| f.append_value(target, value, span))
    }

    /// Appends `value` to `target`, as its elements are.
    pub fn append_value(&mut self, target: Value, value: Value, span: Span) -> Lower<()> {
        let Type::Array(element) = self.ty(target) else { return self.fail(span, "a list that is not an array") };
        let value = self.fitted(value, &element, span)?;
        self.push(target, value);
        Ok(())
    }
}
