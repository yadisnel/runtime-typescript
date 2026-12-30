//! The validators of `rt:validate` (048 FR-002): for each type, a function that says whether a value of type `unknown`
//! is one, and another that notes every problem. The first stops at the first problem and allocates nothing. The second
//! runs only when the first said no.

use rtc_analysis::json_schema::{self, literal_text, shown};
use rtc_analysis::text_forms::asked_of_texts;
use rtc_analysis::validated::{Asked, Classes, FROM_VALUES, Kind, Refinements, asked_with};
use rtc_ir::inst::{BinaryOp, FloatCond, IntCond, IntOp, Overflow, UnaryOp};
use rtc_ir::{BlockId, Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{Interner, Property, TypeId, well_known};
use rtc_types::ir::Program;

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::operators::type_name;
use crate::validate_wide::wide;

/// How many levels of objects and arrays a value may have.
const MOST_LEVELS: i64 = 64;
/// How many issues a validation notes at most.
pub(crate) const MOST_ISSUES: i64 = 100;
/// The texts that an issue is noted with: its path, its code, what was expected, the kind of the value and the message
/// of a refinement of the program.
pub(crate) const PARTS_OF_ISSUE: i64 = 5;
/// What `rt_string_trim` takes for the start and the end of a string.
const BOTH_SIDES: i64 = 3;

/// What the code of a validator has at hand.
#[derive(Clone, Copy)]
pub(crate) struct Walk {
    /// Where the issues go and the path of the value; none in the function that only says whether the value is right. In
    /// a text the path is how many marks of its index are before the value, an integer.
    pub notes: Option<(Value, Value)>,
    /// The levels above the value.
    pub depth: Value,
    /// The function that runs a refinement of the program; none after a type guard, which answers for them.
    pub refine: Option<Value>,
}

/// How a check goes on, and the block after a problem where the function notes it.
pub(crate) type To = (Walk, Option<BlockId>);

/// What an issue says.
#[derive(Clone, Copy)]
pub(crate) struct Issue<'t> {
    pub code: &'t str,
    pub expected: &'t str,
    /// The value that is wrong.
    pub value: Value,
}

/// The end of a JSON pointer for the property `name` (RFC 6901).
pub(crate) fn pointer(name: &str) -> String {
    format!("/{}", name.replace('~', "~0").replace('/', "~1"))
}

