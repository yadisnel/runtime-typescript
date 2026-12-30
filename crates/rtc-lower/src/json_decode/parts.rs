//! The decoders of the types with parts: objects, arrays, tuples and unions.

use rtc_analysis::escape::Region as Decision;
use rtc_analysis::validated::{Asked, Kind};
use rtc_ir::inst::{Edge, IntCond};
use rtc_ir::{BlockId, Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Property, TypeId};

use super::{
    BOOLEAN, DEPTH, FIRST_NAME, Found, Goal, LIST, MARK, NO_VALUE, NULL, NUMBER, Names, OBJECT, Reading, TEXT,
    kind_in_text, lines_of,
};
use crate::body::{Var, to};
use crate::context::{FunctionCx, Lower};
use crate::objects::{Building, Made};
use crate::ssa::index;
use crate::validate_schema::pointer;

impl FunctionCx<'_, '_> {
    pub(super) fn read_object(
        &mut self,
        goal: Goal<'_>,
        properties: &[Property],
        reading: Reading,
        names: Names,
    ) -> Lower<()> {
        let (mark, before) = self.enter_in_text(goal, OBJECT, reading)?;
        let shape = self.cx.shapes().validated.get(&goal.asked.ty).copied();
        let all = self.cx.shared.types.borrow().declared_properties(goal.asked.ty);
        let building = self.build_in(shape.map(|shape| Made { shape, properties: all }), Decision::Heap, goal.span)?;
        let mut seen: Vec<Option<Var>> = Vec::new();
        for property in properties {
            let var = (!property.optional).then(|| self.body.var(Type::I1));
            if let Some(var) = var {
                let no = self.boolean(false);
                self.body.set(var, no);
            }
            seen.push(var);
        }
        self.read_fields((&building, goal.span), properties, reading, (names, &seen))?;
        for (property, seen) in properties.iter().zip(seen) {
            if let Some(var) = seen {
                self.check_there((&building, goal.span), property, reading, (mark, var))?;
            }
        }
        let made = self.cast(building.object, &Type::Ptr);
        self.return_read(goal, made, reading, (mark, before))
    }

    /// Reads the fields of the object that was entered into `building`, and notes in `seen` those that must be there.
    fn read_fields(
        &mut self,
        (building, span): (&Building, Span),
        properties: &[Property],
        reading: Reading,
        (names, seen): (Names, &[Option<Var>]),
    ) -> Lower<()> {
        let head = self.body.block();
        self.body.jump(head);
        self.body.go_to(head);
        let exit = self.when_more(reading);
        let known = match names {
            Names::Own => self.string(&lines_of(properties)),
            Names::Given { names, .. } => names,
        };
        let place = self.read_with("rt_json_read_place", reading, &[known]);
        let other = self.body.block();
        let blocks: Vec<BlockId> = properties.iter().map(|_| self.body.block()).collect();
        let cases = (FIRST_NAME..).zip(&blocks).map(|(place, block)| (place, to(*block))).collect::<Vec<(i64, Edge)>>();
        self.body.end(Op::Switch { value: place, default: to(other), cases });
        for ((property, block), seen) in properties.iter().zip(blocks).zip(seen) {
            self.body.go_to(block);
            let value = self.decoded(property.ty, reading, span)?;
            self.put(building, &property.name, value, span)?;
            if let Some(var) = seen {
                let yes = self.boolean(true);
                self.body.set(*var, yes);
            }
            self.body.jump(head);
        }
        self.body.go_to(other);
        if let Names::Given { is_strict, .. } = names {
            self.refuse_field(is_strict, reading)?;
        }
        self.read_with("rt_json_read_skip", reading, &[]);
        self.body.jump(head);
        self.body.go_to(exit);
        Ok(())
    }

