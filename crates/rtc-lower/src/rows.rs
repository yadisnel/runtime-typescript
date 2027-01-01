//! The two functions of `std/sql/native.ts` that know a row type: `rowFields<Row, Classes>()` gives the
//! type and the name of each field, for the driver, and `rowOf<Row, Classes>(cells, lists, refuse)` makes a row from
//! the values of its fields in that order.
//!
//! The driver checked every value against its type, so a cell is what its field asks. Two things are left for here: the
//! rules that only the program has, as those of `"open" | "closed"`, and the shape of an object that came as JSON.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::rows::{Column, Held, column};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId};

use crate::building::Made;
use crate::context::{FunctionCx, Lower};
use crate::ssa::index;
use crate::validate_gen::Walk;

/// What the fields of a row are made from.
#[derive(Clone, Copy)]
struct Cells<'t> {
    /// The lists of the row. The cell of a field that is a list has the place of its own.
    lists: Value,
    /// The function that throws for a value that is not of the type of its field.
    refuse: Value,
    /// The field.
    name: &'t str,
    span: Span,
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of the two functions.
    pub fn about_row(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let [row, classes, ..] = self.cx.given(span)[..] else { return self.fail(span, "the row of no type") };
        let fields = self.row_fields(row, classes, span)?;
        let args = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        match (name, args.as_slice()) {
            ("rowFields", []) => {
                let lines: Vec<String> =
                    fields.iter().map(|(field, column)| format!("{} {}", column.text(), field.name)).collect();
                Ok(self.string(&lines.join("\n")))
            }
            ("rowOf", [cells, lists, refuse]) => {
                self.row_of((row, &fields), *cells, Cells { lists: *lists, refuse: *refuse, name: "", span })
            }
            _ => self.fail(span, format!("the arguments of `{name}`")),
        }
    }

    /// The fields of the type `row`, each with its column.
    fn row_fields(&self, row: TypeId, classes: TypeId, span: Span) -> Lower<Vec<(Property, Column)>> {
        let types = &mut *self.cx.shared.types.borrow_mut();
        let mut fields = Vec::new();
        for property in types.declared_properties(row) {
            if property.name.contains('\n') {
                return self.fail(span, "a column with a line feed in its name");
            }
            match column(self.cx.program(), types, property.ty, classes) {
                Ok(column) => fields.push((property, column)),
                Err(wrong) => {
                    let (name, wrong) = (&property.name, types.display(wrong));
                    return self.fail(span, format!("the column `{name}` of a row with the type `{wrong}`"));
                }
            }
        }
        Ok(fields)
    }

    fn row_of(&mut self, (row, fields): (TypeId, &[(Property, Column)]), cells: Value, of: Cells<'_>) -> Lower<Value> {
        let Type::Array(cell) = self.ty(cells) else { return self.fail(of.span, "the cells of a row") };
        let shape = self.cx.shapes().validated.get(&row).copied();
        if shape.is_none() && fields.is_empty() {
            // The statement of a `void` has no columns, so nobody asks for its rows.
            return Ok(self.undefined());
        }
        let properties = fields.iter().map(|(property, _)| property.clone()).collect();
        let building = self.build_in(shape.map(|shape| Made { shape, properties }), Decision::Heap, of.span)?;
        for (position, (property, column)) in fields.iter().enumerate() {
            let Some((_, target)) = building.fields.iter().find(|(name, _)| *name == property.name).cloned() else {
                return self.fail(of.span, format!("the field `{}`", property.name));
            };
            let at = self.int(Type::I64, i64::from(index(position)));
            let value = self.element(cells, at, &cell);
            let value = self.column_value(value, column, &target, Cells { name: &property.name, ..of })?;
            self.put(&building, &property.name, value, of.span)?;
        }
        Ok(self.cast(building.object, &Type::Ptr))
    }

    /// The value of a field of type `target` that takes `column`.
    fn column_value(&mut self, cell: Value, column: &Column, target: &Type, of: Cells<'_>) -> Lower<Value> {
        if !column.is_nullable {
            return self.present_column(cell, column, target, of);
        }
        let is_null = self.holds(cell, |member| *member == Type::Null);
        let (null, there) = (self.body.block(), self.body.block());
        let (join, value) = self.join(target.clone());
        self.body.branch(is_null, null, there);
        self.body.go_to(null);
        let takes_null = self.cx.members(target).contains(&Type::Null);
        let nothing = if takes_null { self.body.emit(Op::Null, Type::Null) } else { self.undefined() };
        let nothing = self.convert(nothing, target, of.span)?;
        self.body.jump_with(join, nothing);
        self.body.go_to(there);
        let made = self.present_column(cell, column, target, of)?;
        self.body.jump_with(join, made);
        self.body.go_to(join);
        Ok(value)
    }

    fn present_column(&mut self, cell: Value, column: &Column, target: &Type, of: Cells<'_>) -> Lower<Value> {
        let made = match &column.held {
            Held::Same => cell,
            Held::List(element) => self.listed_column(cell, column, element, of)?,
            Held::Checked | Held::Json => self.checked_column(cell, column, of)?,
        };
        self.convert(made, target, of.span)
    }

    /// The value of a type that has rules of its own, or `refuse` throws.
    fn checked_column(&mut self, cell: Value, column: &Column, of: Cells<'_>) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let value = self.convert(cell, &unknown, of.span)?;
        let depth = self.int(Type::I64, 0);
        let walk = Walk { notes: None, depth, refine: None, work: None };
        let walk = self.with_limit(walk, column.ty, of.span)?;
        let is_right = self.is_valid(value, column.ty, walk, of.span)?;
        let (wrong, next) = (self.body.block(), self.body.block());
        self.body.branch(is_right, next, wrong);
        self.body.go_to(wrong);
        let name = self.string(of.name);
        self.body.effect(Op::CallIndirect { closure: of.refuse, args: vec![name] });
        self.body.end(Op::Unreachable);
        self.body.go_to(next);
        self.made_of(value, column.ty, None, of.span)
    }

    fn listed_column(&mut self, cell: Value, column: &Column, element: &Column, of: Cells<'_>) -> Lower<Value> {
        let target = self.cx.value_type(column.ty, of.span)?;
        let (Type::Array(held), Type::Array(list)) = (&target, self.ty(of.lists)) else {
            return self.fail(of.span, "the list of a column");
        };
        let Type::Array(inner) = &*list else { return self.fail(of.span, "the lists of a row") };
        let place = self.payload(cell, &Type::I32);
        let place = self.widened(place, &Type::I64);
        let cells = self.element(of.lists, place, &list);
        let length = self.length(cells);
        let made = self.new_array(held, length, Decision::Heap);
        self.each_below(length, |f, at| {
            let one = f.element(cells, at, inner);
            let one = f.column_value(one, element, held, of)?;
            f.push(made, one);
            Ok(())
        })?;
        Ok(made)
    }
}