impl ModuleCx<'_> {
    /// What the type `ty` asks of a value.
    pub fn asked(&self, ty: TypeId, span: Span) -> Lower<Asked> {
        // The commands refuse an object of a class where the function of the library takes none.
        self.asked_by(|program, types, ty| asked_with(program, types, ty, Classes::Taken), ty, span)
    }

    /// The text of the JSON Schema of `ty`.
    pub fn schema_text(&self, ty: TypeId, span: Span) -> Lower<String> {
        let types = &mut *self.shared.types.borrow_mut();
        let found = json_schema::schema_text(self.program(), types, ty);
        found.or_else(|wrong| self.fail(span, format!("a validator of the type `{}`", types.display(wrong))))
    }

    /// The same for an object that is made of texts.
    pub fn asked_of_texts(&self, ty: TypeId, span: Span) -> Lower<Asked> {
        self.asked_by(asked_of_texts, ty, span)
    }

    fn asked_by(
        &self,
        find: fn(&Program, &mut Interner, TypeId) -> Result<Asked, TypeId>,
        ty: TypeId,
        span: Span,
    ) -> Lower<Asked> {
        let types = &mut *self.shared.types.borrow_mut();
        let found = find(self.program(), types, ty);
        found.or_else(|wrong| self.fail(span, format!("a validator of the type `{}`", types.display(wrong))))
    }
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of the natives of `std/validate/native.ts` and of `std/web/native.ts`.
    pub fn about_validation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let Some(ty) = self.cx.given(span).first().copied() else { return self.fail(span, "a validator of no type") };
        let mut values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        if let ("isValid" | "issuesOf" | "madeOf", Some(value)) = (name, values.first_mut()) {
            // A value written in the call, such as `undefined`, has a type of its own.
            let unknown = self.cx.unknown();
            *value = self.convert(*value, &unknown, span)?;
        }
        let depth = self.int(Type::I64, 0);
        match (name, values.as_slice()) {
            ("schemaText", []) => {
                let text = self.cx.schema_text(ty, span)?;
                Ok(self.string(&text))
            }
            ("isValid", [value, refine]) => {
                self.is_valid(*value, ty, Walk { notes: None, depth, refine: Some(*refine) }, span)
            }
            ("issuesOf", [value, issues, refine]) => {
                let path = self.string("");
                let walk = Walk { notes: Some((*issues, path)), depth, refine: Some(*refine) };
                self.note_issues(*value, ty, walk, span)?;
                Ok(self.undefined())
            }
            ("fromTexts", [texts, number, whole, issues, refine]) => {
                self.object_from(ty, [*texts, *number, *whole, *issues, *refine], span)
            }
            (FROM_VALUES, [value]) => self.object_of_values(ty, *value, span),
            ("fieldValues", [value]) => self.values_of(ty, *value, span),
            ("fieldKeys" | "requiredKeys", []) => Ok(self.keys_of(ty, name == "requiredKeys")),
            ("madeOf", [value, refine]) => self.made_of(*value, ty, Some(*refine), span),
            _ => self.fail(span, format!("the arguments of `{name}`")),
        }
    }

    /// Whether `value`, an `unknown`, is a `ty`. The function of the type tells it.
    pub fn is_valid(&mut self, value: Value, ty: TypeId, walk: Walk, span: Span) -> Lower<Value> {
        let asked = self.cx.asked(ty, span)?;
        if let Some(found) = self.told_at_once(value, &asked, span)? {
            return Ok(found);
        }
        let quiet = Walk { notes: None, ..walk };
        let function = self.checker(&asked, quiet, span)?;
        let args = [value, walk.depth].into_iter().chain(walk.refine).collect();
        Ok(self.call_op(Op::Call { function, args }, Type::I1))
    }

    /// Whether `value` is what `asked` asks, when the kind of the value says it.
    fn told_at_once(&mut self, value: Value, asked: &Asked, span: Span) -> Lower<Option<Value>> {
        if !asked.refinements.is_empty() {
            return Ok(None);
        }
        let kind = match &asked.kind {
            Kind::Unknown => return Ok(Some(self.boolean(true))),
            Kind::Null => Type::Null,
            Kind::Undefined => Type::Undefined,
            Kind::Boolean => Type::I1,
            Kind::Number => return Ok(Some(self.is_any_number(value))),
            Kind::Text => Type::Str,
            Kind::Instance(_) | Kind::Decimal => {
                return self.is_a(value, (well_known::UNKNOWN, asked.ty), span).map(Some);
            }
            literal if literal.is_literal() => {
                let literal = self.only_value(literal);
                return self.strict_equal(value, literal, span).map(Some);
            }
            _ => return Ok(None),
        };
        Ok(Some(self.holds(value, |member| *member == kind)))
    }

    /// The value of a literal type.
    pub fn only_value(&mut self, kind: &Kind) -> Value {
        match kind {
            Kind::TextLiteral(text) => self.string(text),
            Kind::NumberLiteral(bits) => self.number(f64::from_bits(*bits)),
            Kind::BooleanLiteral(value) => self.boolean(*value),
            _ => self.undefined(),
        }
    }

    fn note_issues(&mut self, value: Value, ty: TypeId, walk: Walk, span: Span) -> Lower<()> {
        let asked = self.cx.asked(ty, span)?;
        let function = self.checker(&asked, walk, span)?;
        let notes = walk.notes.into_iter().flat_map(|(issues, path)| [issues, path]);
        let args = [value].into_iter().chain(notes).chain([walk.depth]).chain(walk.refine).collect();
        self.body.effect(Op::Call { function, args });
        Ok(())
    }

    /// The name of the function that checks what `asked` asks, for calls with what `walk` has. It is made the first
    /// time.
    fn checker(&mut self, asked: &Asked, walk: Walk, span: Span) -> Lower<String> {
        let notes = walk.notes.is_some();
        let what = if notes { "issues" } else { "valid" };
        let with = if walk.refine.is_some() { "" } else { ".plain" };
        let short = self.cx.short_name(asked.ty);
        let name = format!("{}#@{what}{with}.{short}", self.cx.out.name);
        if !self.cx.made.insert(name.clone()) {
            return Ok(name);
        }
        let mut params = vec![self.cx.unknown()];
        if notes {
            params.extend([Type::array(Type::Str), Type::Str]);
        }
        params.push(Type::I64);
        params.extend(walk.refine.map(|refine| self.ty(refine)));
        let signature = Signature::new(params, if notes { Type::Void } else { Type::I1 });
        emit(self.cx, name.clone(), span, &signature, None, |f, params| {
            let (value, rest) = (params[0], &params[1..]);
            let (notes, rest) = if notes { (Some((rest[0], rest[1])), &rest[2..]) } else { (None, rest) };
            let walk = Walk { notes, depth: rest[0], refine: rest.get(1).copied() };
            f.check(value, asked, walk, span)?;
            let yes = if notes.is_some() { None } else { Some(f.boolean(true)) };
            f.body.end(Op::Return(yes));
            Ok(())
        })?;
        Ok(name)
    }

    /// Checks `value` where it is part of another: with the function of its type when it has parts.
    fn check_part(&mut self, value: Value, ty: TypeId, walk: Walk, span: Span) -> Lower<()> {
        let asked = self.cx.asked(ty, span)?;
        if !asked.kind.is_nested() && !matches!(asked.kind, Kind::Union(_)) {
            return self.check(value, &asked, walk, span);
        }
        if walk.notes.is_some() {
            return self.note_issues(value, ty, walk, span);
        }
        let is_right = self.is_valid(value, ty, walk, span)?;
        self.require(is_right, (walk, None), Issue { code: "", expected: "", value })
    }

    /// Checks `value` against `asked`. The code goes on when it is right, and also when it is not in a function that
    /// notes issues.
    fn check(&mut self, value: Value, asked: &Asked, walk: Walk, span: Span) -> Lower<()> {
        let done = walk.notes.map(|_| self.body.block());
        let before = walk.notes.filter(|_| !asked.refinements.custom.is_empty()).map(|(issues, _)| self.length(issues));
        let to = (walk, done);
        let mut value = value;
        match &asked.kind {
            Kind::Unknown => {}
            Kind::Text => value = self.check_text(value, asked, to, span)?,
            Kind::Number | Kind::Native(_) => self.check_number(value, asked, to, span)?,
            Kind::Object(properties) => self.check_object(value, properties, to, span)?,
            Kind::List(element) => self.check_list(value, *element, asked, to, span)?,
            Kind::Tuple(elements) => self.check_tuple(value, elements, to, span)?,
            Kind::Union(members) => self.check_union(value, members, to, span)?,
            literal if literal.is_literal() => {
                let known = self.only_value(literal);
                let is_it = self.strict_equal(value, known, span)?;
                self.require(is_it, to, Issue { code: "enum", expected: &literal_text(literal), value })?;
            }
            simple => {
                let plain = Asked { refinements: Refinements::default(), ..asked.clone() };
                let is_it = self.told_at_once(value, &plain, span)?;
                let is_it = is_it.unwrap_or_else(|| self.boolean(false));
                self.require(is_it, to, Issue { code: "type", expected: shown(simple), value })?;
            }
        }
        for name in &asked.refinements.custom {
            self.check_custom(value, name, (walk, done), before)?;
        }
        if let Some(done) = done {
            self.body.jump(done);
            self.body.go_to(done);
        }
        Ok(())
    }

    /// Goes on where `is_right` holds. Where it does not, the function returns `false`, or it notes `issue` and goes
    /// to `done`; without one it goes on too.
    pub fn require(&mut self, is_right: Value, (walk, done): (Walk, Option<BlockId>), issue: Issue<'_>) -> Lower<()> {
        let (next, wrong) = (self.body.block(), self.body.block());
        self.body.branch(is_right, next, wrong);
        self.body.go_to(wrong);
        if let Some((issues, path)) = walk.notes {
            let message = self.string("");
            self.note((issues, path), issue, message)?;
            self.body.jump(done.unwrap_or(next));
        } else {
            let no = self.boolean(false);
            self.body.end(Op::Return(Some(no)));
        }
        self.body.go_to(next);
        Ok(())
    }

    /// Adds `issue` with the function that does it, unless there are too many.
    pub(crate) fn note(&mut self, (issues, path): (Value, Value), issue: Issue<'_>, message: Value) -> Lower<()> {
        let is_mark = self.ty(path) == Type::I64;
        let name = format!("{}#@issue{}", self.cx.out.name, if is_mark { "_at" } else { "" });
        let (code, expected) = (self.string(issue.code), self.string(issue.expected));
        let args = vec![issues, path, code, expected, issue.value, message];
        if self.cx.made.insert(name.clone()) {
            let params = args.iter().map(|arg| self.ty(*arg)).collect();
            let signature = Signature::new(params, Type::Void);
            emit(self.cx, name.clone(), self.source, &signature, None, |f, params| {
                let (issues, value) = (params[0], params[4]);
                let (room, full) = (f.body.block(), f.body.block());
                let (length, most) = (f.length(issues), f.int(Type::I64, MOST_ISSUES * PARTS_OF_ISSUE));
                let has_room = f.compare(IntCond::Slt, length, most);
                f.body.branch(has_room, room, full);
                f.body.go_to(room);
                let kind = f.kind_of(value)?;
                let path = if is_mark { f.text_of_native(params[1], REGION_HEAP) } else { params[1] };
                for part in [path, params[2], params[3], kind, params[5]] {
                    f.push(issues, part);
                }
                f.body.jump(full);
                f.body.go_to(full);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.body.effect(Op::Call { function: name, args });
        Ok(())
    }

    /// The word for the kind of `value`, an `unknown`.
    fn kind_of(&mut self, value: Value) -> Lower<Value> {
        self.per_member(value, &Type::Str, |f, inner, member| {
            if *member != Type::Ptr {
                return Ok(Some(f.string(crate::casts::kind_name(member))));
            }
            let is_list = f.is_list_object(inner);
            Ok(Some(f.either(is_list, &Type::Str, |f| f.string("array"), |f| f.string("object"))))
        })
    }

    /// Runs the refinement `name` of the program once nothing else is wrong in the value: `before` is how much was noted
    /// when its check started.
    pub fn check_custom(
        &mut self,
        value: Value,
        name: &str,
        (walk, done): (Walk, Option<BlockId>),
        before: Option<Value>,
    ) -> Lower<()> {
        let Some(refine) = walk.refine else { return Ok(()) };
        if let (Some(before), Some((issues, _)), Some(done)) = (before, walk.notes, done) {
            let now = self.length(issues);
            let is_clean = self.compare(IntCond::Eq, now, before);
            let clean = self.body.block();
            self.body.branch(is_clean, clean, done);
            self.body.go_to(clean);
        }
        let refinement = self.string(name);
        let ret = self.cx.union(&[Type::Str, Type::Null]);
        let message = self.call_op(Op::CallIndirect { closure: refine, args: vec![refinement, value] }, ret);
        let is_right = self.holds(message, |member| *member == Type::Null);
        let issue = Issue { code: "custom", expected: name, value };
        let Some(notes) = walk.notes else {
            self.require(is_right, (walk, done), issue)?;
            return Ok(());
        };
        let (next, wrong) = (self.body.block(), self.body.block());
        self.body.branch(is_right, next, wrong);
        self.body.go_to(wrong);
        let message = self.payload(message, &Type::Str);
        self.note(notes, issue, message)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Checks a string and gives it as the refinements see it: without the white space at its ends with `Trim`.
    fn check_text(&mut self, value: Value, asked: &Asked, to: (Walk, Option<BlockId>), span: Span) -> Lower<Value> {
        let is_text = self.holds(value, |member| *member == Type::Str);
        self.require(is_text, to, Issue { code: "type", expected: "string", value })?;
        let text = self.payload(value, &Type::Str);
        self.refine_text((text, value), asked, to.0, span)
    }

    /// Checks what `asked` asks of `text`, which `value` holds, and gives the value without what it says to trim.
    pub fn refine_text(
        &mut self,
        (mut text, mut value): (Value, Value),
        asked: &Asked,
        walk: Walk,
        span: Span,
    ) -> Lower<Value> {
        let refinements = &asked.refinements;
        if refinements.trim {
            text = self.trimmed(text);
            let unknown = self.cx.unknown();
            value = self.convert(text, &unknown, span)?;
        }
        let on = (walk, None);
        if refinements.min_length.is_some() || refinements.max_length.is_some() {
            let length = self.call_runtime("rt_text_graphemes", vec![text]);
            self.check_length(length, asked, on, value)?;
        }
        for pattern in &refinements.patterns {
            self.known_automaton(pattern, "u");
            let (source, flags, two) = (self.string(pattern), self.string("u"), self.int(Type::I64, 2));
            let found = self.call_runtime("rt_regex_test", vec![source, flags, text]);
            let is_found = self.compare(IntCond::Eq, found, two);
            self.require(is_found, on, Issue { code: "pattern", expected: pattern, value })?;
        }
        for format in &refinements.formats {
            let (name, none) = (self.string(format), self.int(Type::I8, 0));
            let found = self.call_runtime("rt_text_has_format", vec![text, name]);
            let is_one = self.compare(IntCond::Ne, found, none);
            self.require(is_one, on, Issue { code: "format", expected: format, value })?;
        }
        Ok(value)
    }

    /// `text` without the white space at its ends.
    pub fn trimmed(&mut self, text: Value) -> Value {
        let (both, region) = (self.int(Type::I32, BOTH_SIDES), self.int(Type::I8, REGION_HEAP));
        self.call_runtime("rt_string_trim", vec![text, both, region])
    }

    /// The `number` that `value` is, once it is one in the range of its type.
    pub fn number_in(&mut self, value: Value, asked: &Asked, to: To) -> Lower<Value> {
        let expected = shown(&asked.kind);
        let is_number = self.is_any_number(value);
        self.require(is_number, to, Issue { code: "type", expected, value })?;
        let number = self.number_held(value);
        let range = if let Kind::Native(native) = asked.kind { native.range() } else { None };
        if let Some((least, greatest)) = range {
            let is_right = self.is_whole(number, (exact(least), exact(greatest + 1)));
            self.require(is_right, to, Issue { code: "integer", expected, value })?;
        }
        Ok(number)
    }

    /// Checks the length of a string or of an array.
    fn check_length(&mut self, length: Value, asked: &Asked, to: (Walk, Option<BlockId>), value: Value) -> Lower<()> {
        let length = self.as_number(length);
        if let Some(least) = asked.refinements.min_length {
            let limit = self.number(least);
            let is_right = self.float(FloatCond::Ge, length, limit);
            self.require(is_right, to, Issue { code: "minLength", expected: &least.to_string(), value })?;
        }
        if let Some(most) = asked.refinements.max_length {
            let limit = self.number(most);
            let is_right = self.float(FloatCond::Le, length, limit);
            self.require(is_right, to, Issue { code: "maxLength", expected: &most.to_string(), value })?;
        }
        Ok(())
    }

    fn check_number(&mut self, value: Value, asked: &Asked, to: To, span: Span) -> Lower<()> {
        let number = match wide(asked) {
            Some(native) => self.wide_number(value, (asked, native), to, span)?,
            None => self.number_in(value, asked, to)?,
        };
        self.refine_number((number, value), asked, to.0)
    }

    /// Checks what `asked` asks of `number`, which `value` holds.
    pub fn refine_number(&mut self, (number, value): (Value, Value), asked: &Asked, walk: Walk) -> Lower<()> {
        let on = (walk, None);
        let refinements = &asked.refinements;
        if refinements.integer {
            let is_right = self.is_whole(number, (f64::MIN, f64::INFINITY));
            self.require(is_right, on, Issue { code: "integer", expected: "integer", value })?;
        }
        for (limit, cond, code) in [(refinements.min, FloatCond::Ge, "min"), (refinements.max, FloatCond::Le, "max")] {
            let Some(limit) = limit else { continue };
            let known = self.number(limit);
            let is_right = self.float(cond, number, known);
            self.require(is_right, on, Issue { code, expected: &limit.to_string(), value })?;
        }
        Ok(())
    }

    /// Whether `number` has no decimals and is in the range, whose end is out.
    pub fn is_whole(&mut self, number: Value, (from, end): (f64, f64)) -> Value {
        let (from, end) = (self.number(from), self.number(end));
        let (above, below) = (self.float(FloatCond::Ge, number, from), self.float(FloatCond::Lt, number, end));
        let truncated = self.body.emit(Op::Unary { op: UnaryOp::Fwhole, arg: number }, Type::F64);
        let is_whole = self.float(FloatCond::Eq, truncated, number);
        let inside = self.binary(BinaryOp::Band, above, below, Type::I1);
        self.binary(BinaryOp::Band, inside, is_whole, Type::I1)
    }

    /// Checks that `value` is an object or, when `is_list` asks for it, an array, and that it is not too deep; gives the
    /// object and the walk of its parts.
    fn enter(&mut self, value: Value, is_list: bool, to: (Walk, Option<BlockId>)) -> Lower<(Value, Walk)> {
        let expected = if is_list { "array" } else { "object" };
        let is_object = self.holds(value, |member| *member == Type::Ptr);
        self.require(is_object, to, Issue { code: "type", expected, value })?;
        let object = self.payload(value, &Type::Ptr);
        let found = self.is_list_object(object);
        let is_right = if is_list { found } else { self.not(found) };
        self.require(is_right, to, Issue { code: "type", expected, value })?;
        let (most, one) = (self.int(Type::I64, MOST_LEVELS), self.int(Type::I64, 1));
        let has_room = self.compare(IntCond::Slt, to.0.depth, most);
        self.require(has_room, to, Issue { code: "depth", expected: &MOST_LEVELS.to_string(), value })?;
        let depth = self.sum(to.0.depth, one);
        Ok((object, Walk { depth, ..to.0 }))
    }

    /// `walk` for the part of a value at `at`, the end of its path.
    fn inside(&mut self, walk: Walk, at: impl FnOnce(&mut Self) -> Value) -> Walk {
        let Some((issues, path)) = walk.notes else { return walk };
        let end = at(self);
        let path = self.join_text(path, end, REGION_HEAP);
        Walk { notes: Some((issues, path)), ..walk }
    }

    fn check_object(
        &mut self,
        value: Value,
        properties: &[Property],
        to: (Walk, Option<BlockId>),
        span: Span,
    ) -> Lower<()> {
        let (object, walk) = self.enter(value, false, to)?;
        for property in properties {
            let key = self.string(&property.name);
            let held = self.property_of(object, key, span)?;
            let walk = self.inside(walk, |f| f.string(&pointer(&property.name)));
            self.check_property(held, property, walk, span)?;
        }
        Ok(())
    }

    /// Checks `held`, what an object has in `property`: `undefined` when it has nothing.
    pub fn check_property(&mut self, held: Value, property: &Property, walk: Walk, span: Span) -> Lower<()> {
        let is_missing = self.holds(held, |member| *member == Type::Undefined);
        let (there, next) = (self.body.block(), self.body.block());
        if property.optional {
            self.body.branch(is_missing, next, there);
        } else if self.cx.takes_undefined(property.ty) {
            self.body.jump(there);
        } else {
            let is_there = self.not(is_missing);
            let expected = self.cx.expected(property.ty, span)?;
            let issue = Issue { code: "required", expected: &expected, value: held };
            self.require(is_there, (walk, Some(next)), issue)?;
            self.body.jump(there);
        }
        self.body.go_to(there);
        self.check_part(held, property.ty, walk, span)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    fn check_list(
        &mut self,
        value: Value,
        element: TypeId,
        asked: &Asked,
        to: (Walk, Option<BlockId>),
        span: Span,
    ) -> Lower<()> {
        let (object, walk) = self.enter(value, true, to)?;
        let list = self.unknown_list(object);
        let length = self.length(list);
        self.check_length(length, asked, (to.0, None), value)?;
        let unknown = self.cx.unknown();
        self.each_below(length, |f, at| {
            let held = f.element(list, at, &unknown);
            let walk = f.inside(walk, |f| f.index_pointer(at));
            f.check_part(held, element, walk, span)
        })
    }

    /// The end of the path of the element at `at`.
    fn index_pointer(&mut self, at: Value) -> Value {
        let (slash, digits) = (self.string("/"), self.text_of_native(at, REGION_HEAP));
        self.join_text(slash, digits, REGION_HEAP)
    }

    fn check_tuple(&mut self, value: Value, elements: &[TypeId], to: (Walk, Option<BlockId>), span: Span) -> Lower<()> {
        let (object, walk) = self.enter(value, true, to)?;
        let list = self.unknown_list(object);
        let size = i64::from(crate::ssa::index(elements.len()));
        let (length, known) = (self.length(list), self.int(Type::I64, size));
        for (code, cond) in [("minLength", IntCond::Sge), ("maxLength", IntCond::Sle)] {
            let is_right = self.compare(cond, length, known);
            self.require(is_right, to, Issue { code, expected: &size.to_string(), value })?;
        }
        let unknown = self.cx.unknown();
        for (position, element) in elements.iter().enumerate() {
            let at = self.int(Type::I64, i64::from(crate::ssa::index(position)));
            let held = self.element(list, at, &unknown);
            let walk = self.inside(walk, |f| f.string(&format!("/{position}")));
            self.check_part(held, *element, walk, span)?;
        }
        Ok(())
    }

    /// Checks `value` against a union: it is right when it is one of the members.
    fn check_union(&mut self, value: Value, members: &[TypeId], to: (Walk, Option<BlockId>), span: Span) -> Lower<()> {
        let (walk, done) = to;
        let right = self.body.block();
        for member in members {
            let is_one = self.is_valid(value, *member, walk, span)?;
            let next = self.body.block();
            self.body.branch(is_one, right, next);
            self.body.go_to(next);
        }
        if let Some(done) = done {
            let asked = members.iter().map(|ty| self.cx.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
            self.closest_member(value, &asked, (walk, done), span)?;
            let is_unit = |kind: &Kind| kind.is_literal() || matches!(kind, Kind::Null | Kind::Undefined);
            let code = if asked.iter().all(|one| is_unit(&one.kind)) { "enum" } else { "type" };
            let expected = expected_of(&asked);
            if let Some(notes) = walk.notes {
                let message = self.string("");
                self.note(notes, Issue { code, expected: &expected, value }, message)?;
            }
            self.body.jump(done);
        } else {
            let no = self.boolean(false);
            self.body.end(Op::Return(Some(no)));
        }
        self.body.go_to(right);
        Ok(())
    }

    /// Notes the issues of the member of a union that `value` was meant to be, and goes to `done`: the only one of its
    /// kind, or the one with its discriminant.
    fn closest_member(
        &mut self,
        value: Value,
        members: &[Asked],
        (walk, done): (Walk, BlockId),
        span: Span,
    ) -> Lower<()> {
        for held in [Type::F64, Type::Str] {
            let is_of = |kind: &Kind| match kind {
                Kind::Number | Kind::Native(_) => held == Type::F64,
                Kind::Text => held == Type::Str,
                _ => false,
            };
            let mut found = members.iter().filter(|one| is_of(&one.kind));
            let (Some(only), None) = (found.next(), found.next()) else { continue };
            let is_held = self.holds(value, |member| type_name(member) == type_name(&held));
            self.when_meant(is_held, value, only.ty, (walk, done), span)?;
        }
        let nested: Vec<&Asked> = members.iter().filter(|one| one.kind.is_nested()).collect();
        if nested.is_empty() {
            return Ok(());
        }
        let (inside, other) = (self.body.block(), self.body.block());
        let is_object = self.holds(value, |member| *member == Type::Ptr);
        self.body.branch(is_object, inside, other);
        self.body.go_to(inside);
        let object = self.payload(value, &Type::Ptr);
        let is_list = self.is_list_object(object);
        let (lists, objects): (Vec<&Asked>, Vec<&Asked>) =
            nested.into_iter().partition(|one| !matches!(one.kind, Kind::Object(_)));
        if let [only] = lists.as_slice() {
            self.when_meant(is_list, value, only.ty, (walk, done), span)?;
        }
        let is_plain = self.not(is_list);
        if let [only] = objects.as_slice() {
            self.when_meant(is_plain, value, only.ty, (walk, done), span)?;
        } else if let Some((name, known)) = self.cx.discriminant(&objects, span)? {
            let plain = self.body.block();
            self.body.branch(is_plain, plain, other);
            self.body.go_to(plain);
            let key = self.string(&name);
            let held = self.property_of(object, key, span)?;
            for (one, literal) in objects.iter().zip(&known) {
                let literal = self.only_value(literal);
                let is_it = self.strict_equal(held, literal, span)?;
                self.when_meant(is_it, value, one.ty, (walk, done), span)?;
            }
        }
        self.body.jump(other);
        self.body.go_to(other);
        Ok(())
    }

    /// Notes the issues of `value` as a `ty` where `is_meant` holds, and goes to `done`.
    fn when_meant(
        &mut self,
        is_meant: Value,
        value: Value,
        ty: TypeId,
        (walk, done): (Walk, BlockId),
        span: Span,
    ) -> Lower<()> {
        let (yes, next) = (self.body.block(), self.body.block());
        self.body.branch(is_meant, yes, next);
        self.body.go_to(yes);
        self.note_issues(value, ty, walk, span)?;
        self.body.jump(done);
        self.body.go_to(next);
        Ok(())
    }

    pub fn sum(&mut self, left: Value, right: Value) -> Value {
        self.body.emit(
            Op::Int { op: IntOp::Add, overflow: Overflow::Wrapping, unsigned: false, args: [left, right] },
            Type::I64,
        )
    }
}

impl ModuleCx<'_> {
    /// Whether `undefined` is a value of `ty`.
    pub fn takes_undefined(&self, ty: TypeId) -> bool {
        let members = self.type_members(self.concrete(ty));
        members.iter().any(|member| matches!(*member, well_known::UNDEFINED | well_known::UNKNOWN))
    }

    /// The words for what `ty` asks.
    pub fn expected(&self, ty: TypeId, span: Span) -> Lower<String> {
        let asked = self.asked(ty, span)?;
        let Kind::Union(members) = &asked.kind else { return Ok(expected_of(&[asked])) };
        let members = members.iter().map(|ty| self.asked(*ty, span)).collect::<Lower<Vec<_>>>()?;
        Ok(expected_of(&members))
    }

    /// The property that tells the object types `objects` apart, with its literal in each one.
    pub fn discriminant(&self, objects: &[&Asked], span: Span) -> Lower<Option<(String, Vec<Kind>)>> {
        let Some(Asked { kind: Kind::Object(first), .. }) = objects.first() else { return Ok(None) };
        for candidate in first {
            let mut known: Vec<Kind> = Vec::new();
            for one in objects {
                let Kind::Object(properties) = &one.kind else { continue };
                let found = properties.iter().find(|p| p.name == candidate.name && !p.optional);
                let Some(found) = found else { break };
                let kind = self.asked(found.ty, span)?.kind;
                if !kind.is_literal() || known.contains(&kind) {
                    break;
                }
                known.push(kind);
            }
            if known.len() == objects.len() {
                return Ok(Some((candidate.name.clone(), known)));
            }
        }
        Ok(None)
    }
}

/// The words for what one of `members` asks.
pub(crate) fn expected_of(members: &[Asked]) -> String {
    let mut words: Vec<String> = Vec::new();
    for one in members {
        let word = if one.kind.is_literal() { literal_text(&one.kind) } else { shown(&one.kind).to_owned() };
        if !words.contains(&word) {
            words.push(word);
        }
    }
    words.join(" | ")
}

/// A limit of an integer type, or the number after it, as a `number`: exact, since it is a power of two or fits.
pub(crate) fn exact(limit: i128) -> f64 {
    limit.to_string().parse().unwrap_or(f64::NAN)
}