    /// Checks that the text had `property`, which `var` says, in the object whose mark is `mark`. One that may be
    /// `undefined` is then.
    fn check_there(
        &mut self,
        (building, span): (&Building, Span),
        property: &Property,
        reading: Reading,
        (mark, var): (Value, Var),
    ) -> Lower<()> {
        let is_there = self.body.get(var);
        let missing = self.go_on_when(is_there);
        let next = self.body.at();
        self.body.go_to(missing);
        if self.cx.takes_undefined(property.ty) {
            let nothing = self.undefined();
            self.put(building, &property.name, nothing, span)?;
        } else {
            let expected = self.cx.expected(property.ty, span)?;
            let kind = self.int(Type::I64, NO_VALUE);
            let end = pointer(&property.name);
            self.note_found(reading, Found { mark, end: &end, code: "required", expected: &expected, kind })?;
        }
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Notes the field whose value comes next, which the type does not have, when `is_strict`.
    fn refuse_field(&mut self, is_strict: Value, reading: Reading) -> Lower<()> {
        let next = self.go_on_when(is_strict);
        let mark = self.reader_word(reading, MARK);
        let kind = self.read_with("rt_json_read_next", reading, &[]);
        self.note_found(reading, Found { mark, end: "", code: "unknownField", expected: "", kind })?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    pub(super) fn list_in_text(&mut self, goal: Goal<'_>, element: TypeId, reading: Reading) -> Lower<()> {
        let Type::Array(of) = goal.target else { return self.fail(goal.span, "this array of a decoder") };
        let (mark, before) = self.enter_in_text(goal, LIST, reading)?;
        let none = self.int(Type::I64, 0);
        let made = self.new_array(of, none, Decision::Heap);
        let head = self.body.block();
        self.body.jump(head);
        self.body.go_to(head);
        let exit = self.when_more(reading);
        let one = self.decoded(element, reading, goal.span)?;
        let one = self.fitted(one, of, goal.span)?;
        self.push(made, one);
        self.body.jump(head);
        self.body.go_to(exit);
        let (length, kind) = (self.length(made), self.int(Type::I64, LIST));
        let refinements = &goal.asked.refinements;
        let limits = [
            ("minLength", refinements.min_length, rtc_ir::inst::FloatCond::Ge),
            ("maxLength", refinements.max_length, rtc_ir::inst::FloatCond::Le),
        ];
        for (code, limit, cond) in limits {
            let Some(limit) = limit else { continue };
            let (count, known) = (self.as_number(length), self.number(limit));
            let is_right = self.float(cond, count, known);
            self.expect_in_text(is_right, reading, Found { mark, end: "", code, expected: &limit.to_string(), kind })?;
        }
        self.return_read(goal, made, reading, (mark, before))
    }

    pub(super) fn read_tuple(&mut self, goal: Goal<'_>, elements: &[TypeId], reading: Reading) -> Lower<()> {
        let (mark, before) = self.enter_in_text(goal, LIST, reading)?;
        let made = self.alloc(goal.target.clone(), Decision::Heap);
        let (short, done) = (self.body.block(), self.body.block());
        for (position, element) in elements.iter().enumerate() {
            let ended = self.when_more(reading);
            let here = self.body.at();
            self.body.go_to(ended);
            self.body.jump(short);
            self.body.go_to(here);
            let one = self.decoded(*element, reading, goal.span)?;
            let one = self.fitted(one, &self.cx.field_of(goal.target, position), goal.span)?;
            self.store_field(made, index(position), one);
        }
        let ended = self.when_more(reading);
        let size = elements.len().to_string();
        let kind = self.int(Type::I64, LIST);
        // The issue of a tuple of another length is the only one, as in a validator.
        self.body.effect(Op::ArrayTruncate { array: reading.parts, length: before });
        self.note_found(reading, Found { mark, end: "", code: "maxLength", expected: &size, kind })?;
        let head = self.body.block();
        self.body.jump(head);
        self.body.go_to(head);
        self.read_with("rt_json_read_skip", reading, &[]);
        let last = self.when_more(reading);
        self.body.jump(head);
        self.body.go_to(last);
        self.body.jump(done);
        self.body.go_to(ended);
        self.body.jump(done);
        self.body.go_to(short);
        let kind = self.int(Type::I64, LIST);
        self.body.effect(Op::ArrayTruncate { array: reading.parts, length: before });
        self.note_found(reading, Found { mark, end: "", code: "minLength", expected: &size, kind })?;
        self.body.jump(done);
        self.body.go_to(done);
        self.return_read(goal, made, reading, (mark, before))
    }

    /// Reads one of the types `members`: the kind of the value leaves a few of them, and then a literal, the property that
    /// tells them apart or the first one without issues says which.
    pub(super) fn read_union(&mut self, goal: Goal<'_>, members: &[TypeId], reading: Reading) -> Lower<()> {
        let span = goal.span;
        let asked = members.iter().map(|ty| self.cx.asked(*ty, span)).collect::<Lower<Vec<Asked>>>()?;
        if let Some(any) = asked.iter().find(|one| one.kind == Kind::Unknown) {
            let value = self.decoded(any.ty, reading, span)?;
            let value = self.convert(value, goal.target, span)?;
            self.body.end(Op::Return(Some(value)));
            return Ok(());
        }
        let place = (self.reader_word(reading, MARK), self.reader_word(reading, DEPTH));
        let kind = self.read_with("rt_json_read_next", reading, &[]);
        let is_unit = |kind: &Kind| kind.is_literal() || matches!(kind, Kind::Null | Kind::Undefined);
        let code = if asked.iter().all(|one| is_unit(&one.kind)) { "enum" } else { "type" };
        let mut words: Vec<String> = Vec::new();
        for word in asked.iter().map(|one| self.cx.word_in_text(one)) {
            if !words.contains(&word) {
                words.push(word);
            }
        }
        let expected = words.join(" | ");
        let found = Found { mark: place.0, end: "", code, expected: &expected, kind };
        for wanted in [NULL, BOOLEAN, NUMBER, TEXT, LIST, OBJECT] {
            let takes =
                |one: &&Asked| kind_in_text(&one.kind) == Some(wanted) || (wanted == TEXT && one.kind == Kind::Decimal);
            let group: Vec<&Asked> = asked.iter().filter(takes).collect();
            if group.is_empty() {
                continue;
            }
            let next = self.when_equal(kind, wanted);
            self.read_of_kind(goal, &group, reading, (place, found))?;
            self.body.go_to(next);
        }
        self.give_nothing(goal, reading, found)
    }

    /// Reads the next value, at `place`, as one of `group`, the members of a union that take its kind; `found` is the issue
    /// of a value that is none.
    fn read_of_kind(
        &mut self,
        goal: Goal<'_>,
        group: &[&Asked],
        reading: Reading,
        (place, found): ((Value, Value), Found<'_>),
    ) -> Lower<()> {
        let (known, others): (Vec<&Asked>, Vec<&Asked>) = group.iter().partition(|one| one.kind.is_literal());
        if let Some(first) = known.first() {
            let value = self.read_literal(kind_in_text(&first.kind), reading);
            for one in &known {
                let literal = self.only_value(&one.kind);
                let is_it = self.strict_equal(value, literal, goal.span)?;
                let next = self.go_on_when(is_it);
                self.return_as(goal, literal)?;
                self.body.go_to(next);
            }
            self.read_again_from(reading, place);
        }
        match others.as_slice() {
            [] => return self.give_nothing(goal, reading, found),
            [only] => {
                let value = self.decoded(only.ty, reading, goal.span)?;
                return self.return_as(goal, value);
            }
            _ => {}
        }
        if let Some((name, literals)) = self.cx.discriminant(&others, goal.span)? {
            self.read_discriminated(goal, (&others, &name, &literals), reading, place)?;
        } else {
            for one in &others {
                let none = self.int(Type::I64, 0);
                let parts = self.new_array(&Type::Str, none, Decision::Heap);
                let value = self.decoded(one.ty, Reading { parts, ..reading }, goal.span)?;
                let (length, none) = (self.length(parts), self.int(Type::I64, 0));
                let is_right = self.compare(IntCond::Eq, length, none);
                let next = self.go_on_when(is_right);
                self.return_as(goal, value)?;
                self.body.go_to(next);
                self.read_again_from(reading, place);
            }
        }
        self.give_nothing(goal, reading, found)
    }

    /// Reads an object as the one of `others` whose property `name` is the literal it has. It goes on, back at `place`,
    /// when it is none.
    fn read_discriminated(
        &mut self,
        goal: Goal<'_>,
        (others, name, literals): (&[&Asked], &str, &[Kind]),
        reading: Reading,
        place: (Value, Value),
    ) -> Lower<()> {
        let unknown = self.cx.unknown();
        let (head, after) = (self.body.block(), self.body.block());
        self.read_with("rt_json_read_enter", reading, &[]);
        self.body.jump(head);
        self.body.go_to(head);
        let exit = self.when_more(reading);
        let key = self.string(&name.replace('\\', "\\\\").replace('\n', "\\n"));
        let at = self.read_with("rt_json_read_place", reading, &[key]);
        let another = self.when_equal(at, FIRST_NAME);
        let told = self.read_unknown(reading);
        self.read_again_from(reading, place);
        for (one, literal) in others.iter().zip(literals) {
            let literal = self.only_value(literal);
            let literal = self.convert(literal, &unknown, goal.span)?;
            let is_it = self.strict_equal(told, literal, goal.span)?;
            let next = self.go_on_when(is_it);
            let value = self.decoded(one.ty, reading, goal.span)?;
            self.return_as(goal, value)?;
            self.body.go_to(next);
        }
        self.body.jump(after);
        self.body.go_to(another);
        self.read_with("rt_json_read_skip", reading, &[]);
        self.body.jump(head);
        self.body.go_to(exit);
        self.read_again_from(reading, place);
        self.body.jump(after);
        self.body.go_to(after);
        Ok(())
    }

    fn read_again_from(&mut self, reading: Reading, (mark, depth): (Value, Value)) {
        let reader = self.cast(reading.reader, &Type::Ptr);
        self.call_runtime("rt_json_read_back", vec![reader, mark, depth]);
    }

    fn return_as(&mut self, goal: Goal<'_>, value: Value) -> Lower<()> {
        let value = self.convert(value, goal.target, goal.span)?;
        self.body.end(Op::Return(Some(value)));
        Ok(())
    }
}
